//! The upload server, driven over real sockets.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use sda_app::share::{self, Event, Page, Setup};

/// Every wait in these tests. The loops leave as soon as they can.
const WAIT: Duration = Duration::from_secs(10);

struct Server {
    rt: tokio::runtime::Runtime,
    port: u16,
    events: mpsc::Receiver<Event>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    done: Option<tokio::task::JoinHandle<()>>,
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
        connections: 64,
        idle: Duration::from_secs(5),
        grace: Duration::from_secs(5),
        slack: 1 << 20,
    }
}

fn start_with(setup: Setup, buffer: usize) -> Server {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, events) = mpsc::channel(buffer);
    let (stop, rx) = tokio::sync::oneshot::channel();
    let done = rt.spawn(share::serve(listener, setup, tx, rx));
    Server {
        rt,
        port,
        events,
        stop: Some(stop),
        done: Some(done),
    }
}

fn start(setup: Setup) -> Server {
    start_with(setup, 64)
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

/// True when the server closed the socket. False when the read timed out first.
fn closes(s: &mut TcpStream) -> bool {
    let mut buf = Vec::new();
    match s.read_to_end(&mut buf) {
        Ok(_) => true,
        Err(e) => !matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
    }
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

/// Where the data of the last file in a `body` ends.
fn data_end(body: &[u8]) -> usize {
    body.len() - format!("\r\n--{BOUNDARY}--\r\n").len()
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

/// Waits until `ok` holds. False when the deadline passed first.
fn until(mut ok: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn empties(dir: &Path) -> bool {
    until(|| names(dir).is_empty())
}

/// The sizes of the temp files in `dir`.
fn parts(dir: &Path) -> Vec<u64> {
    names(dir)
        .iter()
        .filter(|n| n.ends_with(".part"))
        .map(|n| std::fs::metadata(dir.join(n)).map_or(0, |m| m.len()))
        .collect()
}

/// Waits until the server made its temp file, so the upload is running.
fn wait_for_part(dir: &Path) {
    assert!(until(|| !parts(dir).is_empty()), "no temp file appeared");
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
fn the_same_name_sent_at_the_same_moment_keeps_every_file() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let port = srv.port;
    let bodies: Vec<Vec<u8>> = (0..16u8).map(|i| vec![i; 64 << 10]).collect();
    let threads: Vec<_> = bodies
        .iter()
        .cloned()
        .map(|b| std::thread::spawn(move || post(port, "tok", &[("clip.mp4", &b)])))
        .collect();
    for t in threads {
        assert_eq!(t.join().unwrap(), 200);
    }
    let mut got: Vec<Vec<u8>> = names(&dir)
        .iter()
        .map(|n| std::fs::read(dir.join(n)).unwrap())
        .collect();
    got.sort();
    // Only the first byte of each file, so a failure prints a short list.
    let firsts = |v: &[Vec<u8>]| v.iter().map(|b| b[0]).collect::<Vec<_>>();
    assert!(got == bodies, "got the bodies {:?}", firsts(&got));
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
    assert!(
        until(|| TcpStream::connect(("127.0.0.1", srv.port)).is_err()),
        "the port still takes connections"
    );
}

#[test]
fn a_stop_gone_before_the_start_serves_nothing() {
    let (_t, dir) = tmp();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, mut events) = mpsc::channel(64);
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    drop(stop);
    let ran = rt.block_on(async {
        tokio::time::timeout(WAIT, share::serve(listener, setup(&dir), tx, rx)).await
    });
    assert!(ran.is_ok(), "serve did not return");
    while let Ok(e) = events.try_recv() {
        assert!(!matches!(e, Event::Ready(_)), "sent {e:?}");
    }
    if let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) {
        s.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let _ = write!(s, "GET /tok HTTP/1.1\r\nHost: x\r\n\r\n");
        let mut buf = Vec::new();
        let _ = s.read_to_end(&mut buf);
        assert!(buf.is_empty(), "the port answered");
    }
}

/// The stop drops while `serve` waits to send Ready and a request waits in
/// the backlog. Both are ready when the accept loop starts. An unbiased
/// select picks the request in about one round of four, so this runs 32 rounds.
#[test]
fn a_stop_gone_while_a_connection_waits_serves_it_not() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    for round in 0..32 {
        let (_t, dir) = tmp();
        let listener = rt
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        // A buffer of 0 and one unread event park this sender, so Ready waits.
        let (mut tx, mut events) = mpsc::channel(0);
        tx.try_send(Event::Received("filler".into())).unwrap();
        let (stop, rx) = tokio::sync::oneshot::channel::<()>();
        let done = rt.spawn(share::serve(listener, setup(&dir), tx, rx));
        // serve makes the folder after its first stop check.
        assert!(until(|| dir.is_dir()), "serve did not start");
        let mut s = connect(port);
        write!(
            s,
            "GET /tok HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        drop(stop);
        let ran = rt.block_on(async {
            // Taking the filler lets Ready through.
            let _ = events.next().await;
            tokio::time::timeout(WAIT, done).await
        });
        assert!(ran.is_ok(), "serve did not return in round {round}");
        let mut buf = Vec::new();
        let _ = s.read_to_end(&mut buf);
        assert!(buf.is_empty(), "round {round} got an answer");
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
    assert!(closes(&mut s), "the socket stayed open");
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
fn the_session_counts_bytes_as_they_arrive() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        session_bytes: 15,
        ..setup(&dir)
    });
    let a = body(&[("a.png", &[1u8; 10])]);
    let b = body(&[("b.png", &[2u8; 10])]);
    let mut first = connect(srv.port);
    first.write_all(head("tok", a.len()).as_bytes()).unwrap();
    first.write_all(&a[..data_end(&a) - 1]).unwrap();
    assert!(
        until(|| parts(&dir) == [9]),
        "the first upload did not start"
    );
    let mut second = connect(srv.port);
    second.write_all(head("tok", b.len()).as_bytes()).unwrap();
    second.write_all(&b[..data_end(&b) - 1]).unwrap();
    assert_eq!(answer(second).0, 413);
    assert_eq!(parts(&dir), [9], "the first upload is still open");
    first.write_all(&a[data_end(&a) - 1..]).unwrap();
    assert_eq!(answer(first).0, 200);
    assert_eq!(names(&dir), ["a.png"]);
}

#[test]
fn idle_sockets_are_closed_and_give_back_their_slot() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        connections: 2,
        idle: Duration::from_millis(300),
        ..setup(&dir)
    });
    let mut idle: Vec<TcpStream> = (0..2).map(|_| connect(srv.port)).collect();
    for s in &mut idle {
        assert!(closes(s), "an idle socket stayed open");
    }
    assert_eq!(get(srv.port, "/tok").0, 200);
}

#[test]
fn a_socket_is_closed_after_its_answer() {
    let (_t, dir) = tmp();
    let srv = start(setup(&dir));
    let mut s = connect(srv.port);
    write!(s, "GET /tok HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert!(closes(&mut s), "the socket was kept alive");
}

#[test]
fn a_slow_upload_after_stop_is_cut_at_the_grace() {
    let (_t, dir) = tmp();
    let mut srv = start(Setup {
        grace: Duration::from_millis(300),
        ..setup(&dir)
    });
    let b = body(&[("clip.mp4", &[3u8; 2000])]);
    let mut s = connect(srv.port);
    s.write_all(head("tok", 100_000).as_bytes()).unwrap();
    s.write_all(&b[..300]).unwrap();
    wait_for_part(&dir);
    drop(srv.stop.take());
    let cut = until(|| {
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(&[3]).is_err()
    });
    assert!(cut, "the upload ran past the grace");
    assert!(empties(&dir), "left {:?}", names(&dir));
    let done = srv.done.take().unwrap();
    let ended = srv
        .rt
        .block_on(async { tokio::time::timeout(WAIT, done).await });
    assert!(ended.is_ok(), "serve did not return");
}

#[test]
fn a_full_event_channel_never_holds_an_upload() {
    let (_t, dir) = tmp();
    // Nobody reads the events.
    let srv = start_with(setup(&dir), 0);
    for n in ["a.png", "b.png", "c.png"] {
        assert_eq!(post(srv.port, "tok", &[(n, b"x")]), 200);
    }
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
    let old = dir.join(".lumen-old-1.part");
    std::fs::write(&old, b"x").unwrap();
    // Older than twice the stall time, so no upload writes it any more.
    let past = std::time::SystemTime::now() - Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let srv = start(setup(&dir));
    assert_eq!(get(srv.port, "/tok").0, 200);
    assert!(names(&dir).is_empty());
}

#[test]
fn a_new_server_keeps_the_upload_of_one_in_its_grace() {
    let (_t, dir) = tmp();
    let mut a = start(Setup {
        grace: WAIT,
        ..setup(&dir)
    });
    let b = body(&[("clip.mp4", &[5u8; 1000])]);
    let mut s = connect(a.port);
    s.write_all(head("tok", b.len()).as_bytes()).unwrap();
    s.write_all(&b[..b.len() / 2]).unwrap();
    wait_for_part(&dir);
    drop(a.stop.take());
    let second = start(Setup {
        token: "tok2".into(),
        ..setup(&dir)
    });
    // An answer means the second server cleaned the folder already.
    assert_eq!(get(second.port, "/tok2").0, 200);
    s.write_all(&b[b.len() / 2..]).unwrap();
    assert_eq!(answer(s).0, 200);
    assert_eq!(std::fs::read(dir.join("clip.mp4")).unwrap(), [5u8; 1000]);
}

#[test]
fn bytes_no_file_takes_are_refused_past_the_slack() {
    let (_t, dir) = tmp();
    let stall = Duration::from_secs(5);
    let srv = start(Setup {
        slack: 1000,
        stall,
        ..setup(&dir)
    });
    let mut s = connect(srv.port);
    let started = Instant::now();
    s.write_all(head("tok", 1_000_000).as_bytes()).unwrap();
    // No CR in it, so no boundary either. The server may close while this is sent.
    for _ in 0..100 {
        if s.write_all(&[b'x'; 1000]).is_err() {
            break;
        }
    }
    let mut buf = Vec::new();
    let read = s.read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    // A 413, or a connection the server closed or reset.
    let refused = match read {
        Ok(_) => text.is_empty() || text.starts_with("HTTP/1.1 413"),
        Err(e) => !matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
    };
    assert!(refused, "got {text:?}");
    assert!(
        started.elapsed() < stall / 2,
        "it took {:?}",
        started.elapsed()
    );
    assert!(empties(&dir), "left {:?}", names(&dir));
}

/// The byte at `i` of the big file.
fn byte_at(i: usize) -> u8 {
    (i % 251) as u8
}

#[test]
fn a_large_upload_and_many_small_files_pass_the_real_slack() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        slack: sda_core::share::SLACK,
        cap: 1 << 30,
        session_bytes: 1 << 30,
        ..setup(&dir)
    });
    const SIZE: usize = 64 << 20;
    // A whole number of patterns, so every piece starts where the last one ended.
    const PIECE: usize = 251 * 4096;
    let started = Instant::now();
    let part = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"big.mp4\"\r\nContent-Type: video/mp4\r\n\r\n"
    );
    let tail = format!("\r\n--{BOUNDARY}--\r\n");
    let mut s = connect(srv.port);
    s.write_all(head("tok", part.len() + SIZE + tail.len()).as_bytes())
        .unwrap();
    s.write_all(part.as_bytes()).unwrap();
    // One piece reused for every write, so the test never holds a second copy.
    let piece: Vec<u8> = (0..PIECE).map(byte_at).collect();
    let mut sent = 0;
    while sent < SIZE {
        let n = PIECE.min(SIZE - sent);
        s.write_all(&piece[..n]).unwrap();
        sent += n;
    }
    s.write_all(tail.as_bytes()).unwrap();
    assert_eq!(answer(s).0, 200);
    eprintln!("64 MB upload took {:?}", started.elapsed());
    let saved = std::fs::read(dir.join("big.mp4")).unwrap();
    assert_eq!(saved.len(), SIZE);
    assert_eq!(saved[0], byte_at(0));
    assert_eq!(saved[SIZE - 1], byte_at(SIZE - 1));

    let small: Vec<(String, Vec<u8>)> = (0..20)
        .map(|i| (format!("s{i}.png"), vec![i as u8; 1000]))
        .collect();
    let files: Vec<(&str, &[u8])> = small
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    assert_eq!(post(srv.port, "tok", &files), 200);
    for (n, b) in &small {
        assert_eq!(&std::fs::read(dir.join(n)).unwrap(), b, "{n}");
    }
}

#[test]
fn a_big_skipped_field_drains_under_the_stall_of_each_piece() {
    let (_t, dir) = tmp();
    let srv = start(Setup {
        stall: Duration::from_millis(300),
        ..setup(&dir)
    });
    let b = body(&[("big.zip", &[7u8; 6000]), ("a.png", b"y")]);
    let mut s = connect(srv.port);
    s.write_all(head("tok", b.len()).as_bytes()).unwrap();
    // The part head of big.zip, then its data in pieces 100 ms apart, 600 ms in all.
    let mut at = 200;
    s.write_all(&b[..at]).unwrap();
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(100));
        // The server may have answered already. The answer then tells why.
        let _ = s.write_all(&b[at..at + 1000]);
        at += 1000;
    }
    let _ = s.write_all(&b[at..]);
    assert_eq!(answer(s).0, 422);
    assert_eq!(names(&dir), ["a.png"]);
}

#[test]
fn token_is_32_hex_characters_and_changes() {
    let t = share::token();
    assert_eq!(t.len(), 32);
    assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(t, share::token());
}

// The receive card. These tests never start a server. They drop the task
// `update` returns and feed the events by hand.

use sda_app::app::App;
use sda_app::msg::share::ShareMsg;
use sda_app::msg::{ExplorerMsg, Msg, Tab, TourMsg};
use sda_app::state::share::Body;

fn s(m: ShareMsg) -> Msg {
    Msg::Share(m)
}

/// Opens the card on the Program tab and gives the seq of that opening.
fn open(app: &mut App) -> u64 {
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(s(ShareMsg::Open));
    app.share.seq
}

fn ready(app: &mut App, seq: u64) {
    let _ = app.update(s(ShareMsg::Event(
        seq,
        Event::Ready("http://10.0.0.5:4000/tok".into()),
    )));
}

fn received(app: &mut App, seq: u64) {
    let _ = app.update(s(ShareMsg::Event(seq, Event::Received("a.png".into()))));
}

#[test]
fn open_starts_and_shows_the_lumen_folder() {
    let mut app = App::for_test();
    open(&mut app);
    assert!(matches!(app.share.body, Body::Starting));
    assert_eq!(app.explorer.dir, app.core.paths.inbox);
}

#[test]
fn ready_keeps_the_url() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    match &app.share.body {
        Body::Ready { url, .. } => assert_eq!(url, "http://10.0.0.5:4000/tok"),
        _ => panic!("the card is not ready"),
    }
}

#[test]
fn ready_reads_the_lumen_folder_again() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    let before = app.explorer.seq;
    ready(&mut app, seq);
    assert_eq!(app.explorer.seq, before + 1);
}

#[test]
fn a_ready_of_an_older_opening_is_dropped() {
    let mut app = App::for_test();
    let first = open(&mut app);
    let _ = app.update(s(ShareMsg::Close));
    open(&mut app);
    ready(&mut app, first);
    assert!(matches!(app.share.body, Body::Starting));
}

#[test]
fn no_network_shows_as_failed() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    let _ = app.update(s(ShareMsg::Event(seq, Event::Failed("no address".into()))));
    assert!(matches!(app.share.body, Body::Failed));
}

#[test]
fn a_received_file_is_listed_and_the_folder_is_read_again() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    let before = app.explorer.seq;
    received(&mut app, seq);
    assert_eq!(app.share.received, ["a.png"]);
    assert_eq!(app.explorer.seq, before + 1);
}

#[test]
fn a_file_that_ends_after_close_still_refreshes_the_lumen_folder() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    let _ = app.update(s(ShareMsg::Close));
    let before = app.explorer.seq;
    received(&mut app, seq);
    assert_eq!(app.explorer.seq, before + 1);
    assert!(app.share.received.is_empty());
}

#[test]
fn a_received_file_leaves_another_folder_alone() {
    let (_t, other) = tmp();
    std::fs::create_dir_all(&other).unwrap();
    let mut app = App::for_test();
    let seq = open(&mut app);
    let _ = app.update(s(ShareMsg::Close));
    let _ = app.update(Msg::Explorer(ExplorerMsg::Open(other)));
    let before = app.explorer.seq;
    received(&mut app, seq);
    assert_eq!(app.explorer.seq, before);
}

#[test]
fn escape_a_tab_switch_and_the_tour_close_the_card() {
    let mut app = App::for_test();
    open(&mut app);
    let _ = app.update(Msg::Clear);
    assert!(!app.share.is_open(), "escape");
    open(&mut app);
    let _ = app.update(Msg::Tab(Tab::Hymns));
    assert!(!app.share.is_open(), "tab switch");
    open(&mut app);
    let _ = app.update(Msg::Tour(TourMsg::Open));
    assert!(!app.share.is_open(), "tour");
}

#[test]
fn open_twice_keeps_one_session() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    let _ = app.update(s(ShareMsg::Open));
    assert_eq!(app.share.seq, seq);
}

#[test]
fn escape_hides_the_shortcut_sheet_before_the_card() {
    let mut app = App::for_test();
    open(&mut app);
    let _ = app.update(Msg::ToggleShortcuts);
    let _ = app.update(Msg::Clear);
    assert!(!app.show_shortcuts);
    assert!(app.share.is_open(), "the sheet is on top of the card");
    let _ = app.update(Msg::Clear);
    assert!(!app.share.is_open());
}

#[test]
fn open_does_nothing_while_the_tour_is_open() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tour(TourMsg::Open));
    let seq = app.share.seq;
    let _ = app.update(s(ShareMsg::Open));
    assert!(!app.share.is_open());
    assert_eq!(app.share.seq, seq);
}

// The button and the card, drawn.

use iced_test::{Simulator, selector};
use sda_app::view::explorer::REFRESH_ID;
use sda_app::view::share::{BUTTON_ID, CARD_ID};

fn ui(app: &App, w: f32, h: f32) -> Simulator<'_, Msg> {
    Simulator::with_size(
        iced::Settings::default(),
        iced::Size::new(w, h),
        app.view_operator(),
    )
}

#[test]
fn the_receive_button_opens_the_card() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let mut ui = ui(&app, 1280.0, 800.0);
    ui.click(selector::id(BUTTON_ID)).expect("the button");
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Share(ShareMsg::Open)))
    );
}

#[test]
fn the_card_shows_the_url_and_the_hint() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    let hint = app.core.strings.share_hint.clone();
    let mut ui = ui(&app, 1280.0, 800.0);
    assert!(ui.find(selector::id(CARD_ID)).is_ok());
    assert!(ui.find("http://10.0.0.5:4000/tok").is_ok());
    assert!(ui.find(hint.as_str()).is_ok());
}

#[test]
fn the_card_says_when_there_is_no_network() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    let _ = app.update(s(ShareMsg::Event(seq, Event::Failed("no address".into()))));
    let line = app.core.strings.share_no_network.clone();
    let mut ui = ui(&app, 1280.0, 800.0);
    assert!(ui.find(line.as_str()).is_ok());
    assert!(ui.find("http://10.0.0.5:4000/tok").is_err());
}

#[test]
fn the_card_lists_received_files() {
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    received(&mut app, seq);
    let mut ui = ui(&app, 1280.0, 800.0);
    assert!(ui.find("a.png").is_ok());
}

#[test]
fn the_receive_button_fits_the_narrow_column_in_every_language() {
    use sda_core::i18n::{Language, Strings};
    for lang in [Language::En, Language::It, Language::Ro] {
        let mut app = App::for_test();
        let _ = app.update(Msg::Tab(Tab::Program));
        app.core.strings = Strings::for_language(lang);
        let label = app.core.strings.share_button.clone();
        let mut ui = ui(&app, 1000.0, 700.0);
        assert!(ui.find(label.as_str()).is_ok(), "{lang:?} label");
        assert!(
            ui.find(selector::id(REFRESH_ID)).is_ok(),
            "{lang:?} refresh"
        );
        ui.click(selector::id(REFRESH_ID)).expect("refresh");
        assert!(
            ui.into_messages()
                .any(|m| matches!(m, Msg::Explorer(ExplorerMsg::Refresh))),
            "{lang:?} refresh is pushed out"
        );
    }
}

#[test]
fn a_long_name_with_no_space_wraps_inside_the_card() {
    // Text bounds are clamped to the card, so a name that does not wrap
    // shows as one cut line. A wrapped one is taller than a short one.
    let long = format!("{}.png", "x".repeat(101));
    let mut app = App::for_test();
    let seq = open(&mut app);
    ready(&mut app, seq);
    received(&mut app, seq);
    let _ = app.update(s(ShareMsg::Event(seq, Event::Received(long.clone()))));
    let mut ui = ui(&app, 1280.0, 800.0);
    let card = ui.find(selector::id(CARD_ID)).unwrap().bounds();
    let short = ui.find("a.png").unwrap().bounds();
    let wrapped = ui.find(long.as_str()).unwrap().bounds();
    assert!(wrapped.height > short.height * 1.5, "{wrapped:?}");
    assert!(wrapped.x + wrapped.width <= card.x + card.width);
}
