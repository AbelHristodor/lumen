# Receive Files Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. The first one is recommended. Steps use checkbox `- [ ]` syntax for tracking.

**Goal:** People in the hall scan a QR code in Lumen and send media from a phone browser into the Lumen folder over the local network.

**Architecture:** A Receive button in the media explorer opens a modal card with a QR code. While the card is open an Axum server listens on the LAN address of the computer. It serves one upload page and streams each file to a hidden temp file in the Lumen folder, then renames it. Pure helpers live in `sda-core`. The server, the state and the view live in `sda-app`.

**Tech Stack:** Rust, Iced 0.14 with its `qr_code` feature, Axum with `http1` and `tokio` and `multipart`, Tokio `net` and `fs`, `getrandom`.

**Spec:** `docs/research/2026-12-28-local-file-transfer.md`

## Global Constraints

- Plain HTTP. No TLS.
- The Lumen folder is `Lumen` in the home folder. The explorer opens it when no folder is saved.
- The size cap is 4 GB for each file.
- Only extensions that `sda_core::media::kind_of` knows are accepted.
- The server runs only while the card is open. A new random token for each opening.
- The server binds to the LAN address and never to every interface. It refuses to start on an address that is not private.
- One opening of the card takes at most 500 files and 20 GB in total.
- An upload that sends no byte for 30 seconds is dropped and its temp file removed.
- At most 32 connections at a time.
- Every received file is logged at info level with the address of its sender.
- A received file is written to a name that starts with a dot and renamed when complete. An existing file is never overwritten.
- The file input has no `accept` attribute.
- Every new UI string exists in En, It and Ro in `crates/sda-core/src/i18n.rs`.
- No new native library. `cargo test -p sda-app --test link_test` stays green.
- No test writes to the real home folder. Tests use `Paths.inbox` under a temp dir.
- Check the Axum and Iced API names on docs.rs for the versions cargo resolves before use.
- Commit after each task. End with `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Left out

Resume, parallel uploads, HTTPS, mDNS names, a hotspot, a choice between several adapters, the QR code on the projector, a new icon glyph, a content security policy, a constant time token compare, the sender shown in the card. The card is modal, so the operator closes it before working on the program.

## Security

Who can attack: anyone on the same Wi-Fi. A person who scanned the QR code holds the token.

| Threat | Answer | Task |
|---|---|---|
| A stranger on the Wi-Fi uploads files | A random token of 128 bits in the URL. Every other path gives 404 | 3 |
| The server stays reachable after use | It runs only while the modal card is open. A new token each time | 4 |
| The server is reachable from the Internet | It binds to one address and only when that address is private | 1, 4 |
| A file name escapes the folder or replaces a file | `clean_name` keeps the last path part. Rename never overwrites | 1, 3 |
| A name that Windows treats as a device, such as `CON.mp4` | `clean_name` puts `_` in front | 1 |
| Someone fills the disk | 4 GB for a file. 500 files and 20 GB for one opening | 3 |
| Stalled or many connections use up the app | 30 seconds with no byte ends an upload. 32 connections at most | 3 |
| A hostile program is uploaded | Only media extensions are kept. Nothing received is ever run | 1, 3 |
| The token leaks through the browser | The page loads nothing from outside. `Referrer-Policy: no-referrer` and `Cache-Control: no-store` | 3 |
| Nobody knows who sent a file | The log names each file and the address of its sender | 3 |

Risks the owner accepts:

- The transfer is not encrypted. A person on the same Wi-Fi who records traffic can read the files and the token. The token then works until the card closes.
- A received file is as trusted as a file from a USB stick. The explorer makes its tile picture with the image decoder, ffmpeg or LibreOffice with no click. The image decoder stops at 512 MB of memory. ffmpeg and LibreOffice have no such limit here.
- A person on the Wi-Fi can hold all 32 connections and block uploads for others. Lumen itself keeps running.

## Review Focus

1. An upload dies midway because the phone locks or leaves the Wi-Fi. No partial file shows and the temp file is removed. Test in Task 3.
2. Two people send a file of the same name at the same moment. Both are kept. Test in Task 3.
3. A file name holds path parts, control characters or 300 letters. The file lands in the Lumen folder under a safe name. Tests in Task 1 and Task 3.
4. The operator closes the card during an upload. That upload ends well and the file shows in the explorer. No new upload starts. Test in Task 3 and Task 4.
5. The computer has no network when the card opens. The card says so. Test in Task 4.

## File Structure

| File | Job |
|---|---|
| `crates/sda-core/src/share.rs` | New. `clean_name`, `free_path`, `lan_ip`, `MAX_BYTES` |
| `crates/sda-core/src/library.rs` | `inbox_dir` |
| `crates/sda-core/tests/share_test.rs` | New. Name and path tests |
| `crates/sda-app/src/share.rs` | New. The Axum server, the upload page, the token |
| `crates/sda-app/src/msg/share.rs` | New. `ShareMsg` |
| `crates/sda-app/src/state/share.rs` | New. `ShareState` and `update` |
| `crates/sda-app/src/view/share.rs` | New. The card with the QR code |
| `crates/sda-app/src/view/explorer.rs` | The Receive button in `head` |
| `crates/sda-app/src/view/program.rs` | Pushes the card as the last layer |
| `crates/sda-app/src/state/core.rs` | `Paths.inbox` |
| `crates/sda-app/src/workers.rs` | `start_folder` and `explorer_start` take the inbox |
| `crates/sda-app/src/app.rs` | `App.share`, `Msg::Share`, Escape, tab switch |
| `crates/sda-app/src/state/tour.rs` | The tour closes the card |
| `crates/sda-app/tests/share_test.rs` | New. Server over TCP, state and view |

---

### Task 1: Core helpers

**Files:**
- Create: `crates/sda-core/src/share.rs`, `crates/sda-core/tests/share_test.rs`
- Modify: `crates/sda-core/src/lib.rs`, `crates/sda-core/src/library.rs`

**Interfaces:**
- Produces:

```rust
// sda_core::share
pub const MAX_BYTES: u64 = 4 << 30;
pub const SESSION_BYTES: u64 = 20 << 30;
pub const SESSION_FILES: usize = 500;
pub const STALL: Duration = Duration::from_secs(30);
/// True for a private or link local IPv4 address. False for every other address.
pub fn is_lan(ip: IpAddr) -> bool;
/// The last path part of `raw`, made safe. None when media::kind_of does not know it.
pub fn clean_name(raw: &str) -> Option<String>;
/// `dir/name`, else `dir/stem 2.ext`, `dir/stem 3.ext` and so on. The first that does not exist.
pub fn free_path(dir: &Path, name: &str) -> PathBuf;
/// The address this computer uses on the LAN.
pub fn lan_ip() -> Option<IpAddr>;
// sda_core::library
pub fn inbox_dir() -> PathBuf; // home_dir().join("Lumen")
```

`clean_name` rules in order: split on `/` and `\` and keep the last part. Drop control characters. Replace each of `<>:"|?*` with `_`. Trim spaces. Strip leading dots. Cut the stem to 100 characters. Return None when the stem is empty or `kind_of` gives None. Put `_` in front when the stem without regard to case is `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9` or `LPT1` to `LPT9`.

`lan_ip` binds a UDP socket to `0.0.0.0:0`, connects it to `1.1.1.1:80` and reads `local_addr`. No packet is sent. Add this comment above it: `// shortcut: needs a default route, list the interfaces if a hotspot with no Internet must work`. It gets no test.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn clean_name_keeps_a_plain_media_name() {
    assert_eq!(clean_name("song.mp3").as_deref(), Some("song.mp3"));
}
#[test] fn clean_name_drops_every_path_part() {
    assert_eq!(clean_name("../../etc/passwd.mp4").as_deref(), Some("passwd.mp4"));
    assert_eq!(clean_name("C:\\Users\\x\\clip.MOV").as_deref(), Some("clip.MOV"));
}
#[test] fn clean_name_never_gives_a_hidden_name() {
    assert_eq!(clean_name("..hidden.mp4").as_deref(), Some("hidden.mp4"));
    assert_eq!(clean_name(".mp4"), None);
}
#[test] fn clean_name_replaces_characters_windows_refuses() {
    assert_eq!(clean_name("a\u{0}b:c*.png").as_deref(), Some("ab_c_.png"));
}
#[test] fn clean_name_refuses_what_lumen_cannot_show() {
    for n in ["notes.txt", "run.exe", "", "mp4", "   "] { assert_eq!(clean_name(n), None, "{n}"); }
}
#[test] fn clean_name_cuts_a_long_stem_and_keeps_the_extension() {
    let n = clean_name(&format!("{}.mp4", "a".repeat(300))).unwrap();
    assert_eq!(n.chars().count(), 104);
    assert!(n.ends_with(".mp4"));
}
#[test] fn clean_name_defuses_windows_device_names() {
    assert_eq!(clean_name("CON.mp4").as_deref(), Some("_CON.mp4"));
    assert_eq!(clean_name("lpt1.png").as_deref(), Some("_lpt1.png"));
    assert_eq!(clean_name("CONCERT.mp4").as_deref(), Some("CONCERT.mp4"));
}
#[test] fn is_lan_takes_private_addresses_only() {
    for a in ["192.168.1.5", "10.0.0.7", "172.20.10.2", "169.254.3.4"] { assert!(is_lan(a.parse().unwrap()), "{a}"); }
    for a in ["8.8.8.8", "172.32.0.1", "127.0.0.1", "0.0.0.0", "2001:db8::1"] { assert!(!is_lan(a.parse().unwrap()), "{a}"); }
}
#[test] fn free_path_counts_up_past_taken_names() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a.mp4"));
    std::fs::write(d.path().join("a.mp4"), b"x").unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a 2.mp4"));
    std::fs::write(d.path().join("a 2.mp4"), b"x").unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a 3.mp4"));
}
```

- [ ] **Step 2: Run `cargo test -p sda-core --test share_test`. Expected: it does not compile, `share` is missing.**
- [ ] **Step 3: Implement the items above and add `pub mod share;` to `lib.rs`.**
- [ ] **Step 4: Run `cargo test -p sda-core --test share_test`. Expected: 9 passed.**
- [ ] **Step 5: Commit `feat(core): safe names for received files`.**

### Task 2: The explorer opens the Lumen folder by default

**Files:**
- Modify: `crates/sda-app/src/state/core.rs`, `crates/sda-app/src/workers.rs:31-50`, `crates/sda-app/src/state/explorer.rs:93-101`, `crates/sda-app/src/app.rs` at the test constructor
- Test: `crates/sda-app/tests/explorer_test.rs`

**Interfaces:**
- Consumes: `sda_core::library::inbox_dir`
- Produces:

```rust
// Paths
pub inbox: PathBuf, // library::inbox_dir() in the standard paths, `<root>/Lumen` in for_test
// workers
pub fn explorer_start(seq: u64, saved: Option<PathBuf>, inbox: PathBuf) -> Task<Msg>;
pub fn start_folder(saved: Option<PathBuf>, inbox: &Path) -> Start;
```

`start_folder` with no saved folder runs `create_dir_all(inbox)`. When that works the inbox is the start folder and `gone` is false. When it fails the home folder is the start folder as today. `Config.media_dir` is not written by this path.

- [ ] **Step 1: Write the failing tests.** Change the helper `started` to pass `&app.core.paths.inbox`. Replace `the_first_opening_shows_the_home_folder_by_its_word` at line 393 with:

```rust
#[test] fn the_first_opening_shows_the_lumen_folder_and_makes_it() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    started(&mut app);
    assert_eq!(app.explorer.dir, app.core.paths.inbox);
    assert!(app.core.paths.inbox.is_dir());
    assert!(app.explorer.gone.is_none());
    assert_eq!(app.core.cfg.media_dir, None);
}
#[test] fn a_saved_folder_still_wins_over_the_lumen_folder() {
    let d = church();
    let s = workers::start_folder(Some(d.path().to_path_buf()), &d.path().join("Lumen"));
    assert_eq!(s.dir, d.path());
    assert!(!d.path().join("Lumen").exists());
}
```

- [ ] **Step 2: Run `cargo test -p sda-app --test explorer_test`. Expected: it does not compile.**
- [ ] **Step 3: Add `Paths.inbox`, change the two worker signatures and their one caller in `explorer::opened`.**
- [ ] **Step 4: Run `cargo test -p sda-app --test explorer_test`. Expected: all pass. The home word test at line 690 still passes unchanged.**
- [ ] **Step 5: Commit `feat(explorer): open the Lumen folder by default`.**

### Task 3: The upload server

**Files:**
- Create: `crates/sda-app/src/share.rs`, `crates/sda-app/tests/share_test.rs`
- Modify: `crates/sda-app/Cargo.toml`, `crates/sda-app/src/lib.rs`

**Interfaces:**
- Consumes: `sda_core::share::{clean_name, free_path}`
- Produces:

```rust
// sda_app::share
#[derive(Debug, Clone)]
pub enum Event { Ready(String /* url */), Failed(String), Received(String /* file name */) }
/// The texts of the upload page.
#[derive(Debug, Clone)]
pub struct Page { pub title: String, pub hint: String, pub send: String, pub done: String, pub failed: String }
pub struct Setup {
    pub dir: PathBuf, pub token: String, pub page: Page,
    pub cap: u64,            // one file
    pub session_bytes: u64,  // all files of this opening
    pub session_files: usize,
    pub stall: Duration,
}
/// 16 random bytes as 32 hex characters, from getrandom.
pub fn token() -> String;
/// Serve until `stop` resolves or its sender is dropped. Running uploads end first.
pub async fn serve(
    listener: tokio::net::TcpListener,
    setup: Setup,
    events: iced::futures::channel::mpsc::Sender<Event>,
    stop: tokio::sync::oneshot::Receiver<()>,
);
```

Dependencies in `sda-app`: `axum` with `default-features = false` and features `http1`, `tokio`, `multipart`. Tokio gains `net`, `fs`, `io-util`, `sync`. `getrandom`, the newest version already in `Cargo.lock`.

Behavior of `serve`:
- At start it creates `dir` and removes every file in it named `.lumen-*.part`.
- `GET /{token}` gives the page. `POST /{token}/upload` takes multipart. Every other path and every wrong token gives 404.
- The page is one HTML string with a viewport meta tag, a form with `<input type="file" name="file" multiple>`, a Send button and a `<progress>`. A short script sends the form with `XMLHttpRequest`, feeds `upload.onprogress` into the bar and shows `done` on 200 and `failed` otherwise.
- The upload route sets `DefaultBodyLimit::disable()`. For each field with a file name: `clean_name` it. None marks the request as skipped and drains the field. Else create `.lumen-<first 8 of token>-<counter>.part` in `dir` and write the field chunk by chunk with Tokio. More than `cap` bytes removes the temp file and answers 413. Any read or write error removes the temp file.
- At the end of a field take one `tokio::sync::Mutex` shared by all requests, call `free_path`, rename, release, then send `Event::Received(name)` with `send().await`.
- Answer 200 when every file was saved and 422 when any was skipped.
- A field with no file name ends the request with 400.
- Each chunk read runs under `tokio::time::timeout(stall, ..)`. A timeout removes the temp file and closes the request.
- Two counters shared by all requests hold the files and the bytes of this opening. A file that would pass `session_files` or `session_bytes` removes its temp file and answers 413.
- The listener takes at most 32 connections at a time. Use `ListenerExt::limit_connections` when the resolved Axum has it, else a `tokio::sync::Semaphore` around accept.
- The page answer carries `Referrer-Policy: no-referrer`, `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. The page loads nothing from another origin.
- Serve with connect info and log `received <name> from <address>` at info level for each saved file.
- Shutdown is `axum::serve(..).with_graceful_shutdown(..)` on `stop`.

- [ ] **Step 1: Write the failing tests.** Each test builds a multi thread Tokio runtime, binds `127.0.0.1:0`, spawns `serve` with token `tok` and a temp dir, and talks to it with `ureq` or a raw `TcpStream`. One helper `post(port, token, &[(name, bytes)]) -> u16` builds the multipart body by hand. One helper `names(dir) -> Vec<String>` lists every entry, hidden ones too, sorted.

```rust
#[test] fn an_upload_lands_whole_and_is_reported() {
    // post [("clip.mp4", b"0123456789")] -> 200
    // read(dir/clip.mp4) == b"0123456789", names(dir) == ["clip.mp4"]
    // the next event is Event::Received("clip.mp4")
}
#[test] fn the_page_is_served_only_under_the_token() {
    // GET /tok -> 200, body contains `type="file"` and `multiple` and no `accept=`
    // GET /nope -> 404, GET / -> 404
}
#[test] fn a_wrong_token_writes_nothing() {
    // post to token "nope" -> 404, names(dir) is empty
}
#[test] fn a_file_lumen_cannot_show_is_skipped_and_the_rest_is_kept() {
    // post [("run.exe", b"x"), ("a.png", b"y")] -> 422, names(dir) == ["a.png"]
}
#[test] fn a_file_over_the_cap_leaves_nothing_behind() {
    // cap 10, post [("big.mp4", 11 bytes)] -> 413, names(dir) is empty
}
#[test] fn a_path_in_the_name_stays_in_the_folder() {
    // dir = tmp/in, post [("../evil.mp4", b"x")] -> 200
    // names(tmp/in) == ["evil.mp4"], tmp/evil.mp4 does not exist
}
#[test] fn the_same_name_sent_at_the_same_moment_keeps_both() {
    // two threads post [("clip.mp4", ..)] at once -> both 200
    // names(dir) == ["clip 2.mp4", "clip.mp4"]
}
#[test] fn an_upload_that_dies_midway_leaves_no_file() {
    // raw TcpStream: send the headers with Content-Length 1000 and 100 body bytes, then drop it
    // within 2 s names(dir) is empty
}
#[test] fn stop_lets_a_running_upload_end_and_refuses_the_next() {
    // raw TcpStream: send headers and half the body, drop the stop sender, send the rest -> 200
    // names(dir) == ["clip.mp4"], then a new TcpStream::connect to the port fails within 2 s
}
#[test] fn a_stalled_upload_is_dropped_after_the_stall_time() {
    // stall 200 ms. raw TcpStream: send the headers and 100 of 1000 body bytes, keep the socket open
    // within 2 s names(dir) is empty
}
#[test] fn the_session_stops_at_its_file_count() {
    // session_files 2, post three files one by one -> 200, 200, 413, names(dir) has 2 entries
}
#[test] fn the_session_stops_at_its_byte_total() {
    // session_bytes 15, post 10 bytes then 10 bytes -> 200, 413, names(dir) has 1 entry
}
#[test] fn the_page_does_not_leak_the_token() {
    // GET /tok -> header referrer-policy is "no-referrer", cache-control is "no-store"
    // the body holds no "http://" and no "https://" and no "//"
}
#[test] fn a_field_with_no_file_is_refused() {
    // post a multipart body with one plain text field -> 400, names(dir) is empty
}
#[test] fn old_part_files_are_removed_at_start() {
    // write dir/.lumen-old-1.part before serve, GET /tok -> 200, names(dir) is empty
}
#[test] fn token_is_32_hex_characters_and_changes() {
    // token().len() == 32, all ascii hex, token() != token()
}
```

- [ ] **Step 2: Run `cargo test -p sda-app --test share_test`. Expected: it does not compile, `share` is missing.**
- [ ] **Step 3: Add the dependencies and implement `share.rs`.**
- [ ] **Step 4: Run `cargo test -p sda-app --test share_test`. Expected: 16 passed.**
- [ ] **Step 5: Run `cargo test -p sda-app --test link_test`. Expected: pass.**
- [ ] **Step 6: Commit `feat(share): upload server for the Lumen folder`.**

### Task 4: State, messages and strings

**Files:**
- Create: `crates/sda-app/src/msg/share.rs`, `crates/sda-app/src/state/share.rs`
- Modify: `crates/sda-app/src/msg.rs`, `crates/sda-app/src/app.rs`, `crates/sda-app/src/state/tour.rs:195-200`, `crates/sda-app/src/share.rs`, `crates/sda-core/src/i18n.rs`
- Test: `crates/sda-app/tests/share_test.rs`

**Interfaces:**
- Consumes: `share::{Event, Page, Setup, serve, token}`, `sda_core::share::{lan_ip, is_lan, MAX_BYTES, SESSION_BYTES, SESSION_FILES, STALL}`, `Paths.inbox`, `ExplorerMsg::Open`, `ExplorerMsg::Refresh`
- Produces:

```rust
// msg/share.rs
#[derive(Debug, Clone)]
pub enum ShareMsg { Open, Close, Event(u64, share::Event) }
// msg.rs
Msg::Share(ShareMsg)
// state/share.rs
#[derive(Default)]
pub enum Body { #[default] Closed, Starting, Ready { url: String, qr: iced::widget::qr_code::Data }, Failed }
#[derive(Default)]
pub struct ShareState {
    pub body: Body,
    pub seq: u64,
    pub received: Vec<String>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}
impl ShareState { pub fn is_open(&self) -> bool; }
pub fn update(app: &mut App, msg: ShareMsg) -> Task<Msg>;
pub fn close(app: &mut App);
// share.rs
/// Finds the LAN address, binds port 0 on it, sends Ready with `http://<addr>:<port>/<token>`, then serves.
/// Sends Failed and ends when there is no address, when `is_lan` refuses it or when the bind fails.
pub fn stream(setup: Setup, stop: oneshot::Receiver<()>) -> impl Stream<Item = Event>;
```

Rules of `update`:
- `Open` does nothing while the tour is open or the card is open. Else it bumps `seq`, sets `Starting`, clears `received`, keeps the stop sender, moves the explorer to `paths.inbox` through `ExplorerMsg::Open` and returns `Task::run(share::stream(..), move |e| Msg::Share(ShareMsg::Event(seq, e)))`. `share::stream` is built with `iced::stream::channel`. `lan_ip` runs in `spawn_blocking`.
- `Close` and `close` set `Closed` and drop the stop sender. That stops the server.
- `Event(seq, Ready(url))` and `Event(seq, Failed(_))` with a `seq` that is not the current one or with a closed card are dropped. `Failed` logs the text with `log::warn!`.
- `Event(_, Received(name))` is taken with any `seq` and with a closed card. It pushes the name when the card is open. It sends `ExplorerMsg::Refresh` when `explorer.dir == paths.inbox`.
- `Msg::Clear` closes the card first, before the hymnals branch. `App::open_tab` calls `share::close`. `TourMsg::Open` calls `share::close`.

Strings. Add to `Strings` and to all three languages:

| Field | En | It | Ro |
|---|---|---|---|
| `share_button` | Receive | Ricevi | Primește |
| `share_title` | Receive files | Ricevi file | Primește fișiere |
| `share_hint` | Scan with a phone on the same Wi-Fi. Files land in the Lumen folder. | Scansiona con un telefono sulla stessa rete Wi-Fi. I file arrivano nella cartella Lumen. | Scanează cu un telefon din aceeași rețea Wi-Fi. Fișierele ajung în dosarul Lumen. |
| `share_starting` | Starting… | Avvio… | Se pornește… |
| `share_no_network` | No network found. Connect this computer to the Wi-Fi and open this again. | Nessuna rete trovata. Collega questo computer al Wi-Fi e riapri. | Nu s-a găsit nicio rețea. Conectează acest computer la Wi-Fi și deschide din nou. |
| `share_trouble` | The phone cannot open the page? Allow Lumen in the firewall. Guest Wi-Fi often blocks this. The transfer is not encrypted. | Il telefono non apre la pagina? Consenti Lumen nel firewall. Il Wi-Fi per ospiti spesso lo blocca. Il trasferimento non è cifrato. | Telefonul nu deschide pagina? Permite Lumen în firewall. Rețeaua Wi-Fi pentru oaspeți blochează des acest lucru. Transferul nu este criptat. |
| `share_received` | Received | Ricevuti | Primite |
| `share_page_title` | Send files to Lumen | Invia file a Lumen | Trimite fișiere către Lumen |
| `share_page_hint` | Keep this page open until it says done. | Tieni aperta questa pagina finché non dice fatto. | Ține pagina deschisă până scrie gata. |
| `share_page_send` | Send | Invia | Trimite |
| `share_page_done` | Done. You can send more. | Fatto. Puoi inviarne altri. | Gata. Poți trimite și altele. |
| `share_page_failed` | Some files were not sent. Lumen takes pictures, videos, sound and slides up to 4 GB. | Alcuni file non sono stati inviati. Lumen accetta immagini, video, audio e presentazioni fino a 4 GB. | Unele fișiere nu au fost trimise. Lumen primește imagini, video, sunet și prezentări de cel mult 4 GB. |

- [ ] **Step 1: Write the failing tests.** Helper `s(m: ShareMsg) -> Msg`. Helper `open(app) -> u64` sends `Tab::Program` then `ShareMsg::Open` and returns `app.share.seq`.

```rust
#[test] fn open_starts_and_shows_the_lumen_folder() {
    // after open: body is Starting, explorer.dir == paths.inbox
}
#[test] fn ready_keeps_the_url() {
    // Event(seq, Ready("http://10.0.0.5:4000/tok")) -> body is Ready with that url
}
#[test] fn a_ready_of_an_older_opening_is_dropped() {
    // open, Close, open -> Event(first seq, Ready(..)) leaves body Starting
}
#[test] fn no_network_shows_as_failed() {
    // Event(seq, Failed("no address")) -> body is Failed
}
#[test] fn a_received_file_is_listed_and_the_folder_is_read_again() {
    // Ready, note explorer.seq, Event(seq, Received("a.png"))
    // share.received == ["a.png"], explorer.seq grew by 1
}
#[test] fn a_file_that_ends_after_close_still_refreshes_the_lumen_folder() {
    // Close, note explorer.seq, Event(seq, Received("a.png")) -> explorer.seq grew by 1, received is empty
}
#[test] fn a_received_file_leaves_another_folder_alone() {
    // Close, ExplorerMsg::Open(other dir), note explorer.seq, Received -> explorer.seq unchanged
}
#[test] fn escape_a_tab_switch_and_the_tour_close_the_card() {
    // open + Msg::Clear -> Closed. open + Msg::Tab(Tab::Hymns) -> Closed. open + TourMsg::Open -> Closed
}
#[test] fn open_twice_keeps_one_session() {
    // open, ShareMsg::Open again -> seq unchanged
}
```

- [ ] **Step 2: Run `cargo test -p sda-app --test share_test`. Expected: it does not compile.**
- [ ] **Step 3: Implement the messages, the state, `share::stream`, the wiring and the strings.**
- [ ] **Step 4: Run `cargo test -p sda-app --test share_test` and `cargo test -p sda-core --test i18n_test`. Expected: all pass.**
- [ ] **Step 5: Commit `feat(share): state and strings of the receive card`.**

### Task 5: The Receive button and the card

**Files:**
- Create: `crates/sda-app/src/view/share.rs`
- Modify: `crates/sda-app/Cargo.toml` to add `qr_code` to the Iced features, `crates/sda-app/src/view/explorer.rs:55-65`, `crates/sda-app/src/view/program.rs` after the last layer push, `crates/sda-app/src/view.rs` or the module list that names the views
- Test: `crates/sda-app/tests/share_test.rs`

**Interfaces:**
- Consumes: `ShareState`, `Body`, `ShareMsg`, the `share_*` strings
- Produces:

```rust
// view/share.rs
pub const BUTTON_ID: &str = "share_open";
pub const CARD_ID: &str = "share_card";
/// The scrim and the card. None while the card is closed.
pub fn layer(app: &App) -> Option<Element<'_, Msg>>;
```

Layout:
- `explorer::head` gains a small text button with `share_button` between the title and Refresh. It sits in a container with `BUTTON_ID` and sends `ShareMsg::Open`. It keeps the head 28 high.
- The card follows `view::hymnals::modal`: a scrim, then `center(opaque(card(..)))`. Width 420. A click on the scrim sends `ShareMsg::Close`. The head row has `share_title` and an `Icon::X` button that sends `ShareMsg::Close`.
- `Starting` shows `share_starting`. `Failed` shows `share_no_network`.
- `Ready` shows the QR code at 280 by 280 on a white square with 12 of padding, so it scans on every app palette. Under it the URL as text at size 13, then `share_hint`, then `share_trouble` in the muted color.
- With received files it shows `share_received` and the last five names, newest first.

- [ ] **Step 1: Write the failing tests** with the `iced_test` Simulator on the Program tab at 1280 by 800.

```rust
#[test] fn the_receive_button_opens_the_card() {
    // click the container BUTTON_ID -> the messages hold Msg::Share(ShareMsg::Open)
}
#[test] fn the_card_shows_the_url_and_the_hint() {
    // open, Ready("http://10.0.0.5:4000/tok") -> the view finds that url text and share_hint
}
#[test] fn the_card_says_when_there_is_no_network() {
    // open, Failed -> the view finds share_no_network and finds no url
}
#[test] fn the_card_lists_received_files() {
    // Ready, Received("a.png") -> the view finds "a.png"
}
#[test] fn the_receive_button_fits_the_narrow_column_in_every_language() {
    // window 1000 by 700, for En, It, Ro: the view finds the share_button text and the container REFRESH_ID
}
```

- [ ] **Step 2: Run `cargo test -p sda-app --test share_test`. Expected: the five new tests fail.**
- [ ] **Step 3: Enable the feature and implement the button, `view/share.rs` and the layer push.**
- [ ] **Step 4: Run `cargo test -p sda-app`. Expected: all pass.**
- [ ] **Step 5: Commit `feat(share): receive card with a QR code`.**

### Task 6: Real phone check and docs

**Files:**
- Modify: `CHANGELOG.md`, `CLAUDE.md`

- [ ] **Step 1: Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`. Expected: both clean.**
- [ ] **Step 2: Run `cargo run -p sda-app` on this Mac. Open Program, press Receive, scan with a real phone on the same Wi-Fi.** Send one picture from Photos, one video over 200 MB from Files and one pptx. Expected: each shows in the explorer without a Refresh press, the video plays in the Preview, `ls -la ~/Lumen` shows no `.part` file. Close the card and reload the page on the phone. Expected: the page does not load. Write down the seconds the video took.
- [ ] **Step 3: Add a section to `CHANGELOG.md`** under a new top heading for the next version, in the style of v2.6.0: a title `Receive files` and four lines that say what the operator and the sender see.
- [ ] **Step 4: Add a `### Receive files` section to `CLAUDE.md`** after the media explorer bullets. It names `share.rs` in both crates, `ShareState`, the seq rule, the stop sender, the temp name, `Paths.inbox`, the default folder of the explorer and `share_test.rs`. Add the modules to the module lists.
- [ ] **Step 5: Commit `docs: receive files`.**
