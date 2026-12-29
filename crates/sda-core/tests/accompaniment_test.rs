use sda_core::accompaniment::{
    self, download, download_all, load, missing, parse_index, remove, remove_files, size_label,
    stem, sync_index, File, Set,
};
use sda_core::library::{Config, Library};
use sda_core::refresh;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

const INDEX: &str = r#"{ "code": "ro_ic", "files": [
    { "name": "001", "bytes": 3 },
    { "name": "664a", "bytes": 5 },
    { "name": "../x", "bytes": 1 }
] }"#;

/// A server that answers HEAD and GET for the paths in `files` with ETag
/// `"v1"` and 404 for any other path. It counts the GETs.
fn serve(files: HashMap<String, String>) -> (String, Arc<AtomicUsize>) {
    let files = files
        .into_iter()
        .map(|(k, v)| {
            let n = v.len();
            (k, (v.into_bytes(), n))
        })
        .collect();
    serve_raw(files)
}

/// Like `serve` with a declared length for each body. A length past the
/// body makes the server close the connection in the middle of it. Each
/// connection gets its own thread, so two downloads can overlap.
fn serve_raw(files: HashMap<String, (Vec<u8>, usize)>) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let gets = Arc::new(AtomicUsize::new(0));
    let count = gets.clone();
    let files = Arc::new(files);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let (files, count) = (files.clone(), count.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let reply = match files.get(&path) {
                    Some((body, len)) => {
                        let mut r = format!(
                        "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
                    )
                    .into_bytes();
                        if method == "GET" {
                            count.fetch_add(1, Ordering::SeqCst);
                            r.extend_from_slice(body);
                        }
                        r
                    }
                    None => {
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_vec()
                    }
                };
                let _ = stream.write_all(&reply);
                let _ = stream.flush();
            });
        }
    });
    (base, gets)
}

#[test]
fn parse_index_reads_the_files_and_drops_an_unsafe_name() {
    let index = parse_index(INDEX).unwrap();
    assert_eq!(index.code, "ro_ic");
    let names: Vec<&str> = index.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["001", "664a"]);
    assert_eq!(index.bytes("664a"), Some(5));
    assert_eq!(index.bytes("../x"), None);
}

#[test]
fn sync_index_saves_the_index_and_skips_an_unchanged_one() {
    let files = HashMap::from([("/audio-ro_ic/index.json".to_string(), INDEX.to_string())]);
    let (base, gets) = serve(files);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("accompaniments");
    sync_index(&base, "ro_ic", &root).unwrap();
    let saved = fs::read_to_string(accompaniment::index_path(&root, "ro_ic")).unwrap();
    assert_eq!(saved, INDEX);
    sync_index(&base, "ro_ic", &root).unwrap();
    assert_eq!(
        gets.load(Ordering::SeqCst),
        1,
        "the same ETag downloads nothing"
    );
}

#[test]
fn sync_index_of_a_hymnal_with_no_release_fails_and_leaves_no_file() {
    let (base, _) = serve(HashMap::new());
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("accompaniments");
    assert!(sync_index(&base, "en_x", &root).is_err());
    assert!(!accompaniment::dir(&root, "en_x").exists());
}

fn write_index(root: &Path) {
    fs::create_dir_all(accompaniment::dir(root, "ro_ic")).unwrap();
    fs::write(accompaniment::index_path(root, "ro_ic"), INDEX).unwrap();
}

#[test]
fn load_counts_a_file_on_disk_only_at_the_size_of_the_index() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    assert!(load(root, "ro_ic").is_none(), "no saved index");
    write_index(root);
    fs::write(accompaniment::file_path(root, "ro_ic", "001"), b"abc").unwrap();
    let set = load(root, "ro_ic").unwrap();
    assert_eq!(set.index.files.len(), 2);
    assert!(set.on_disk.contains("001"));
    assert!(!set.on_disk.contains("664a"), "a missing file");
    fs::write(accompaniment::file_path(root, "ro_ic", "664a"), b"ab").unwrap();
    let set = load(root, "ro_ic").unwrap();
    assert!(!set.on_disk.contains("664a"), "a file of another size");
}

#[test]
fn remove_deletes_one_code_and_keeps_another() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_index(root);
    let other = accompaniment::file_path(root, "en_x", "001");
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&other, b"abc").unwrap();
    remove(root, "ro_ic");
    assert!(!accompaniment::dir(root, "ro_ic").exists());
    assert!(other.is_file());
    remove(root, "ro_ic");
}

/// Guard: a hymnal clean never reaches the accompaniments.
#[test]
fn hymnal_remove_and_force_clean_keep_the_accompaniments() {
    let tmp = tempfile::tempdir().unwrap();
    let hymnal = tmp.path().join("hymnals/ro_ic");
    fs::create_dir_all(&hymnal).unwrap();
    fs::write(hymnal.join("001.txt"), "x").unwrap();
    let root = tmp.path().join("accompaniments");
    write_index(&root);
    let lib = Library {
        name: "Imnuri".into(),
        path: hymnal.to_string_lossy().into_owned(),
        enabled: true,
        code: Some("ro_ic".into()),
        ..Library::default()
    };
    let cfg = Config {
        libraries: vec![lib.clone()],
        ..Config::default()
    };
    refresh::force_clean_installed(&cfg, None);
    assert!(!hymnal.exists(), "the clean ran");
    assert!(load(&root, "ro_ic").is_some());
    fs::create_dir_all(&hymnal).unwrap();
    refresh::remove(&lib);
    assert!(!hymnal.exists());
    assert!(load(&root, "ro_ic").is_some());
}

#[test]
fn stem_is_the_file_name_with_no_extension() {
    assert_eq!(stem(Path::new("/h/ro_ic/001.txt")).as_deref(), Some("001"));
    assert_eq!(
        stem(Path::new("/h/ro_ic/600-699/664a.pptx")).as_deref(),
        Some("664a")
    );
}

const MP3: usize = 200 * 1024;

fn body() -> Vec<u8> {
    (0..MP3).map(|i| (i % 251) as u8).collect()
}

fn mp3(bytes: usize) -> File {
    File {
        name: "150".into(),
        bytes: bytes as u64,
    }
}

/// A server with 150.mp3 as `body` under a declared `len`.
fn serve_mp3(body: Vec<u8>, len: usize) -> String {
    let files = HashMap::from([("/audio-ro_ic/150.mp3".to_string(), (body, len))]);
    serve_raw(files).0
}

/// No target and no `.part` file in the folder of `ro_ic`.
fn nothing_left(root: &Path) {
    let dir = accompaniment::dir(root, "ro_ic");
    let left: Vec<_> = fs::read_dir(&dir)
        .map(|d| d.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_download_writes_the_bytes_of_the_server_and_reports_progress_to_the_end() {
    let base = serve_mp3(body(), MP3);
    let tmp = tempfile::tempdir().unwrap();
    let mut seen = Vec::new();
    let stop = AtomicBool::new(false);
    let path = download(
        &base,
        "ro_ic",
        &mp3(MP3),
        tmp.path(),
        |b| seen.push(b),
        &stop,
    )
    .unwrap();
    assert_eq!(path, accompaniment::file_path(tmp.path(), "ro_ic", "150"));
    assert_eq!(fs::read(&path).unwrap(), body());
    assert!(seen.windows(2).all(|w| w[0] < w[1]), "it grows");
    assert_eq!(seen.last(), Some(&(MP3 as u64)));
}

#[test]
fn a_body_of_another_size_than_the_index_writes_nothing() {
    let base = serve_mp3(body(), MP3);
    let tmp = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    assert!(download(&base, "ro_ic", &mp3(MP3 + 1), tmp.path(), |_| {}, &stop).is_err());
    nothing_left(tmp.path());
}

#[test]
fn a_stop_before_or_during_the_body_writes_nothing() {
    let base = serve_mp3(body(), MP3);
    let tmp = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(true);
    assert!(download(&base, "ro_ic", &mp3(MP3), tmp.path(), |_| {}, &stop).is_err());
    nothing_left(tmp.path());
    let stop = AtomicBool::new(false);
    let r = download(
        &base,
        "ro_ic",
        &mp3(MP3),
        tmp.path(),
        |_| stop.store(true, Ordering::SeqCst),
        &stop,
    );
    assert!(r.is_err());
    nothing_left(tmp.path());
}

#[test]
fn a_connection_that_dies_in_the_body_writes_nothing() {
    let base = serve_mp3(body()[..MP3 / 2].to_vec(), MP3);
    let tmp = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    assert!(download(&base, "ro_ic", &mp3(MP3), tmp.path(), |_| {}, &stop).is_err());
    nothing_left(tmp.path());
}

#[test]
fn a_stale_file_survives_a_failed_download_and_a_good_one_replaces_it() {
    let tmp = tempfile::tempdir().unwrap();
    let target = accompaniment::file_path(tmp.path(), "ro_ic", "150");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"old").unwrap();
    let stop = AtomicBool::new(false);
    let cut = serve_mp3(body()[..MP3 / 2].to_vec(), MP3);
    assert!(download(&cut, "ro_ic", &mp3(MP3), tmp.path(), |_| {}, &stop).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"old");
    let good = serve_mp3(body(), MP3);
    download(&good, "ro_ic", &mp3(MP3), tmp.path(), |_| {}, &stop).unwrap();
    assert_eq!(fs::read(&target).unwrap(), body());
}

#[test]
fn two_downloads_of_one_file_at_once_both_end_well() {
    let base = serve_mp3(body(), MP3);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let stop = AtomicBool::new(false);
    // The second download runs whole in the middle of the first.
    let mut inner = None;
    let outer = download(
        &base,
        "ro_ic",
        &mp3(MP3),
        root,
        |_| {
            if inner.is_none() {
                inner = Some(download(&base, "ro_ic", &mp3(MP3), root, |_| {}, &stop));
            }
        },
        &stop,
    );
    let inner = inner.unwrap();
    assert!(outer.is_ok() && inner.is_ok(), "{outer:?} {inner:?}");
    let target = accompaniment::file_path(root, "ro_ic", "150");
    assert_eq!(fs::read(&target).unwrap(), body());
    let left: Vec<_> = fs::read_dir(accompaniment::dir(root, "ro_ic"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left, ["150.mp3"]);
}

#[test]
fn missing_lists_what_is_not_on_disk_in_index_order() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_index(root);
    let set = load(root, "ro_ic").unwrap();
    let names: Vec<String> = missing(&set).into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["001", "664a"]);
    fs::write(accompaniment::file_path(root, "ro_ic", "001"), b"abc").unwrap();
    fs::write(accompaniment::file_path(root, "ro_ic", "664a"), b"stale!").unwrap();
    let set = load(root, "ro_ic").unwrap();
    let names: Vec<String> = missing(&set).into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["664a"], "a stale file is missing");
}

/// 001, 002 and 003 with 002 served at the wrong size.
fn three() -> (String, Vec<File>) {
    let files = HashMap::from([
        ("/audio-ro_ic/001.mp3".to_string(), (b"one".to_vec(), 3)),
        ("/audio-ro_ic/002.mp3".to_string(), (b"twotwo".to_vec(), 6)),
        ("/audio-ro_ic/003.mp3".to_string(), (b"three".to_vec(), 5)),
    ]);
    let index = [("001", 3), ("002", 3), ("003", 5)]
        .map(|(name, bytes)| File {
            name: name.into(),
            bytes,
        })
        .to_vec();
    (serve_raw(files).0, index)
}

#[test]
fn download_all_lands_each_file_and_goes_on_after_a_failure() {
    let (base, files) = three();
    let tmp = tempfile::tempdir().unwrap();
    let mut landed = Vec::new();
    let stop = AtomicBool::new(false);
    let summary = download_all(
        &base,
        "ro_ic",
        &files,
        tmp.path(),
        |n| landed.push(n.to_string()),
        &stop,
    );
    assert_eq!(landed, ["001", "003"]);
    assert_eq!(summary.landed, 2);
    assert_eq!(summary.failed.len(), 1);
    assert_eq!(summary.failed[0].0, "002");
    assert_eq!(
        fs::read(accompaniment::file_path(tmp.path(), "ro_ic", "003")).unwrap(),
        b"three"
    );
    assert!(!accompaniment::file_path(tmp.path(), "ro_ic", "002").exists());
}

#[test]
fn a_stop_during_download_all_ends_it_and_keeps_what_landed() {
    let (base, files) = three();
    let tmp = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let summary = download_all(
        &base,
        "ro_ic",
        &files,
        tmp.path(),
        |_| stop.store(true, Ordering::SeqCst),
        &stop,
    );
    assert_eq!(summary.landed, 1);
    assert!(summary.failed.is_empty(), "a stop is no failure");
    let left: Vec<_> = fs::read_dir(accompaniment::dir(tmp.path(), "ro_ic"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left, ["001.mp3"]);
}

#[test]
fn remove_files_keeps_the_index_and_its_stamp() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write_index(root);
    let stamp = accompaniment::index_path(root, "ro_ic").with_extension("json.etag");
    fs::write(&stamp, "\"v1\"").unwrap();
    let dir = accompaniment::dir(root, "ro_ic");
    fs::write(dir.join("001.mp3"), b"abc").unwrap();
    fs::write(dir.join("664a.mp3.1-2.part"), b"ab").unwrap();
    remove_files(root, "ro_ic");
    let mut left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["index.json", "index.json.etag"]);
    let set: Set = load(root, "ro_ic").unwrap();
    assert_eq!(set.index.files.len(), 2);
    assert!(set.on_disk.is_empty());
}

#[test]
fn size_label_gives_mb_and_gb() {
    assert_eq!(size_label(3_525_632), "4 MB");
    assert_eq!(size_label(999_000_000), "999 MB");
    assert_eq!(size_label(3_200_000_000), "3.2 GB");
}
