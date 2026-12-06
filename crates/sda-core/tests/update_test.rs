use sda_core::update::{is_transient_failure, portable_asset, stage, Plan, UpdateOutcome};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use zipsign_api::SigningKey;

#[test]
fn rate_limit_403_is_transient() {
    // The exact shape self_update/ureq produces on GitHub's unauthenticated
    // rate limit, plus common phrasings.
    assert!(is_transient_failure("UreqError: http status: 403"));
    assert!(is_transient_failure("http status: 429"));
    assert!(is_transient_failure("API rate limit exceeded for 1.2.3.4"));
}

#[test]
fn network_errors_are_transient() {
    assert!(is_transient_failure("dns error: failed to lookup address"));
    assert!(is_transient_failure("Network is unreachable (os error 51)"));
    assert!(is_transient_failure("connection timed out"));
}

#[test]
fn real_failures_are_not_transient() {
    // A genuine problem we'd want surfaced, not silently softened.
    assert!(!is_transient_failure(
        "Could not find the required path in the archive: lumen"
    ));
    assert!(!is_transient_failure("http status: 404"));
    assert!(!is_transient_failure("permission denied (os error 13)"));
}

#[test]
fn portable_asset_picks_the_flat_archive_and_skips_installers() {
    // Must match the release asset names in .github/workflows/release.yml.
    let assets = [
        "lumen-2.0.1-linux-x86_64.AppImage",
        "lumen-2.0.1-linux-x86_64.deb",
        "lumen-2.0.1-linux-x86_64.rpm",
        "lumen-2.0.1-linux-x86_64.tar.gz",
        "lumen-2.0.1-linux-aarch64.tar.gz",
        "lumen-2.0.1-windows-x64.msi",
        "lumen-2.0.1-windows-x64-portable.zip",
        "lumen-2.0.1-windows-x64.tar.gz",
        "lumen-2.0.1-macos-universal.dmg",
        "lumen-2.0.1-macos-universal.tar.gz",
    ];
    let pick = |os, arch| {
        let (target, marker) = portable_asset(os, arch, false)?;
        assets
            .iter()
            .find(|a| a.contains(target) && a.contains(marker))
            .copied()
    };
    assert_eq!(
        pick("linux", "x86_64"),
        Some("lumen-2.0.1-linux-x86_64.tar.gz")
    );
    assert_eq!(
        pick("linux", "aarch64"),
        Some("lumen-2.0.1-linux-aarch64.tar.gz")
    );
    assert_eq!(
        pick("windows", "x86_64"),
        Some("lumen-2.0.1-windows-x64.tar.gz")
    );
    for arch in ["aarch64", "x86_64"] {
        assert_eq!(
            pick("macos", arch),
            Some("lumen-2.0.1-macos-universal.tar.gz")
        );
    }
    assert_eq!(portable_asset("linux", "x86_64", true), None);
}

const TARGET: &str = "test-x64";
const OLD: &[u8] = b"old lumen";
const NEW: &[u8] = b"new lumen";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn exe() -> String {
    format!("lumen{}", std::env::consts::EXE_SUFFIX)
}

fn asset_name(tag: &str) -> String {
    format!("lumen-{tag}-{TARGET}.tar.gz")
}

fn targz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, path, *data).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

/// Signs like `zipsign sign tar` does, with the file name as the context.
fn sign(archive: &[u8], key: &SigningKey, name: &str) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    zipsign_api::sign::copy_and_sign_tar(
        &mut std::io::Cursor::new(archive),
        &mut out,
        std::slice::from_ref(key),
        Some(name.as_bytes()),
    )
    .unwrap();
    out.into_inner()
}

/// Answers like the GitHub API with one release `tag` whose only asset is
/// `asset`. Returns the base URL.
fn serve(tag: &'static str, asset: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let release = format!(
        r#"{{"tag_name":"v{tag}","created_at":"2026-01-01T00:00:00Z","name":"v{tag}","assets":[{{"name":"{}","url":"{base}/asset"}}]}}"#,
        asset_name(tag)
    );
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
            }
            let body = if path == "/asset" {
                asset.clone()
            } else if path.ends_with("/releases/latest") {
                release.clone().into_bytes()
            } else if path.contains("/releases") {
                format!("[{release}]").into_bytes()
            } else {
                Vec::new()
            };
            let status = if body.is_empty() {
                "404 Not Found"
            } else {
                "200 OK"
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            let _ = stream.flush();
        }
    });
    base
}

fn plan<'a>(base: &'a str, install: &'a Path, bundle: bool) -> Plan<'a> {
    Plan {
        current: "1.0.0",
        asset: Some((TARGET, ".tar.gz")),
        bundle,
        keys: vec![key(1).verifying_key().to_bytes()],
        api_base: Some(base),
        install: Some(install),
    }
}

/// An install folder holding the old binary and a server offering `archive`
/// as release 1.0.1.
fn exe_case(archive: Vec<u8>) -> (tempfile::TempDir, std::path::PathBuf, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(exe());
    std::fs::write(&path, OLD).unwrap();
    (dir, path, serve("1.0.1", archive))
}

#[test]
fn a_signed_archive_is_installed() {
    let name = asset_name("1.0.1");
    let (_dir, path, base) = exe_case(sign(&targz(&[(&exe(), NEW)]), &key(1), &name));
    let outcome = stage(&plan(&base, &path, false)).unwrap();
    assert_eq!(
        outcome,
        UpdateOutcome::Updated {
            version: "1.0.1".into()
        }
    );
    assert_eq!(std::fs::read(&path).unwrap(), NEW);
}

#[test]
fn an_unsigned_archive_is_refused() {
    let (_dir, path, base) = exe_case(targz(&[(&exe(), NEW)]));
    assert!(stage(&plan(&base, &path, false)).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
}

#[test]
fn an_archive_signed_with_another_key_is_refused() {
    let name = asset_name("1.0.1");
    let (_dir, path, base) = exe_case(sign(&targz(&[(&exe(), NEW)]), &key(2), &name));
    assert!(stage(&plan(&base, &path, false)).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
}

#[test]
fn bundle_mode_swaps_the_whole_app() {
    let name = asset_name("1.0.1");
    let archive = targz(&[
        ("Lumen.app/Contents/MacOS/lumen", NEW),
        ("Lumen.app/Contents/Info.plist", b"new plist"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("Lumen.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(app.join("Contents/MacOS/lumen"), OLD).unwrap();
    std::fs::write(app.join("Contents/stale.txt"), b"stale").unwrap();
    let base = serve("1.0.1", sign(&archive, &key(1), &name));

    let outcome = stage(&plan(&base, &app, true)).unwrap();
    assert_eq!(
        outcome,
        UpdateOutcome::Updated {
            version: "1.0.1".into()
        }
    );
    assert_eq!(
        std::fs::read(app.join("Contents/MacOS/lumen")).unwrap(),
        NEW
    );
    assert_eq!(
        std::fs::read(app.join("Contents/Info.plist")).unwrap(),
        b"new plist"
    );
    assert!(!app.join("Contents/stale.txt").exists());
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_only_reports() {
    use std::os::unix::fs::PermissionsExt;
    let name = asset_name("1.0.1");
    let (dir, path, base) = exe_case(sign(&targz(&[(&exe(), NEW)]), &key(1), &name));
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(dir.path(), mode(0o555)).unwrap();
    let result = stage(&plan(&base, &path, false));
    let after = std::fs::read(&path).unwrap();
    std::fs::set_permissions(dir.path(), mode(0o755)).unwrap();
    assert_eq!(
        result.unwrap(),
        UpdateOutcome::Available {
            version: "1.0.1".into()
        }
    );
    assert_eq!(after, OLD);
}

#[test]
fn a_major_bump_only_reports() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(exe());
    std::fs::write(&path, OLD).unwrap();
    let name = asset_name("2.0.0");
    let base = serve("2.0.0", sign(&targz(&[(&exe(), NEW)]), &key(1), &name));
    let outcome = stage(&plan(&base, &path, false)).unwrap();
    assert_eq!(
        outcome,
        UpdateOutcome::Available {
            version: "2.0.0".into()
        }
    );
    assert_eq!(std::fs::read(&path).unwrap(), OLD);
}
