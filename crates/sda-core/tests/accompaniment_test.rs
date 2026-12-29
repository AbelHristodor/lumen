use sda_core::accompaniment::{self, load, parse_index, remove, stem, sync_index};
use sda_core::library::{Config, Library};
use sda_core::refresh;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const INDEX: &str = r#"{ "code": "ro_ic", "files": [
    { "name": "001", "bytes": 3 },
    { "name": "664a", "bytes": 5 },
    { "name": "../x", "bytes": 1 }
] }"#;

/// A server that answers HEAD and GET for the paths in `files` with ETag
/// `"v1"` and 404 for any other path. It counts the GETs.
fn serve(files: HashMap<String, String>) -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let gets = Arc::new(AtomicUsize::new(0));
    let count = gets.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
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
                Some(body) => {
                    if method == "GET" {
                        count.fetch_add(1, Ordering::SeqCst);
                    }
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    if method == "GET" {
                        head + body
                    } else {
                        head
                    }
                }
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string(),
            };
            stream.write_all(reply.as_bytes()).unwrap();
            let _ = stream.flush();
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
