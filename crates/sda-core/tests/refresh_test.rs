use sda_core::hymnal::HymnalInfo;
use sda_core::library::{Config, Library};
use sda_core::refresh::{
    fetch_index, first_run, force_clean_installed, index_with_cache, install, new_hymnals, remove,
    sync_installed,
};
use sda_core::sync::SyncOutcome;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

/// Minimal HTTP server. Answers HEAD and GET from a path to body map and
/// 404 for any other path. Returns the base address.
fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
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
            let (status, body) = match routes.iter().find(|(p, _)| *p == path) {
                Some((_, body)) => ("200 OK", body.clone()),
                None => ("404 Not Found", Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            if method == "GET" {
                stream.write_all(&body).unwrap();
            }
            let _ = stream.flush();
        }
    });
    base
}

fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

const SONG: &[u8] = b"Title: Har\nNumber: 1\n\n[Verse 1]\nHar mare\n";
const INDEX: &str = r#"[{"code":"ro_ic","name":"Imnuri","abbreviation":"IC","language":"Rom","songs":1,"default":true}]"#;

fn info() -> HymnalInfo {
    sda_core::hymnal::parse_index(INDEX).unwrap().remove(0)
}

fn catalog() -> String {
    serve(vec![
        ("/hymnals.json", INDEX.as_bytes().to_vec()),
        ("/ro_ic.zip", zip_with(&[("001.txt", SONG)])),
    ])
}

#[test]
fn install_downloads_one_hymnal_and_remove_deletes_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let lib = install(&catalog(), &info(), &dir).unwrap();
    assert_eq!(lib.code.as_deref(), Some("ro_ic"));
    assert!(dir.join("ro_ic/001.txt").is_file());
    assert!(dir.join("ro_ic.etag").is_file());

    remove(&lib);
    assert!(!dir.join("ro_ic").exists());
    assert!(!dir.join("ro_ic.etag").exists());
}

#[test]
fn remove_and_force_clean_never_touch_a_user_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("1.txt"), SONG).unwrap();
    let user = Library {
        name: "mine".into(),
        path: folder.to_string_lossy().to_string(),
        enabled: true,
        ..Library::default()
    };
    remove(&user);
    assert!(folder.join("1.txt").is_file());

    let dir = tmp.path().join("hymnals");
    let hymnal = install(&catalog(), &info(), &dir).unwrap();
    let cache = tmp.path().join("index.bin");
    fs::write(&cache, b"cached").unwrap();
    let cfg = Config {
        libraries: vec![hymnal, user],
        ..Config::default()
    };
    force_clean_installed(&cfg, Some(&cache));
    assert!(!dir.join("ro_ic").exists());
    assert!(!dir.join("ro_ic.etag").exists());
    assert!(!cache.exists());
    assert!(folder.join("1.txt").is_file());
}

/// Guard: the fixes live beside the hymnals and no hymnal clean reaches them.
#[test]
fn remove_and_force_clean_never_touch_the_edits_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let fix = tmp.path().join("edits/ro_ic/001.txt");
    fs::create_dir_all(fix.parent().unwrap()).unwrap();
    fs::write(&fix, SONG).unwrap();
    let hymnal = install(&catalog(), &info(), &dir).unwrap();
    let cfg = Config {
        libraries: vec![hymnal.clone()],
        ..Config::default()
    };
    force_clean_installed(&cfg, Some(&tmp.path().join("index.bin")));
    assert!(!dir.join("ro_ic").exists());
    assert!(fix.is_file());
    let hymnal = install(&catalog(), &info(), &dir).unwrap();
    remove(&hymnal);
    assert!(!dir.join("ro_ic").exists());
    assert!(fix.is_file());
}

#[test]
fn sync_installed_downloads_what_is_missing_and_goes_on_after_a_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let base = catalog();
    let lib = install(&base, &info(), &dir).unwrap();
    let mut cfg = Config {
        hymnals_url: base,
        libraries: vec![lib],
        ..Config::default()
    };
    assert_eq!(sync_installed(&cfg), (SyncOutcome::Unchanged, None));

    fs::remove_dir_all(dir.join("ro_ic")).unwrap();
    assert_eq!(sync_installed(&cfg), (SyncOutcome::Downloaded, None));
    assert!(dir.join("ro_ic/001.txt").is_file());

    // A hymnal the server does not have fails. The other one still syncs.
    fs::remove_dir_all(dir.join("ro_ic")).unwrap();
    let missing = HymnalInfo {
        code: "xx_none".into(),
        ..info()
    };
    cfg.libraries
        .insert(0, sda_core::hymnal::library(&missing, &dir));
    let (outcome, err) = sync_installed(&cfg);
    assert_eq!(outcome, SyncOutcome::Downloaded);
    let err = err.unwrap();
    assert!(err.contains("404"), "got {err}");
    assert!(dir.join("ro_ic/001.txt").is_file());
}

#[test]
fn fetch_index_reads_the_catalog_and_keeps_a_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let base = catalog();
    assert_eq!(fetch_index(&base, &dir).unwrap(), vec![info()]);
    assert!(dir.join("index.json").is_file());
    assert_eq!(fetch_index(&base, &dir).unwrap().len(), 1);
}

#[test]
fn first_run_installs_the_default_for_the_language() {
    let tmp = tempfile::tempdir().unwrap();
    let base = catalog();

    let ro = tmp.path().join("ro");
    let lib = first_run(&base, "ro", &ro).unwrap().unwrap();
    assert_eq!(lib.code.as_deref(), Some("ro_ic"));
    assert!(ro.join("ro_ic/001.txt").is_file());

    let en = tmp.path().join("en");
    assert_eq!(first_run(&base, "en", &en).unwrap(), None);
    assert!(en.is_dir(), "the folder marks that the first run is over");
}

#[test]
fn first_run_leaves_no_folder_when_the_server_is_gone() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    assert!(first_run(&base, "ro", &dir).is_err());
    assert!(!dir.exists(), "the next boot must try again");
}

#[test]
fn no_enabled_library_gives_no_hymns_even_with_a_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("1.txt"), SONG).unwrap();
    let cache = tmp.path().join("index.bin");
    let mut cfg = Config::default();
    sda_core::library::add_user_library(&mut cfg, &folder).unwrap();
    assert_eq!(index_with_cache(&cfg, false, Some(&cache)).len(), 1);
    assert!(cache.is_file());

    cfg.libraries.clear();
    assert!(index_with_cache(&cfg, false, Some(&cache)).is_empty());
}

#[test]
fn a_hand_edited_hymnal_entry_is_never_deleted_or_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("1.txt"), b"mine").unwrap();
    let edited = Library {
        name: "edited".into(),
        path: folder.to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some("ro_ic".into()),
        ..Library::default()
    };
    let x = tmp.path().join("x");
    fs::create_dir_all(&x).unwrap();
    fs::write(x.join("1.txt"), b"x").unwrap();
    let unsafe_code = Library {
        name: "unsafe".into(),
        path: x.to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some("../x".into()),
        ..Library::default()
    };
    let cfg = Config {
        hymnals_url: catalog(),
        libraries: vec![edited.clone(), unsafe_code.clone()],
        ..Config::default()
    };

    remove(&edited);
    remove(&unsafe_code);
    force_clean_installed(&cfg, None);
    assert_eq!(sync_installed(&cfg), (SyncOutcome::Unchanged, None));
    assert_eq!(fs::read(folder.join("1.txt")).unwrap(), b"mine");
    assert_eq!(fs::read(x.join("1.txt")).unwrap(), b"x");
}

#[test]
fn first_run_cleans_up_when_the_default_cannot_be_installed() {
    let base = serve(vec![("/hymnals.json", INDEX.as_bytes().to_vec())]);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    assert!(first_run(&base, "ro", &dir).is_err());
    assert!(!dir.exists(), "the next boot must try again");
}

#[test]
fn first_run_cleans_up_when_the_index_is_not_json() {
    let base = serve(vec![("/hymnals.json", b"not json".to_vec())]);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    assert!(first_run(&base, "ro", &dir).is_err());
    assert!(!dir.exists(), "the next boot must try again");
}

#[test]
fn first_run_keeps_an_index_that_was_there_before() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.json"), INDEX).unwrap();
    assert!(first_run(&base, "ro", &dir).is_err());
    assert!(dir.join("index.json").is_file());
}

const INDEX_A: &str =
    r#"[{"code":"ro_a","name":"A","abbreviation":"A","language":"Rom","songs":1}]"#;
const INDEX_AB: &str = r#"[{"code":"ro_a","name":"A","abbreviation":"A","language":"Rom","songs":1},{"code":"ro_b","name":"B","abbreviation":"B","language":"Rom","songs":1}]"#;

fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn new_hymnals_lists_what_the_saved_copy_lacks_and_writes_nothing() {
    let base = serve(vec![("/hymnals.json", INDEX_AB.as_bytes().to_vec())]);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.json"), INDEX_A).unwrap();

    let news = new_hymnals(&base, &dir).unwrap();
    let codes: Vec<&str> = news.iter().map(|h| h.code.as_str()).collect();
    assert_eq!(codes, ["ro_b"]);
    assert_eq!(
        fs::read(dir.join("index.json")).unwrap(),
        INDEX_A.as_bytes()
    );
    assert_eq!(names_in(&dir), ["index.json"]);
}

#[test]
fn new_hymnals_is_empty_without_a_saved_copy() {
    let base = serve(vec![("/hymnals.json", INDEX_AB.as_bytes().to_vec())]);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    fs::create_dir_all(&dir).unwrap();
    assert!(new_hymnals(&base, &dir).unwrap().is_empty());
}

#[test]
fn new_hymnals_is_empty_when_the_saved_copy_is_current() {
    let base = serve(vec![("/hymnals.json", INDEX_AB.as_bytes().to_vec())]);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.json"), INDEX_AB).unwrap();
    assert!(new_hymnals(&base, &dir).unwrap().is_empty());
}

#[test]
fn new_hymnals_fails_when_the_server_is_gone() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("index.json"), INDEX_A).unwrap();
    assert!(new_hymnals(&base, &dir).is_err());
}
