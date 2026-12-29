//! The upload server, driven over real sockets.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use sda_app::share::{self, Event, Page, Setup};

const WAIT: Duration = Duration::from_secs(2);

struct Server {
    rt: tokio::runtime::Runtime,
    port: u16,
    events: mpsc::Receiver<Event>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

fn setup(dir: &Path) -> Setup {
    Setup {
        dir: dir.to_path_buf(),
        token: "tok".into(),
        page: Page {
            title: "Send to Lumen".into(),
            hint: "Pick files".into(),
            send: "Send".into(),
            done: "Done".into(),
            failed: "Failed".into(),
        },
        cap: 1 << 20,
        session_bytes: 1 << 30,
        session_files: 100,
        stall: Duration::from_secs(5),
    }
}

fn start(setup: Setup) -> Server {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, events) = mpsc::channel(64);
    let (stop, rx) = tokio::sync::oneshot::channel();
    rt.spawn(share::serve(listener, setup, tx, rx));
    Server {
        rt,
        port,
        events,
        stop: Some(stop),
    }
}

impl Server {
    fn next_event(&mut self) -> Event {
        self.rt
            .block_on(async { tokio::time::timeout(WAIT, self.events.next()).await })
            .expect("an event in time")
            .expect("the channel is open")
    }
}

fn connect(port: u16) -> TcpStream {
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(WAIT)).unwrap();
    s
}

/// The status code of the answer and its whole text.
fn answer(mut s: TcpStream) -> (u16, String) {
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf).into_owned();
    let code = text
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {text:?}"));
    (code, text)
}

fn get(port: u16, path: &str) -> (u16, String) {
    let mut s = connect(port);
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    answer(s)
}

const BOUNDARY: &str = "XyZb0undary";

fn body(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut b = Vec::new();
    for (name, bytes) in files {
        write!(
            b,
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .unwrap();
        b.extend_from_slice(bytes);
        b.extend_from_slice(b"\r\n");
    }
    write!(b, "--{BOUNDARY}--\r\n").unwrap();
    b
}

fn head(token: &str, len: usize) -> String {
    format!(
        "POST /{token}/upload HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Type: multipart/form-data; boundary={BOUNDARY}\r\nContent-Length: {len}\r\n\r\n"
    )
}

fn post_body(port: u16, token: &str, body: &[u8]) -> u16 {
    let mut s = connect(port);
    s.write_all(head(token, body.len()).as_bytes()).unwrap();
    s.write_all(body).unwrap();
    answer(s).0
}

fn post(port: u16, token: &str, files: &[(&str, &[u8])]) -> u16 {
    post_body(port, token, &body(files))
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Waits until `dir` holds nothing. False when the deadline passed first.
fn empties(dir: &Path) -> bool {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if names(dir).is_empty() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Waits until the server made its temp file, so the upload is running.
fn wait_for_part(dir: &Path) {
    let end = Instant::now() + WAIT;
    while !names(dir).iter().any(|n| n.ends_with(".part")) {
        assert!(Instant::now() < end, "no temp file appeared");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn tmp() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("in");
    (t, d)
}

#[test]
fn an_upload_lands_whole_and_is_reported() {
    let (_t, dir) = tmp();
    let mut srv = start(setup(&dir));
    assert!(matches!(srv.next_event(), Event::Ready(_)));
    assert_eq!(post(srv.port, "tok", &[("clip.mp4", b"0123456789")]), 200);
    assert_eq!(std::fs::read(dir.join("clip.mp4")).unwrap(), b"0123456789");
    assert_eq!(names(&dir), ["clip.mp4"]);
    match srv.next_event() {
        Event::Received(n) => assert_eq!(n, "clip.mp4"),
        e => panic!("got {e:?}"),
    }
}

#[test]
fn the_page_is_served_only_under_the_token() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let (code, page) = get(srv.port, "/tok");
    assert_eq!(code, 200);
    assert!(page.contains(r#"type="file""#));
    assert!(page.contains("multiple"));
    assert!(!page.contains("accept="));
    assert_eq!(get(srv.port, "/nope").0, 404);
    assert_eq!(get(srv.port, "/").0, 404);
}

#[test]
fn a_wrong_token_writes_nothing() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    assert_eq!(post(srv.port, "nope", &[("clip.mp4", b"x")]), 404);
    assert!(names(&dir).is_empty());
}

#[test]
fn a_file_lumen_cannot_show_is_skipped_and_the_rest_is_kept() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    assert_eq!(
        post(srv.port, "tok", &[("run.exe", b"x"), ("a.png", b"y")]),
        422
    );
    assert_eq!(names(&dir), ["a.png"]);
}

#[test]
fn a_file_over_the_cap_leaves_nothing_behind() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        cap: 10,
        ..setup(&dir)
    });
    assert_eq!(post(srv.port, "tok", &[("big.mp4", &[7u8; 11])]), 413);
    assert!(names(&dir).is_empty());
}

#[test]
fn a_path_in_the_name_stays_in_the_folder() {
    let (t, dir) = tmp();
    let srv = start(setup(&dir));
    assert_eq!(post(srv.port, "tok", &[("../evil.mp4", b"x")]), 200);
    assert_eq!(names(&dir), ["evil.mp4"]);
    assert!(!t.path().join("evil.mp4").exists());
}

#[test]
fn the_same_name_sent_at_the_same_moment_keeps_both() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let port = srv.port;
    let big = vec![1u8; 256 << 10];
    let threads: Vec<_> = (0..2)
        .map(|_| {
            let big = big.clone();
            std::thread::spawn(move || post(port, "tok", &[("clip.mp4", &big)]))
        })
        .collect();
    for t in threads {
        assert_eq!(t.join().unwrap(), 200);
    }
    assert_eq!(names(&dir), ["clip 2.mp4", "clip.mp4"]);
}

#[test]
fn an_upload_that_dies_midway_leaves_no_file() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let b = body(&[("clip.mp4", &[3u8; 2000])]);
    let mut s = connect(srv.port);
    s.write_all(head("tok", 1000).as_bytes()).unwrap();
    s.write_all(&b[..300]).unwrap();
    wait_for_part(&dir);
    drop(s);
    assert!(empties(&dir), "left {:?}", names(&dir));
}

#[test]
fn stop_lets_a_running_upload_end_and_refuses_the_next() {
    let (_t, dir) = tmp();
    let mut srv = start(setup(&dir));
    let b = body(&[("clip.mp4", &[5u8; 1000])]);
    let mut s = connect(srv.port);
    s.write_all(head("tok", b.len()).as_bytes()).unwrap();
    s.write_all(&b[..b.len() / 2]).unwrap();
    wait_for_part(&dir);
    drop(srv.stop.take());
    std::thread::sleep(Duration::from_millis(100));
    s.write_all(&b[b.len() / 2..]).unwrap();
    assert_eq!(answer(s).0, 200);
    assert_eq!(names(&dir), ["clip.mp4"]);
    let end = Instant::now() + WAIT;
    while TcpStream::connect(("127.0.0.1", srv.port)).is_ok() {
        assert!(Instant::now() < end, "the port still takes connections");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_stalled_upload_is_dropped_after_the_stall_time() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        stall: Duration::from_millis(200),
        ..setup(&dir)
    });
    let b = body(&[("clip.mp4", &[3u8; 2000])]);
    let mut s = connect(srv.port);
    s.write_all(head("tok", 1000).as_bytes()).unwrap();
    s.write_all(&b[..300]).unwrap();
    wait_for_part(&dir);
    assert!(empties(&dir), "left {:?}", names(&dir));
    // The server closes the request, so the read ends before its own timeout.
    let started = Instant::now();
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    assert!(started.elapsed() < WAIT, "the socket stayed open");
}

#[test]
fn the_session_stops_at_its_file_count() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        session_files: 2,
        ..setup(&dir)
    });
    assert_eq!(post(srv.port, "tok", &[("a.png", b"1")]), 200);
    assert_eq!(post(srv.port, "tok", &[("b.png", b"2")]), 200);
    assert_eq!(post(srv.port, "tok", &[("c.png", b"3")]), 413);
    assert_eq!(names(&dir).len(), 2);
}

#[test]
fn the_session_stops_at_its_byte_total() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        session_bytes: 15,
        ..setup(&dir)
    });
    assert_eq!(post(srv.port, "tok", &[("a.png", &[1u8; 10])]), 200);
    assert_eq!(post(srv.port, "tok", &[("b.png", &[2u8; 10])]), 413);
    assert_eq!(names(&dir).len(), 1);
}

#[test]
fn the_page_does_not_leak_the_token() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let (code, text) = get(srv.port, "/tok");
    assert_eq!(code, 200);
    let (headers, page) = text.split_once("\r\n\r\n").unwrap();
    let headers = headers.to_ascii_lowercase();
    assert!(
        headers.contains("\r\nreferrer-policy: no-referrer\r\n"),
        "{headers}"
    );
    assert!(
        headers.contains("\r\ncache-control: no-store\r\n"),
        "{headers}"
    );
    assert!(!page.contains("http://"));
    assert!(!page.contains("https://"));
    assert!(!page.contains("//"));
}

#[test]
fn a_field_with_no_file_is_refused() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let b = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"note\"\r\n\r\nhello\r\n--{BOUNDARY}--\r\n"
    );
    assert_eq!(post_body(srv.port, "tok", b.as_bytes()), 400);
    assert!(names(&dir).is_empty());
}

#[test]
fn old_part_files_are_removed_at_start() {
    let (_t, dir) = tmp();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".lumen-old-1.part"), b"x").unwrap();
    let srv = start(setup(&dir));
    assert_eq!(get(srv.port, "/tok").0, 200);
    assert!(names(&dir).is_empty());
}

#[test]
fn token_is_32_hex_characters_and_changes() {
    let t = share::token();
    assert_eq!(t.len(), 32);
    assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(t, share::token());
}
