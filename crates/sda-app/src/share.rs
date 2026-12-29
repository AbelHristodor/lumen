//! The upload server. A phone on the LAN opens the page and sends files into one folder.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::extract::multipart::Field;
use axum::extract::{
    ConnectInfo, DefaultBodyLimit, FromRequest, Multipart, Path as UrlPath, Request, State,
};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, Stream, StreamExt};
use sda_core::share::{claim, clean_name, is_lan, lan_ip};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::sync::oneshot::error::TryRecvError;
use tokio::task::JoinSet;
use tokio::time::timeout;

/// The longest an event waits for room in the channel.
const TELL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub enum Event {
    Ready(String),
    Failed(String),
    Received(String),
}

/// The texts of the upload page.
#[derive(Debug, Clone)]
pub struct Page {
    pub title: String,
    pub hint: String,
    pub send: String,
    pub done: String,
    pub failed: String,
}

pub struct Setup {
    pub dir: PathBuf,
    pub token: String,
    pub page: Page,
    /// One file.
    pub cap: u64,
    /// All files of this opening.
    pub session_bytes: u64,
    pub session_files: usize,
    pub stall: Duration,
    /// Open connections at one time.
    pub connections: usize,
    /// A connection that sends no full request head in this time is closed.
    pub idle: Duration,
    /// After stop, running uploads get this long. Then they are cut.
    pub grace: Duration,
    /// Bytes of one request that no file takes. More ends it with 413.
    pub slack: u64,
}

/// 16 random bytes as 32 hex characters, from getrandom.
pub fn token() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the OS gives random bytes");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

struct Shared {
    setup: Setup,
    html: String,
    prefix: String,
    next: AtomicU64,
    events: mpsc::Sender<Event>,
    /// Files and bytes of this opening, saved or still arriving.
    files: AtomicU64,
    bytes: AtomicU64,
}

/// Finds the LAN address, binds port 0 on it, then serves. `serve` sends Ready.
/// Sends Failed and ends when there is no address, when `is_lan` refuses it or when the bind fails.
pub fn stream(
    setup: Setup,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) -> impl Stream<Item = Event> {
    iced::stream::channel(8, async move |events: mpsc::Sender<Event>| {
        // lan_ip blocks on the route lookup.
        let ip = tokio::task::spawn_blocking(lan_ip).await.ok().flatten();
        // The card may have closed during the lookup.
        if stopped(&mut stop) {
            return;
        }
        let listener = match ip {
            None => Err("no network address".to_string()),
            // A public address would put the folder on the internet.
            Some(ip) if !is_lan(ip) => Err(format!("{ip} is not a LAN address")),
            Some(ip) => TcpListener::bind((ip, 0)).await.map_err(|e| e.to_string()),
        };
        match listener {
            Ok(listener) => serve(listener, setup, events, stop).await,
            Err(e) => tell(events, Event::Failed(e)).await,
        }
    })
}

/// Serve until `stop` resolves or its sender is dropped. Running uploads get `grace` to end.
pub async fn serve(
    listener: TcpListener,
    setup: Setup,
    events: mpsc::Sender<Event>,
    mut stop: tokio::sync::oneshot::Receiver<()>,
) {
    if stopped(&mut stop) {
        return;
    }
    if let Err(e) = clean_dir(&setup.dir, setup.stall) {
        tell(events, Event::Failed(e.to_string())).await;
        return;
    }
    let url = match listener.local_addr() {
        Ok(a) => format!("http://{a}/{}", setup.token),
        Err(e) => {
            tell(events, Event::Failed(e.to_string())).await;
            return;
        }
    };
    let gate = Arc::new(Semaphore::new(setup.connections));
    let (idle, grace) = (setup.idle, setup.grace);
    let shared = Arc::new(Shared {
        html: page(&setup.page),
        prefix: setup.token.chars().take(8).collect(),
        next: AtomicU64::new(0),
        events: events.clone(),
        files: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
        setup,
    });
    let app = Router::new()
        .route("/{token}", get(show))
        .route(
            "/{token}/upload",
            post(upload).layer(DefaultBodyLimit::disable()),
        )
        .with_state(shared);
    tell(events, Event::Ready(url)).await;
    // Axum's own serve sets no timer, so hyper's head timeout never runs and
    // keep alive is on. These connections are driven here instead.
    let mut conns = JoinSet::new();
    // Biased with the stop first, so a connection still in the backlog is never served after it.
    loop {
        let permit = tokio::select! {
            biased;
            _ = &mut stop => break,
            p = gate.clone().acquire_owned() => p.expect("the gate is never closed"),
        };
        let accepted = tokio::select! {
            biased;
            _ = &mut stop => break,
            a = listener.accept() => a,
        };
        let (stream, from) = match accepted {
            Ok(a) => a,
            Err(e) => {
                // Often a full file table. Give open uploads time to end.
                log::warn!("share accept failed: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let service = TowerToHyperService::new(app.clone().layer(Extension(ConnectInfo(from))));
        conns.spawn(async move {
            let _permit = permit;
            // With no keep alive a slot is free once its answer is sent.
            let _ = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(idle)
                .keep_alive(false)
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
        while conns.try_join_next().is_some() {}
    }
    drop(listener);
    let ended = timeout(grace, async { while conns.join_next().await.is_some() {} }).await;
    if ended.is_err() {
        // A cut upload drops its temp file guard.
        conns.shutdown().await;
    }
}

/// True once `stop` resolved or its sender is gone.
fn stopped(stop: &mut tokio::sync::oneshot::Receiver<()>) -> bool {
    !matches!(stop.try_recv(), Err(TryRecvError::Empty))
}

/// Waits at most `TELL` for room, so an app that reads no events never holds an upload.
async fn tell(mut events: mpsc::Sender<Event>, event: Event) {
    // feed, not send. send also waits until the channel has room for the next one.
    if timeout(TELL, events.feed(event)).await.is_err() {
        log::warn!("share event dropped, the app reads none");
    }
}

/// Make `dir` and drop the temp files a crash left. A running upload writes at least once
/// per stall time, so a file written in the last two may belong to a server in its grace.
fn clean_dir(dir: &Path, stall: Duration) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let old = || {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > stall * 2)
        };
        if name.starts_with(".lumen-") && name.ends_with(".part") && old() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// Compares every byte, so the answer time tells nothing about the token.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

async fn show(State(s): State<Arc<Shared>>, UrlPath(token): UrlPath<String>) -> Response {
    if !same(&token, &s.setup.token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        s.html.clone(),
    )
        .into_response()
}

/// Bytes of one request: those the body gave the parser and those read out of its fields.
#[derive(Default)]
struct Flow {
    fed: AtomicU64,
    read: AtomicU64,
}

impl Flow {
    fn over(&self, slack: u64) -> bool {
        self.fed.load(Ordering::Relaxed) > self.read.load(Ordering::Relaxed) + slack
    }

    fn took(&self, n: u64) {
        self.read.fetch_add(n, Ordering::Relaxed);
    }

    /// The answer when the parser failed.
    fn failed(&self, slack: u64) -> StatusCode {
        if self.over(slack) {
            StatusCode::PAYLOAD_TOO_LARGE
        } else {
            StatusCode::BAD_REQUEST
        }
    }
}

async fn upload(
    State(s): State<Arc<Shared>>,
    UrlPath(token): UrlPath<String>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    req: Request,
) -> StatusCode {
    if !same(&token, &s.setup.token) {
        return StatusCode::NOT_FOUND;
    }
    // multer holds all it was given while it looks for a boundary or a part head.
    // The body fails once it gave more than the fields gave out, so that stays small.
    let flow = Arc::new(Flow::default());
    let (parts, body) = req.into_parts();
    let (fed, slack) = (flow.clone(), s.setup.slack);
    let body = Body::from_stream(body.into_data_stream().map(move |data| {
        let data = data?;
        fed.fed.fetch_add(data.len() as u64, Ordering::Relaxed);
        if fed.over(slack) {
            return Err(axum::Error::new("too many bytes outside the files"));
        }
        Ok(data)
    }));
    let Ok(mut form) = Multipart::from_request(Request::from_parts(parts, body), &()).await else {
        return StatusCode::BAD_REQUEST;
    };
    let mut skipped = false;
    loop {
        let field = match timeout(s.setup.stall, form.next_field()).await {
            Ok(Ok(Some(field))) => field,
            Ok(Ok(None)) => break,
            Ok(Err(_)) => return flow.failed(slack),
            Err(_) => return StatusCode::REQUEST_TIMEOUT,
        };
        let Some(raw) = field.file_name() else {
            return StatusCode::BAD_REQUEST;
        };
        let Some(name) = clean_name(raw) else {
            skipped = true;
            if let Err(code) = drain(&s, field, &flow).await {
                return code;
            }
            continue;
        };
        match save(&s, field, &name, &flow).await {
            Ok(name) => {
                log::info!("received {name} from {from}");
                tell(s.events.clone(), Event::Received(name)).await;
            }
            Err(code) => return code,
        }
    }
    if skipped {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    }
}

/// A temp file being written. Unless saved, drop removes it and gives back
/// its place in the session.
struct Part<'a> {
    s: &'a Shared,
    path: PathBuf,
    bytes: u64,
    saved: bool,
}

impl Drop for Part<'_> {
    fn drop(&mut self) {
        if !self.saved {
            let _ = std::fs::remove_file(&self.path);
            self.s.files.fetch_sub(1, Ordering::Relaxed);
            self.s.bytes.fetch_sub(self.bytes, Ordering::Relaxed);
        }
    }
}

/// Adds `n` to `count` unless that passes `max`.
fn reserve(count: &AtomicU64, n: u64, max: u64) -> bool {
    let mut now = count.load(Ordering::Relaxed);
    loop {
        if now + n > max {
            return false;
        }
        match count.compare_exchange_weak(now, now + n, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(seen) => now = seen,
        }
    }
}

/// Reads a skipped field to its end. Each piece gets the stall time, so a big one never
/// times out as a whole.
async fn drain(s: &Shared, mut field: Field<'_>, flow: &Flow) -> Result<(), StatusCode> {
    loop {
        match timeout(s.setup.stall, field.chunk()).await {
            Ok(Ok(Some(chunk))) => flow.took(chunk.len() as u64),
            Ok(Ok(None)) => return Ok(()),
            Ok(Err(_)) => return Err(flow.failed(s.setup.slack)),
            Err(_) => return Err(StatusCode::REQUEST_TIMEOUT),
        }
    }
}

/// Write one field to a temp file, then move it to a free name. Gives the saved name.
async fn save(
    s: &Shared,
    mut field: Field<'_>,
    name: &str,
    flow: &Flow,
) -> Result<String, StatusCode> {
    let io = |_| StatusCode::INTERNAL_SERVER_ERROR;
    if !reserve(&s.files, 1, s.setup.session_files as u64) {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let n = s.next.fetch_add(1, Ordering::Relaxed);
    let path = s.setup.dir.join(format!(".lumen-{}-{n}.part", s.prefix));
    let opened = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .await;
    let mut file = match opened {
        Ok(file) => file,
        Err(_) => {
            s.files.fetch_sub(1, Ordering::Relaxed);
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    let mut part = Part {
        s,
        path,
        bytes: 0,
        saved: false,
    };
    loop {
        let chunk = match timeout(s.setup.stall, field.chunk()).await {
            Ok(Ok(Some(chunk))) => chunk,
            Ok(Ok(None)) => break,
            Ok(Err(_)) => return Err(flow.failed(s.setup.slack)),
            Err(_) => return Err(StatusCode::REQUEST_TIMEOUT),
        };
        let n = chunk.len() as u64;
        flow.took(n);
        if part.bytes + n > s.setup.cap {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        // Counted before the write, so all temp files together never pass the session.
        if !reserve(&s.bytes, n, s.setup.session_bytes) {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        part.bytes += n;
        file.write_all(&chunk).await.map_err(io)?;
    }
    // A tokio file writes in the background. Flush waits for it and drop closes it.
    file.flush().await.map_err(io)?;
    drop(file);
    let (dir, name, temp) = (s.setup.dir.clone(), name.to_owned(), part.path.clone());
    // A blocking task runs to its end even when the upload is cut, so no empty claim stays.
    let moved = tokio::task::spawn_blocking(move || {
        let dest = claim(&dir, &name)?;
        std::fs::rename(&temp, &dest).inspect_err(|_| {
            let _ = std::fs::remove_file(&dest);
        })?;
        Ok::<_, std::io::Error>(dest)
    })
    .await;
    let Ok(Ok(dest)) = moved else {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    };
    part.saved = true;
    Ok(dest
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// The whole page. It loads nothing from another origin.
fn page(p: &Page) -> String {
    let (title, hint, send, done, failed) = (
        escape(&p.title),
        escape(&p.hint),
        escape(&p.send),
        escape(&p.done),
        escape(&p.failed),
    );
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>body{{font-family:sans-serif;margin:2em;max-width:30em}}button,input,progress{{display:block;margin:1em 0;font-size:1.2em;width:100%}}</style>
</head><body>
<h1>{title}</h1>
<p>{hint}</p>
<form id="f"><input type="file" name="file" multiple><button>{send}</button></form>
<progress id="p" value="0" max="1"></progress>
<p id="s" data-done="{done}" data-failed="{failed}"></p>
<script>
var f = document.getElementById("f"), p = document.getElementById("p"), s = document.getElementById("s");
f.onsubmit = function (e) {{
  e.preventDefault();
  var x = new XMLHttpRequest();
  x.open("POST", location.pathname + "/upload");
  x.upload.onprogress = function (e) {{ if (e.lengthComputable) p.value = e.loaded / e.total; }};
  x.onload = function () {{ s.textContent = x.status == 200 ? s.dataset.done : s.dataset.failed; }};
  x.onerror = function () {{ s.textContent = s.dataset.failed; }};
  s.textContent = "";
  p.value = 0;
  x.send(new FormData(f));
}};
</script>
</body></html>
"#
    )
}
