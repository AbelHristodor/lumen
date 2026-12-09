use sda_core::edits::{self, EditBox, SaveError};
use sda_core::library::Library;
use sda_core::model::Hymn;
use sda_core::songtxt;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn lib(dir: &Path, code: Option<&str>) -> Library {
    Library {
        name: "L".into(),
        path: dir.to_string_lossy().into_owned(),
        enabled: true,
        code: code.map(str::to_string),
        ..Library::default()
    }
}

/// A library folder with one text song.
fn text_lib(name: &str, text: &str) -> (tempfile::TempDir, Library, Hymn) {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("ro_x");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), text).unwrap();
    let l = lib(&dir, Some("ro_x"));
    let h = sda_core::index::refresh_index(&dir, "L", &[]).remove(0);
    (d, l, h)
}

/// A library folder with one text song of two verses and a refrain.
fn song_lib() -> (tempfile::TempDir, Library, Hymn) {
    text_lib(
        "150 Cerul.txt",
        "Title: Cerul\nNumber: 150\n\n[Strofa 1]\nCeurl spune\nSlava Ta\n\n[Refren]\nAleluia\n\n[Strofa 2]\nPamantul tot\n",
    )
}

#[test]
fn a_draft_has_one_box_per_lyric_slide_with_its_label() {
    let (d, l, h) = song_lib();
    let draft = edits::load(&d.path().join("edits"), &l, &h).unwrap();
    let b = edits::boxes(&draft);
    assert_eq!(b.len(), 3);
    assert_eq!(
        b[0],
        EditBox {
            label: Some("Strofa 1".into()),
            text: "Ceurl spune\nSlava Ta".into()
        }
    );
    assert_eq!(b[1].label.as_deref(), Some("Refren"));
    assert_eq!(
        draft.box_of,
        [None, Some(0), Some(1), Some(2)],
        "slide 0 is the title slide"
    );
}

#[test]
fn a_saved_fix_reads_back_with_the_same_slides_and_the_new_text() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h).unwrap();
    let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    texts[0] = "Cerul spune\n\nSlava Ta\n".into();
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    let fix = edits::fix_path(&edits, &l, &h.path).unwrap();
    assert_eq!(fix, edits.join("ro_x").join("150 Cerul.txt"));
    let back = songtxt::extract(&fix).unwrap();
    assert_eq!(back.slides.len(), h.slides.len());
    assert_eq!(
        back.slides[1].plain_text(),
        "Cerul spune\nSlava Ta",
        "the empty line is dropped"
    );
    assert_eq!(back.slides[1].label.as_deref(), Some("Strofa 1"));
    let again = edits::load(&edits, &l, &h).unwrap();
    assert_eq!(edits::boxes(&again)[0].text, "Cerul spune\nSlava Ta");
}

#[test]
fn a_save_never_touches_the_source_file() {
    let (d, l, h) = song_lib();
    let before = std::fs::read(&h.path).unwrap();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h).unwrap();
    edits::apply(&mut draft, &["a".into(), "b".into(), "c".into()]).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    assert_eq!(std::fs::read(&h.path).unwrap(), before);
}

#[test]
fn an_empty_box_is_refused() {
    let (d, l, h) = song_lib();
    let mut draft = edits::load(&d.path().join("edits"), &l, &h).unwrap();
    let err = edits::apply(&mut draft, &["a".into(), " \n ".into(), "c".into()]).unwrap_err();
    assert_eq!(err, SaveError::Empty(2));
}

#[test]
fn a_line_that_reads_as_structure_is_refused_and_nothing_is_written() {
    for bad in ["[Refren]", "Refren:", "x2", "Title: x", "Number: 3"] {
        let (d, l, h) = song_lib();
        let edits = d.path().join("edits");
        let mut draft = edits::load(&edits, &l, &h).unwrap();
        edits::apply(
            &mut draft,
            &[format!("Cerul\n{bad}"), "b".into(), "c".into()],
        )
        .unwrap();
        let err = edits::save(&edits, &l, &h, &draft).unwrap_err();
        assert_eq!(err, SaveError::Structure(1), "{bad}");
        assert!(
            !edits.exists() || edits::fix_path(&edits, &l, &h.path).is_none_or(|p| !p.exists()),
            "{bad}"
        );
    }
}

#[test]
fn a_pptx_hymn_saves_as_a_text_song_with_the_same_slide_count() {
    for name in ["001.pptx", "150.pptx", "356.pptx", "664b.pptx"] {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("lib");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(fixture(name), dir.join(name)).unwrap();
        let l = lib(&dir, None);
        let h = sda_core::index::refresh_index(&dir, "L", &[]).remove(0);
        let edits = d.path().join("edits");
        let draft = edits::load(&edits, &l, &h).unwrap();
        let fix = edits::fix_path(&edits, &l, &h.path).unwrap();
        assert!(fix.starts_with(edits.join(edits::key(&l))), "{name}");
        assert_eq!(fix.extension().unwrap(), "txt", "{name}");
        if name == "664b.pptx" {
            // Its first slide splits the title over two lines. A text song
            // only makes a one line title slide, so it cannot round trip.
            let err = edits::save(&edits, &l, &h, &draft).unwrap_err();
            assert_eq!(err, SaveError::Structure(0), "{name}");
            assert!(!fix.exists(), "{name}");
            continue;
        }
        edits::save(&edits, &l, &h, &draft).unwrap();
        let back = songtxt::extract(&fix).unwrap();
        assert_eq!(back.slides.len(), h.slides.len(), "{name}");
        for (a, b) in back.slides.iter().zip(&h.slides) {
            assert_eq!(a.plain_text(), b.plain_text(), "{name}");
        }
    }
}

#[test]
fn the_key_of_a_user_folder_is_stable_and_differs_per_folder() {
    let a = lib(Path::new("/x/a"), None);
    let b = lib(Path::new("/x/b"), None);
    assert_eq!(edits::key(&a), edits::key(&a));
    assert_ne!(edits::key(&a), edits::key(&b));
    assert!(edits::key(&a).starts_with("folder-"));
    assert_eq!(edits::key(&lib(Path::new("/h/ro_x"), Some("ro_x"))), "ro_x");
}

#[test]
fn reset_deletes_the_fix_and_says_if_there_was_one() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    assert!(!edits::reset(&edits, &l, &h.path).unwrap());
    let draft = edits::load(&edits, &l, &h).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    assert!(edits::reset(&edits, &l, &h.path).unwrap());
    assert!(!edits::fix_path(&edits, &l, &h.path).unwrap().exists());
}

#[test]
fn romanian_letters_and_the_apostrophe_survive_a_save_and_a_load() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h).unwrap();
    let texts = [
        "Văd cerul, şi ţara, și țara\nÎnălţăm ’nainte-I".to_string(),
        "ÂÎȘȚĂ âîșță".into(),
        "Veniţi ’nainte".into(),
    ];
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    let again = edits::load(&edits, &l, &h).unwrap();
    let back: Vec<String> = edits::boxes(&again).into_iter().map(|b| b.text).collect();
    assert_eq!(back, texts);
}

#[test]
fn a_fix_path_never_leaves_the_edits_folder() {
    let d = tempfile::tempdir().unwrap();
    let edits = d.path().join("edits");
    let dir = d.path().join("lib");
    let l = lib(&dir, Some("ro_x"));
    assert_eq!(
        edits::fix_path(&edits, &l, &dir.join("a.txt")),
        Some(edits.join("ro_x").join("a.txt"))
    );
    assert_eq!(
        edits::fix_path(&edits, &l, &dir.join("../../x/a.txt")),
        None
    );
    assert_eq!(
        edits::fix_path(&edits, &l, &dir.join("sub/../../a.txt")),
        None
    );
    assert_eq!(
        edits::fix_path(&edits, &l, &d.path().join("other/a.txt")),
        None
    );
    let unsafe_code = lib(&dir, Some("../up"));
    let key = edits::key(&unsafe_code);
    assert!(key.starts_with("folder-"), "{key}");
}

#[test]
fn chords_do_not_survive_a_save_so_the_hymn_is_lossy() {
    let (d, l, h) = text_lib(
        "7 Slava.txt",
        "Title: Slava\n\n[Verse]\n[G]Slavă [D/F#]Ție\n[Em]Doam[C]ne\n",
    );
    let edits = d.path().join("edits");
    let draft = edits::load(&edits, &l, &h).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    let fix = std::fs::read_to_string(edits::fix_path(&edits, &l, &h.path).unwrap()).unwrap();
    assert!(fix.contains("Slavă Ție"), "{fix}");
    assert!(!fix.contains("[G]"), "the writer drops chords: {fix}");
    assert!(edits::lossy(&h));
    let (_d, _l, plain) = song_lib();
    assert!(!edits::lossy(&plain));
}

/// Saves every hymn of the real hymnals with no change into a temp folder.
/// Run with `LUMEN_REAL_HYMNALS=<hymnals dir> cargo test -p sda-core --test
/// edits_test -- --ignored --nocapture`. It never writes into that folder.
#[test]
#[ignore]
fn every_real_hymn_saves_unchanged() {
    let root = PathBuf::from(std::env::var_os("LUMEN_REAL_HYMNALS").expect("LUMEN_REAL_HYMNALS"));
    let tmp = tempfile::tempdir().unwrap();
    let edits = tmp.path().join("edits");
    let mut buckets: [(&str, usize, Vec<String>); 4] = [
        ("saved", 0, Vec::new()),
        ("structure", 0, Vec::new()),
        ("other error", 0, Vec::new()),
        ("lossy", 0, Vec::new()),
    ];
    let mut note = |b: usize, h: &Hymn, why: String| {
        buckets[b].1 += 1;
        if buckets[b].2.len() < 5 {
            let name = h.path.file_name().unwrap().to_string_lossy();
            buckets[b].2.push(format!("{name} {why}"));
        }
    };
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let code = dir.file_name().unwrap().to_string_lossy().into_owned();
        let l = lib(&dir, Some(&code));
        for h in sda_core::index::refresh_index(&dir, &code, &[]) {
            if edits::lossy(&h) {
                note(3, &h, String::new());
            }
            let draft = match edits::load(&edits, &l, &h) {
                Ok(d) => d,
                Err(e) => {
                    note(2, &h, format!("load: {e:#}"));
                    continue;
                }
            };
            match edits::save(&edits, &l, &h, &draft) {
                Ok(()) => {
                    let back =
                        songtxt::extract(&edits::fix_path(&edits, &l, &h.path).unwrap()).unwrap();
                    assert_eq!(back.slides.len(), h.slides.len(), "{:?}", h.path);
                    for (a, b) in back.slides.iter().zip(&h.slides) {
                        assert_eq!(a.plain_text(), b.plain_text(), "{:?}", h.path);
                    }
                    note(0, &h, String::new());
                }
                Err(SaveError::Structure(i)) => {
                    let lines = h.slides.get(i).map(|s| s.plain_text()).unwrap_or_default();
                    note(1, &h, format!("slide {i}: {lines:?}"));
                }
                Err(e) => note(2, &h, e.to_string()),
            }
        }
    }
    for (name, count, examples) in &buckets {
        println!("{name}: {count}");
        for e in examples {
            println!("  {e}");
        }
    }
}
