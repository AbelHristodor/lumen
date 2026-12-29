use sda_core::media::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[test]
fn kind_of_reads_the_extension_in_any_case() {
    let cases = [
        ("a.JPG", Kind::Image),
        ("b.jpeg", Kind::Image),
        ("c.png", Kind::Image),
        ("d.gif", Kind::Image),
        ("e.webp", Kind::Image),
        ("f.bmp", Kind::Image),
        ("g.tif", Kind::Image),
        ("h.TIFF", Kind::Image),
        ("i.mp4", Kind::Video),
        ("j.MKV", Kind::Video),
        ("k.mov", Kind::Video),
        ("l.webm", Kind::Video),
        ("m.avi", Kind::Video),
        ("n.m4v", Kind::Video),
        ("o.mpg", Kind::Video),
        ("p.mpeg", Kind::Video),
        ("q.wmv", Kind::Video),
        ("r.flv", Kind::Video),
        ("s.ts", Kind::Video),
        ("t.3gp", Kind::Video),
        ("u.ogv", Kind::Video),
        ("v.pptx", Kind::Pptx),
        ("x.MP3", Kind::Audio),
        ("y.wav", Kind::Audio),
        ("z.m4a", Kind::Audio),
        ("za.flac", Kind::Audio),
        ("zb.ogg", Kind::Audio),
        ("zc.aac", Kind::Audio),
        ("zd.Opus", Kind::Audio),
        ("w.PPTX", Kind::Pptx),
    ];
    for (name, kind) in cases {
        assert_eq!(kind_of(Path::new(name)), Some(kind), "{name}");
    }
    for no in ["b.txt", "noext", "d.heic", ".mp4.part"] {
        assert_eq!(kind_of(Path::new(no)), None, "{no}");
    }
    assert!(is_video_file(Path::new("x.MP4")));
    assert!(!is_video_file(Path::new("x.png")));
    assert!(!is_video_file(Path::new("x.mp3")));
}

#[test]
fn list_media_sorts_by_name_and_skips_others() {
    let dir = tempfile::tempdir().unwrap();
    for f in [
        "zeta.mp4",
        "Alpha.jpg",
        "notes.txt",
        "beta.PPTX",
        "song.mp3",
    ] {
        std::fs::write(dir.path().join(f), b"").unwrap();
    }
    std::fs::create_dir(dir.path().join("sub.mp4")).unwrap();
    let names: Vec<String> = list_media(dir.path())
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Alpha.jpg", "beta.PPTX", "song.mp3", "zeta.mp4"]);
    assert!(list_media(Path::new("/definitely/missing")).is_empty());
}

#[test]
fn format_time_reads_like_a_player() {
    assert_eq!(format_time(Duration::ZERO), "0:00");
    assert_eq!(format_time(Duration::from_secs(42)), "0:42");
    assert_eq!(format_time(Duration::from_secs(190)), "3:10");
    assert_eq!(format_time(Duration::from_secs(3600 + 65)), "1:01:05");
    assert_eq!(format_time(Duration::from_millis(59_999)), "0:59");
}

#[test]
fn parse_duration_and_size_from_ffmpeg_stderr() {
    let info = include_str!("fixtures/ffmpeg_info.log");
    let d = parse_duration(info).expect("duration line");
    assert!((d.as_secs_f64() - 190.52).abs() < 1e-3, "{d:?}");
    assert_eq!(parse_size(info), Some((1920, 1080)));
    assert_eq!(parse_duration("no duration here"), None);
    assert_eq!(parse_size("Video: h264, yuv420p, 2380 kb/s"), None);
    assert_eq!(parse_duration("  Duration: N/A, start: 0"), None);
}

#[test]
fn step_is_ten_seconds() {
    assert_eq!(STEP, Duration::from_secs(10));
}

#[test]
fn every_presentation_type_is_a_pptx_point() {
    for name in [
        "a.pptx",
        "a.ppsx",
        "a.ppt",
        "a.pps",
        "a.odp",
        "a.deckcraft",
        "SERMON.PPT",
        "Show.PpSx",
    ] {
        assert_eq!(kind_of(Path::new(name)), Some(Kind::Pptx), "{name}");
    }
    for name in ["a.key", "a.pdf", "a.docx", "a.potx", "ppt"] {
        assert_eq!(kind_of(Path::new(name)), None, "{name}");
    }
}

#[test]
fn only_the_types_the_reader_cannot_open_need_a_converter() {
    for name in ["a.ppt", "a.pps", "a.odp", "a.deckcraft", "A.PPT"] {
        assert!(needs_converter(Path::new(name)), "{name}");
    }
    for name in ["a.pptx", "a.ppsx", "a.mp4", "a.jpg", "a"] {
        assert!(!needs_converter(Path::new(name)), "{name}");
    }
}

fn touch(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), b"x").unwrap();
}

#[test]
fn list_dir_gives_folders_first_then_media_and_counts_the_rest() {
    let d = tempfile::tempdir().unwrap();
    for n in [
        "b.MP4",
        "a.jpg",
        "notes.docx",
        "c.pptx",
        ".hidden.jpg",
        "._a.jpg",
        "~$c.pptx",
    ] {
        touch(d.path(), n);
    }
    for n in ["Videos", "audio", ".git"] {
        std::fs::create_dir(d.path().join(n)).unwrap();
    }
    let l = list_dir(d.path()).unwrap();
    let names = |v: &[PathBuf]| -> Vec<String> {
        v.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names(&l.folders), ["audio", "Videos"]);
    assert_eq!(names(&l.files), ["a.jpg", "b.MP4", "c.pptx"]);
    assert_eq!(l.other, 1);
    assert_eq!(l.modified.len(), l.files.len());
}

#[test]
fn list_dir_tells_an_unreadable_folder_from_an_empty_one() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(list_dir(d.path()).unwrap(), Listing::default());
    assert!(list_dir(&d.path().join("gone")).is_err());
}

#[test]
fn start_dir_falls_back_to_the_nearest_parent_and_then_home() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let church = d.path().join("church");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&church).unwrap();
    assert_eq!(start_dir(None, &home), (home.clone(), false));
    assert_eq!(start_dir(Some(&church), &home), (church.clone(), false));
    assert_eq!(
        start_dir(Some(&church.join("sabbath/am")), &home),
        (church.clone(), true)
    );
    assert!(start_dir(Some(Path::new("/no/such/disk/x")), &home).1);
    let file = church.join("hymn.jpg");
    touch(&church, "hymn.jpg");
    assert_eq!(start_dir(Some(&file), &home), (church.clone(), true));
    for rel in ["no_such_lumen_dir/child", "no_such_lumen_dir", ""] {
        assert_eq!(
            start_dir(Some(Path::new(rel)), &home),
            (home.clone(), true),
            "{rel:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn list_dir_follows_good_links_and_skips_broken_ones() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    touch(p, "a.jpg");
    std::fs::create_dir(p.join("sub")).unwrap();
    symlink(p.join("a.jpg"), p.join("good.jpg")).unwrap();
    symlink(p.join("nothing.jpg"), p.join("broken.jpg")).unwrap();
    symlink(p.join("sub"), p.join("link_dir")).unwrap();
    symlink(p.join("nowhere"), p.join("gone_dir")).unwrap();
    let l = list_dir(p).unwrap();
    let names = |v: &[PathBuf]| -> Vec<String> {
        v.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names(&l.files), ["a.jpg", "good.jpg"]);
    assert_eq!(names(&l.folders), ["link_dir", "sub"]);
    assert_eq!(l.other, 0);
}
