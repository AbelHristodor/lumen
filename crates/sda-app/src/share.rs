//! The upload server. A phone on the LAN opens the page and sends files into one folder.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Multipart, Path as UrlPath, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::{Listener, ListenerExt};
use iced::futures::SinkExt;
use iced::futures::channel::mpsc;
use sda_core::share::{clean_name, free_path};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

const MAX_CONNECTIONS: usize = 32;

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
    /// Files and bytes saved in this opening. Held across find and rename, so
    /// two uploads never pick the same name.
    saved: Mutex<(usize, u64)>,
}

/// Serve until `stop` resolves or its sender is dropped. Running uploads end first.
pub async fn serve(
    listener: TcpListener,
    setup: Setup,
    mut events: mpsc::Sender<Event>,
    stop: tokio::sync::oneshot::Receiver<()>,
) {
    if let Err(e) = clean_dir(&setup.dir) {
        let _ = events.send(Event::Failed(e.to_string())).await;
        return;
    }
    let url = match listener.local_addr() {
        Ok(a) => format!("http://{a}/{}", setup.token),
        Err(e) => {
            let _ = events.send(Event::Failed(e.to_string())).await;
            return;
        }
    };
    let shared = Arc::new(Shared {
        html: page(&setup.page),
        prefix: setup.token.chars().take(8).collect(),
        next: AtomicU64::new(0),
        events: events.clone(),
        saved: Mutex::new((0, 0)),
        setup,
    });
    let app = Router::new()
        .route("/{token}", get(show))
        .route(
            "/{token}/upload",
            post(upload).layer(DefaultBodyLimit::disable()),
        )
        .with_state(shared);
    let _ = events.send(Event::Ready(url)).await;
    let gate = Limited {
        listener,
        gate: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
    };
    // tap_io only makes axum give the peer address as connect info.
    let served = axum::serve(
        gate.tap_io(|_| {}),
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = stop.await;
    })
    .await;
    if let Err(e) = served {
        let _ = events.send(Event::Failed(e.to_string())).await;
    }
}

/// Make `dir` and drop the temp files a crash left.
fn clean_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".lumen-") && name.ends_with(".part") {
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

async fn upload(
    State(s): State<Arc<Shared>>,
    UrlPath(token): UrlPath<String>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    form: Result<Multipart, MultipartRejection>,
) -> StatusCode {
    if !same(&token, &s.setup.token) {
        return StatusCode::NOT_FOUND;
    }
    let Ok(mut form) = form else {
        return StatusCode::BAD_REQUEST;
    };
    let mut skipped = false;
    loop {
        let field = match timeout(s.setup.stall, form.next_field()).await {
            Ok(Ok(Some(field))) => field,
            Ok(Ok(None)) => break,
            Ok(Err(_)) => return StatusCode::BAD_REQUEST,
            Err(_) => return StatusCode::REQUEST_TIMEOUT,
        };
        let Some(raw) = field.file_name() else {
            return StatusCode::BAD_REQUEST;
        };
        // Dropping the field makes next_field skip the rest of its data.
        let Some(name) = clean_name(raw) else {
            skipped = true;
            continue;
        };
        match save(&s, field, &name).await {
            Ok(name) => {
                log::info!("received {name} from {from}");
                let _ = s.events.clone().send(Event::Received(name)).await;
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

/// Removes the temp file when an upload ends any way but saved.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        // After the rename the path is gone and this does nothing.
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Write one field to a temp file, then move it to a free name. Gives the saved name.
async fn save(
    s: &Shared,
    mut field: axum::extract::multipart::Field<'_>,
    name: &str,
) -> Result<String, StatusCode> {
    let dir = &s.setup.dir;
    let n = s.next.fetch_add(1, Ordering::Relaxed);
    let part = Part(dir.join(format!(".lumen-{}-{n}.part", s.prefix)));
    let io = |_| StatusCode::INTERNAL_SERVER_ERROR;
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part.0)
        .await
        .map_err(io)?;
    let mut len = 0u64;
    loop {
        let chunk = match timeout(s.setup.stall, field.chunk()).await {
            Ok(Ok(Some(chunk))) => chunk,
            Ok(Ok(None)) => break,
            Ok(Err(_)) => return Err(StatusCode::BAD_REQUEST),
            Err(_) => return Err(StatusCode::REQUEST_TIMEOUT),
        };
        len += chunk.len() as u64;
        if len > s.setup.cap {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        file.write_all(&chunk).await.map_err(io)?;
    }
    // A tokio file writes in the background. Flush waits for it and drop closes it.
    file.flush().await.map_err(io)?;
    drop(file);
    let mut saved = s.saved.lock().await;
    if saved.0 + 1 > s.setup.session_files || saved.1 + len > s.setup.session_bytes {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    let dest = free_path(dir, name);
    tokio::fs::rename(&part.0, &dest).await.map_err(io)?;
    *saved = (saved.0 + 1, saved.1 + len);
    drop(saved);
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

/// A listener that holds at most `MAX_CONNECTIONS` open connections.
struct Limited {
    listener: TcpListener,
    gate: Arc<Semaphore>,
}

impl Listener for Limited {
    type Io = Gated;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Gated, SocketAddr) {
        let permit = self
            .gate
            .clone()
            .acquire_owned()
            .await
            .expect("the gate is never closed");
        let (stream, addr) = Listener::accept(&mut self.listener).await;
        (
            Gated {
                stream,
                _permit: permit,
            },
            addr,
        )
    }

    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

/// A connection that gives its place back when it closes.
struct Gated {
    stream: TcpStream,
    _permit: OwnedSemaphorePermit,
}

impl AsyncRead for Gated {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Gated {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
