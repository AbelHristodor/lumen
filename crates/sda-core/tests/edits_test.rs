use sda_core::edits::{self, EditBox, SaveError};
use sda_core::library::{Config, Library};
use sda_core::model::Hymn;
use sda_core::refresh;
use sda_core::search::Searcher;
use sda_core::songtxt;
use std::collections::{HashMap, HashSet};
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
    let draft = edits::load(&d.path().join("edits"), &l, &h, None).unwrap();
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
    let mut draft = edits::load(&edits, &l, &h, None).unwrap();
    let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    texts[0] = "Cerul spune\n\nSlava Ta\n".into();
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(&edits, &l, &h, &draft, None).unwrap();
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
    let again = edits::load(&edits, &l, &h, None).unwrap();
    assert_eq!(edits::boxes(&again)[0].text, "Cerul spune\nSlava Ta");
}

#[test]
fn a_save_never_touches_the_source_file() {
    let (d, l, h) = song_lib();
    let before = std::fs::read(&h.path).unwrap();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h, None).unwrap();
    edits::apply(&mut draft, &["a".into(), "b".into(), "c".into()]).unwrap();
    edits::save(&edits, &l, &h, &draft, None).unwrap();
    assert_eq!(std::fs::read(&h.path).unwrap(), before);
}

#[test]
fn an_empty_box_is_refused() {
    let (d, l, h) = song_lib();
    let mut draft = edits::load(&d.path().join("edits"), &l, &h, None).unwrap();
    let err = edits::apply(&mut draft, &["a".into(), " \n ".into(), "c".into()]).unwrap_err();
    assert_eq!(err, SaveError::Empty(2));
}

#[test]
fn a_line_that_reads_as_structure_is_refused_and_nothing_is_written() {
    for bad in ["[Refren]", "Refren:", "x2", "Title: x", "Number: 3"] {
        let (d, l, h) = song_lib();
        let edits = d.path().join("edits");
        let mut draft = edits::load(&edits, &l, &h, None).unwrap();
        edits::apply(
            &mut draft,
            &[format!("Cerul\n{bad}"), "b".into(), "c".into()],
        )
        .unwrap();
        let err = edits::save(&edits, &l, &h, &draft, None).unwrap_err();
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
        let draft = edits::load(&edits, &l, &h, None).unwrap();
        let fix = edits::fix_path(&edits, &l, &h.path).unwrap();
        assert!(fix.starts_with(edits.join(edits::key(&l))), "{name}");
        assert_eq!(fix.extension().unwrap(), "txt", "{name}");
        if name == "664b.pptx" {
            // Its first slide splits the title over two lines. A text song
            // only makes a one line title slide, so it cannot round trip.
            let err = edits::save(&edits, &l, &h, &draft, None).unwrap_err();
            assert_eq!(err, SaveError::Structure(0), "{name}");
            assert!(!fix.exists(), "{name}");
            continue;
        }
        edits::save(&edits, &l, &h, &draft, None).unwrap();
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
fn a_windows_folder_gives_one_id_in_every_path_form() {
    let forms = [
        r"C:\Users\Ana\Imnuri",
        r"c:\users\ana\imnuri\",
        "C:/Users/Ana/Imnuri/",
        r"C:\Users/ANA\Imnuri",
    ];
    for f in forms {
        assert_eq!(
            edits::folder_id(f, true),
            edits::folder_id(forms[0], true),
            "{f}"
        );
    }
    assert_ne!(
        edits::folder_id(r"C:\Users\Ana\Imnuri", true),
        edits::folder_id(r"C:\Users\Ana\Alte", true)
    );
}

#[test]
fn a_unix_folder_keeps_its_case_and_drops_a_trailing_slash() {
    assert_eq!(
        edits::folder_id("/x/Imnuri/", false),
        edits::folder_id("/x/Imnuri", false)
    );
    assert_ne!(
        edits::folder_id("/x/Imnuri", false),
        edits::folder_id("/x/imnuri", false)
    );
    assert_ne!(
        edits::folder_id(r"/x/a\b", false),
        edits::folder_id("/x/a/b", false)
    );
    if !cfg!(windows) {
        // The key made before the id rules existed must not move.
        assert_eq!(
            edits::key(&lib(Path::new("/x/a"), None)),
            "folder-2437957ed49af25d"
        );
        assert_eq!(
            edits::key(&lib(Path::new("/x/a/"), None)),
            "folder-2437957ed49af25d"
        );
    }
}

#[test]
fn reset_deletes_the_fix_and_says_if_there_was_one() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    assert!(!edits::reset(&edits, &l, &h.path, None).unwrap());
    let draft = edits::load(&edits, &l, &h, None).unwrap();
    edits::save(&edits, &l, &h, &draft, None).unwrap();
    assert!(edits::reset(&edits, &l, &h.path, None).unwrap());
    assert!(!edits::fix_path(&edits, &l, &h.path).unwrap().exists());
}

#[test]
fn romanian_letters_and_the_apostrophe_survive_a_save_and_a_load() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h, None).unwrap();
    let texts = [
        "Văd cerul, şi ţara, și țara\nÎnălţăm ’nainte-I".to_string(),
        "ÂÎȘȚĂ âîșță".into(),
        "Veniţi ’nainte".into(),
    ];
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(&edits, &l, &h, &draft, None).unwrap();
    let again = edits::load(&edits, &l, &h, None).unwrap();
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
    let draft = edits::load(&edits, &l, &h, None).unwrap();
    edits::save(&edits, &l, &h, &draft, None).unwrap();
    let fix = std::fs::read_to_string(edits::fix_path(&edits, &l, &h.path).unwrap()).unwrap();
    assert!(fix.contains("Slavă Ție"), "{fix}");
    assert!(!fix.contains("[G]"), "the writer drops chords: {fix}");
    assert!(edits::lossy(&h));
    let (_d, _l, plain) = song_lib();
    assert!(!edits::lossy(&plain));
}

/// Index `l` the way the app does and overlay the fixes.
fn indexed(l: &Library, edits: &Path, cache: &Path) -> (Vec<Hymn>, HashMap<PathBuf, PathBuf>) {
    let cfg = Config {
        libraries: vec![l.clone()],
        ..Config::default()
    };
    let mut hymns = refresh::index_with_cache(&cfg, false, Some(cache));
    let edited = edits::overlay(&mut hymns, &cfg.libraries, edits);
    (hymns, edited)
}

fn fix_first_box(edits_dir: &Path, l: &Library, h: &Hymn, text: &str) {
    let mut draft = edits::load(edits_dir, l, h, None).unwrap();
    let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    texts[0] = text.into();
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(edits_dir, l, h, &draft, None).unwrap();
}

#[test]
fn a_fix_with_another_slide_count_is_not_loaded() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let mut src = std::fs::read_to_string(&h.path).unwrap();
    src += "\n[Strofa 3]\nCerul nou\n";
    std::fs::write(&h.path, src).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &d.path().join("fresh.bin"));
    assert!(edited.is_empty(), "the overlay skips the stale fix");
    let draft = edits::load(&edits_dir, &l, &hymns[0], None).unwrap();
    let texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    assert_eq!(
        texts,
        [
            "Ceurl spune\nSlava Ta",
            "Aleluia",
            "Pamantul tot",
            "Cerul nou"
        ]
    );
    assert_eq!(draft.box_of.len(), hymns[0].slides.len());
}

#[test]
fn a_changed_title_or_number_in_the_draft_never_reaches_the_fix() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    let mut draft = edits::load(&edits_dir, &l, &h, None).unwrap();
    draft.song.number = Some("999".into());
    draft.song.title = "Altul".into();
    edits::save(&edits_dir, &l, &h, &draft, None).unwrap();
    let back = songtxt::extract(&edits::fix_path(&edits_dir, &l, &h.path).unwrap()).unwrap();
    assert_eq!(back.number, h.number);
    assert_eq!(back.title, h.title);
}

/// Save `h` with its first box changed, then load it again.
fn save_and_load(d: &tempfile::TempDir, l: &Library, h: &Hymn) -> Vec<String> {
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, l, h, "Cerul spune");
    let draft = edits::load(&edits_dir, l, h, None).unwrap();
    edits::boxes(&draft).into_iter().map(|b| b.text).collect()
}

#[test]
fn a_title_with_spaces_the_reader_collapses_saves_and_loads() {
    // A file name with no number becomes the title as it is. A tab is not
    // allowed in a Windows file name.
    let mut names = vec!["  Har  mare.txt", "Har\u{a0}mare.txt"];
    if !cfg!(windows) {
        names.push("Har\tmare.txt");
    }
    for name in names {
        let (d, l, h) = text_lib(name, "a\nb\n\nc\n");
        assert_eq!(h.number, None, "{name:?}");
        assert_eq!(save_and_load(&d, &l, &h), ["Cerul spune", "c"], "{name:?}");
    }
}

#[test]
fn a_hymn_with_no_number_and_a_number_as_its_file_name_saves_and_loads() {
    let (d, l, mut h) = text_lib("150.txt", "Title: Cerul\n\na\n\nb\n");
    h.number = None;
    assert_eq!(save_and_load(&d, &l, &h), ["Cerul spune", "b"]);
    let fix = edits::fix_path(&d.path().join("edits"), &l, &h.path).unwrap();
    let text = std::fs::read_to_string(fix).unwrap();
    assert!(!text.contains("Number:"), "{text}");
}

#[test]
fn a_fix_replaces_the_slides_and_keeps_the_source_path() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert_eq!(hymns[0].path, h.path);
    assert_eq!(hymns[0].slides.len(), h.slides.len());
    assert!(edited.contains_key(&h.path));
}

#[test]
fn reset_after_a_reindex_brings_the_hymnal_text_back() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let _ = indexed(&l, &edits_dir, &cache);
    edits::reset(&edits_dir, &l, &h.path, None).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Ceurl spune\nSlava Ta");
    assert!(edited.is_empty());
}

#[test]
fn a_fix_still_wins_after_the_hymnal_file_changes() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let src = std::fs::read_to_string(&h.path)
        .unwrap()
        .replace("Aleluia", "Aleluia, amin");
    std::fs::write(&h.path, src).unwrap();
    let (hymns, _) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert_eq!(
        hymns[0].slides[2].plain_text(),
        "Aleluia",
        "the fix holds the whole song"
    );
}

#[test]
fn a_fix_follows_a_renamed_file_by_number_and_title() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let moved = h.path.with_file_name("150 Cerul, pamantul.txt");
    std::fs::rename(&h.path, &moved).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].path, moved);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert!(edited.contains_key(&moved));
}

/// `extract` takes a missing title from the file name or the first line.
/// A relink must trust only what the fix itself says.
#[test]
fn a_fix_with_no_title_header_never_follows_a_moved_hymn() {
    let lyrics =
        "[Strofa 1]\nCerul spune\nSlava Ta\n\n[Refren]\nAleluia\n\n[Strofa 2]\nPamantul tot\n";
    let cases = [
        ("150 Cerul.txt", format!("Number: 150\n\n{lyrics}")),
        ("150.txt", format!("Number: 150\n\nCerul\n\n{lyrics}")),
    ];
    for (name, text) in cases {
        let (d, l, h) = song_lib();
        let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
        let fix = edits_dir.join(edits::key(&l)).join(name);
        std::fs::create_dir_all(fix.parent().unwrap()).unwrap();
        std::fs::write(&fix, &text).unwrap();
        let guessed = songtxt::extract(&fix).unwrap();
        assert_eq!(
            (guessed.title.as_str(), guessed.slides.len()),
            ("Cerul", h.slides.len()),
            "{name}"
        );
        let moved = h.path.with_file_name("150 Cerul, pamantul.txt");
        std::fs::rename(&h.path, &moved).unwrap();
        let (hymns, edited) = indexed(&l, &edits_dir, &cache);
        assert_eq!(
            hymns[0].slides[1].plain_text(),
            "Ceurl spune\nSlava Ta",
            "{name}"
        );
        assert!(edited.is_empty(), "{name}");
        assert_eq!(std::fs::read_to_string(&fix).unwrap(), text, "{name}");
    }
}

#[test]
fn two_fixes_of_one_moved_hymn_leave_it_alone() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let fix = edits::fix_path(&edits_dir, &l, &h.path).unwrap();
    let other = std::fs::read_to_string(&fix)
        .unwrap()
        .replace("Cerul spune", "Cerul canta");
    let second = fix.with_file_name("150 Cerul vechi.txt");
    std::fs::write(&second, other).unwrap();
    let moved = h.path.with_file_name("150 Cerul, pamantul.txt");
    std::fs::rename(&h.path, &moved).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns.len(), 1);
    assert_eq!(
        hymns[0].slides.len(),
        h.slides.len(),
        "no fix applied twice"
    );
    assert_eq!(hymns[0].slides[1].plain_text(), "Ceurl spune\nSlava Ta");
    assert!(edited.is_empty());
    assert!(fix.is_file() && second.is_file(), "both stay on disk");
}

#[test]
fn a_fix_of_one_library_never_shows_in_another() {
    let (d, l, h) = song_lib();
    let other = d.path().join("ro_y");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(&h.path, other.join("150 Cerul.txt")).unwrap();
    let l2 = Library {
        name: "M".into(),
        ..lib(&other, Some("ro_y"))
    };
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let cfg = Config {
        libraries: vec![l.clone(), l2],
        ..Config::default()
    };
    let mut hymns = refresh::index_with_cache(&cfg, false, None);
    let edited = edits::overlay(&mut hymns, &cfg.libraries, &edits_dir);
    let m = hymns.iter().find(|x| x.library == "M").unwrap();
    assert_eq!(m.slides[1].plain_text(), "Ceurl spune\nSlava Ta");
    assert_eq!(edited.len(), 1);
}

/// Guard: the overlay only reads. A fix of a library that is off or gone
/// waits on disk for it to come back.
#[test]
fn a_fix_of_a_disabled_or_removed_library_stays_on_disk() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let fix = edits::fix_path(&edits_dir, &l, &h.path).unwrap();
    let before = std::fs::read(&fix).unwrap();
    let off = Library {
        enabled: false,
        ..l.clone()
    };
    for libraries in [vec![off], vec![]] {
        let cfg = Config {
            libraries,
            ..Config::default()
        };
        let mut hymns = refresh::index_with_cache(&cfg, false, None);
        let edited = edits::overlay(&mut hymns, &cfg.libraries, &edits_dir);
        assert!(edited.is_empty());
        assert_eq!(std::fs::read(&fix).unwrap(), before);
    }
    let (hymns, _) = indexed(&l, &edits_dir, &d.path().join("index.bin"));
    assert_eq!(
        hymns[0].slides[1].plain_text(),
        "Cerul spune",
        "it applies again"
    );
}

/// Guard: an app with no fixes gets the hymns it got before.
#[test]
fn no_edits_folder_leaves_the_hymns_as_they_were() {
    let (d, l, _h) = song_lib();
    let cfg = Config {
        libraries: vec![l],
        ..Config::default()
    };
    let before = refresh::index_with_cache(&cfg, false, None);
    let mut hymns = before.clone();
    let edits_dir = d.path().join("edits");
    assert!(edits::overlay(&mut hymns, &cfg.libraries, &edits_dir).is_empty());
    assert_eq!(hymns, before);
    assert!(!edits_dir.exists());
}

#[test]
fn a_broken_fix_is_skipped_and_the_hymn_keeps_its_text() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    let fix = edits::fix_path(&edits_dir, &l, &h.path).unwrap();
    std::fs::create_dir_all(fix.parent().unwrap()).unwrap();
    std::fs::write(&fix, "Title: Cerul\n\nonly one slide\n").unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &d.path().join("index.bin"));
    assert_eq!(hymns[0].slides.len(), h.slides.len());
    assert!(edited.is_empty());
}

#[test]
fn search_finds_the_fixed_word_and_not_the_typo() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let (hymns, edited) = indexed(&l, &edits_dir, &d.path().join("index.bin"));
    let mut s = Searcher::new(hymns).with_edited(edited);
    assert!(s.is_edited(&h.path));
    assert_eq!(s.search("cerul spune").len(), 1);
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
            let draft = match edits::load(&edits, &l, &h, None) {
                Ok(d) => d,
                Err(e) => {
                    note(2, &h, format!("load: {e:#}"));
                    continue;
                }
            };
            match edits::save(&edits, &l, &h, &draft, None) {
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

/// Fixes one hymn of each real hymnal in a temp edits folder and checks that
/// only those change. Prints the time of the overlay. Run it like
/// `every_real_hymn_saves_unchanged`. It never writes into that folder.
#[test]
#[ignore]
fn real_hymnals_show_only_the_fixed_hymns() {
    use std::time::Instant;
    let root = PathBuf::from(std::env::var_os("LUMEN_REAL_HYMNALS").expect("LUMEN_REAL_HYMNALS"));
    let tmp = tempfile::tempdir().unwrap();
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    let libraries: Vec<Library> = dirs
        .iter()
        .map(|dir| {
            let code = dir.file_name().unwrap().to_string_lossy().into_owned();
            Library {
                name: code.clone(),
                ..lib(dir, Some(&code))
            }
        })
        .collect();
    let cfg = Config {
        libraries: libraries.clone(),
        ..Config::default()
    };
    let base = refresh::index_with_cache(&cfg, false, Some(&tmp.path().join("index.bin")));
    let timed = |edits: &Path| {
        let mut hymns = base.clone();
        let t = Instant::now();
        let edited = edits::overlay(&mut hymns, &libraries, edits);
        (hymns, edited, t.elapsed())
    };
    let (same, none, t_none) = timed(&tmp.path().join("missing"));
    assert!(none.is_empty() && same == base);
    let edits_dir = tmp.path().join("edits");
    std::fs::create_dir_all(&edits_dir).unwrap();
    let (_, none, t_empty) = timed(&edits_dir);
    assert!(none.is_empty());

    // One hymn of each hymnal, the first whose fix saves.
    let mut fixed = Vec::new();
    for l in &libraries {
        for h in base.iter().filter(|h| h.library == l.name) {
            let word = format!("Qzxfix{}", fixed.len());
            let Ok(mut draft) = edits::load(&edits_dir, l, h, None) else {
                continue;
            };
            let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
            if texts.is_empty() {
                continue;
            }
            texts[0] = format!("{word} {}", texts[0]);
            if edits::apply(&mut draft, &texts).is_ok()
                && edits::save(&edits_dir, l, h, &draft, None).is_ok()
            {
                fixed.push((h.path.clone(), word));
                break;
            }
        }
    }
    assert_eq!(fixed.len(), libraries.len(), "one fix per hymnal");
    let (hymns, edited, t_all) = timed(&edits_dir);
    let want: HashSet<PathBuf> = fixed.iter().map(|(p, _)| p.clone()).collect();
    assert_eq!(edited.keys().cloned().collect::<HashSet<_>>(), want);
    let paths = |v: &[Hymn]| v.iter().map(|h| h.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths(&hymns), paths(&base));
    let changed: HashSet<PathBuf> = hymns
        .iter()
        .zip(&base)
        .filter(|(a, b)| a != b)
        .map(|(a, _)| a.path.clone())
        .collect();
    assert_eq!(changed, want);
    let mut s = Searcher::new(hymns).with_edited(edited);
    for (path, word) in &fixed {
        assert!(s.is_edited(path));
        let hits: Vec<PathBuf> = s
            .search(word)
            .iter()
            .map(|h| h.entry.path.clone())
            .collect();
        assert_eq!(hits.first(), Some(path), "{word}");
    }

    // Keep two fixes only.
    for (path, _) in &fixed[2..] {
        let l = libraries
            .iter()
            .find(|l| path.starts_with(&l.path))
            .unwrap();
        edits::reset(&edits_dir, l, path, None).unwrap();
    }
    let (_, two, t_two) = timed(&edits_dir);
    assert_eq!(two.len(), 2);
    println!(
        "{} hymns in {} hymnals. overlay: no folder {t_none:?}, empty folder {t_empty:?}, two fixes {t_two:?}, {} fixes {t_all:?}",
        base.len(),
        libraries.len(),
        fixed.len()
    );
}
