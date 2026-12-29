use sda_core::share::{claim, clean_name, free_path, is_lan};

#[test]
fn clean_name_keeps_a_plain_media_name() {
    assert_eq!(clean_name("song.mp3").as_deref(), Some("song.mp3"));
}

#[test]
fn clean_name_drops_every_path_part() {
    assert_eq!(
        clean_name("../../etc/passwd.mp4").as_deref(),
        Some("passwd.mp4")
    );
    assert_eq!(
        clean_name("C:\\Users\\x\\clip.MOV").as_deref(),
        Some("clip.MOV")
    );
}

#[test]
fn clean_name_never_gives_a_hidden_name() {
    assert_eq!(clean_name("..hidden.mp4").as_deref(), Some("hidden.mp4"));
    assert_eq!(clean_name(".mp4"), None);
}

#[test]
fn clean_name_replaces_characters_windows_refuses() {
    assert_eq!(clean_name("a\u{0}b:c*.png").as_deref(), Some("ab_c_.png"));
}

#[test]
fn clean_name_refuses_what_lumen_cannot_show() {
    for n in ["notes.txt", "run.exe", "", "mp4", "   "] {
        assert_eq!(clean_name(n), None, "{n}");
    }
}

#[test]
fn clean_name_cuts_a_long_stem_and_keeps_the_extension() {
    let n = clean_name(&format!("{}.mp4", "a".repeat(300))).unwrap();
    assert_eq!(n.chars().count(), 104);
    assert!(n.ends_with(".mp4"));
}

#[test]
fn clean_name_keeps_a_long_name_of_wide_letters_under_the_name_limit() {
    // Three bytes each. 100 of them would pass the 255 byte limit of most file systems.
    let n = clean_name(&format!("{}.mp4", "\u{4e2d}".repeat(150))).unwrap();
    assert!(n.len() <= 204, "{} bytes", n.len());
    assert!(n.ends_with(".mp4"));
    assert!(n.trim_end_matches(".mp4").chars().all(|c| c == '\u{4e2d}'));
}

#[test]
fn clean_name_defuses_windows_device_names() {
    assert_eq!(clean_name("CON.mp4").as_deref(), Some("_CON.mp4"));
    assert_eq!(clean_name("lpt1.png").as_deref(), Some("_lpt1.png"));
    assert_eq!(clean_name("CONCERT.mp4").as_deref(), Some("CONCERT.mp4"));
    assert_eq!(clean_name("con.x.mp4").as_deref(), Some("_con.x.mp4"));
    assert_eq!(clean_name("NUL.tar.png").as_deref(), Some("_NUL.tar.png"));
    assert_eq!(
        clean_name("concert.x.mp4").as_deref(),
        Some("concert.x.mp4")
    );
    assert_eq!(clean_name("CON .mp4").as_deref(), Some("_CON .mp4"));
}

#[cfg(unix)]
#[test]
fn free_path_skips_a_dangling_link() {
    let d = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(d.path().join("gone"), d.path().join("a.mp4")).unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a 2.mp4"));
}

#[test]
fn is_lan_takes_private_addresses_only() {
    for a in ["192.168.1.5", "10.0.0.7", "172.20.10.2", "169.254.3.4"] {
        assert!(is_lan(a.parse().unwrap()), "{a}");
    }
    for a in [
        "8.8.8.8",
        "172.32.0.1",
        "127.0.0.1",
        "0.0.0.0",
        "2001:db8::1",
    ] {
        assert!(!is_lan(a.parse().unwrap()), "{a}");
    }
}

#[test]
fn free_path_counts_up_past_taken_names() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a.mp4"));
    std::fs::write(d.path().join("a.mp4"), b"x").unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a 2.mp4"));
    std::fs::write(d.path().join("a 2.mp4"), b"x").unwrap();
    assert_eq!(free_path(d.path(), "a.mp4"), d.path().join("a 3.mp4"));
}

#[test]
fn claim_makes_the_file_so_the_next_claim_counts_up() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(claim(d.path(), "a.mp4").unwrap(), d.path().join("a.mp4"));
    assert_eq!(claim(d.path(), "a.mp4").unwrap(), d.path().join("a 2.mp4"));
    assert!(d.path().join("a.mp4").exists());
    assert!(d.path().join("a 2.mp4").exists());
}

#[cfg(unix)]
#[test]
fn claim_never_follows_a_dangling_link() {
    let d = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(d.path().join("gone"), d.path().join("a.mp4")).unwrap();
    assert_eq!(claim(d.path(), "a.mp4").unwrap(), d.path().join("a 2.mp4"));
    assert!(!d.path().join("gone").exists());
}
