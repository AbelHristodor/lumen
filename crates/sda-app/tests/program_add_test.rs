//! The add box of the Program tab: one field that finds hymns, Bible
//! references and files of the download folder, and adds the highlighted one.

use iced::keyboard::{self, Key};
use iced::{event, window};
use iced_test::{Simulator, selector};
use sda_app::msg::ProgramMsg;
use sda_app::state::program::{self as program, AddHit, Group};
use sda_app::{App, Msg, Tab};
use sda_core::bible::{self, Reference};
use sda_core::media::Kind;
use sda_core::program::Point;
use sda_core::resolve::SlideContent;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sda-core/tests/fixtures/bible_mini.json"
);
const HYMNS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../sda-core/tests/fixtures");

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

/// The fixture Bible installed and loaded as the main version.
fn with_bible(app: &mut App) {
    let dir = &app.core.paths.bibles_dir;
    std::fs::create_dir_all(dir).expect("bibles dir");
    std::fs::copy(FIXTURE, dir.join("bible_mini.json")).expect("copy fixture");
    let b = bible::load(Path::new(FIXTURE)).expect("fixture bible");
    app.bible.bible = Some(Arc::new(b));
    app.bible.version = Some("bible_mini".into());
}

fn hymn(name: &str) -> PathBuf {
    Path::new(HYMNS).join(name)
}

fn query(app: &mut App, text: &str) {
    let _ = app.update(v(ProgramMsg::Query(text.into())));
}

#[test]
fn a_number_finds_the_hymn_first() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "150");
    let results = &app.program.add.results;
    assert_eq!(results.first(), Some(&AddHit::Hymn(hymn("150.pptx"))));
    assert!(!results.iter().any(|h| matches!(h, AddHit::Reference(_))));
}

#[test]
fn a_reference_comes_before_hymns() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-2");
    let want = Reference {
        book: 0,
        chapter: 1,
        verses: Some((1, 2)),
    };
    assert_eq!(
        app.program.add.results.first(),
        Some(&AddHit::Reference(want))
    );
}

#[test]
fn no_bible_version_gives_no_reference() {
    let mut app = app();
    query(&mut app, "gen 1 1-2");
    assert!(
        !app.program
            .add
            .results
            .iter()
            .any(|h| matches!(h, AddHit::Reference(_)))
    );
}

/// A download folder with `names` as empty files.
fn downloads(app: &mut App, names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for n in names {
        std::fs::write(dir.path().join(n), b"").expect("file");
    }
    app.core.cfg.download_dir = Some(dir.path().to_string_lossy().into_owned());
    dir
}

#[test]
fn files_of_the_download_folder_are_found_without_accents() {
    let mut app = app();
    let dir = downloads(&mut app, &["Învățătură.mp3", "invatare.txt"]);
    query(&mut app, "invat");
    let files: Vec<&AddHit> = app
        .program
        .add
        .results
        .iter()
        .filter(|h| matches!(h, AddHit::File(_)))
        .collect();
    assert_eq!(files, [&AddHit::File(dir.path().join("Învățătură.mp3"))]);
}

/// The hymn point of the indexed hymn at `path`.
fn hymn_point(app: &App, path: &Path) -> Point {
    let h = app.core.searcher.as_ref().unwrap().hymn_at(path).unwrap();
    sda_app::state::program::hymn_point(h)
}

#[test]
fn enter_adds_the_highlighted_hit_and_keeps_the_box_ready() {
    let mut app = app();
    let dir = downloads(&mut app, &["150 intro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    let _ = app.update(v(ProgramMsg::ResultPick(app.program.add.at)));
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    let want = Point::file(dir.path().join("150 intro.mp3"), Kind::Audio);
    assert_eq!(points, [&want]);
    assert_eq!(app.program.add.query, "");
    assert!(app.program.add.results.is_empty());
    // A hymn point starts no loader, so the one task left is the focus.
    query(&mut app, "150");
    let task = app.update(v(ProgramMsg::ResultPick(0)));
    assert!(task.units() > 0, "the pick focuses the field again");
}

/// Three file points, the second one selected.
fn abc() -> App {
    let mut app = app();
    let paths = ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from).to_vec();
    let _ = app.update(v(ProgramMsg::FilesChosen(paths)));
    let _ = app.update(v(ProgramMsg::Select(1)));
    app
}

#[test]
fn arrows_move_the_results_not_the_list() {
    let mut app = abc();
    let _dir = downloads(&mut app, &["150 intro.mp3", "150 outro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(app.program.add.at, 1);
    let _ = app.update(v(ProgramMsg::MoveSelection(5)));
    assert_eq!(app.program.add.results[3], AddHit::NewText);
    assert_eq!(app.program.add.at, 3, "the cursor stops on the last result");
    let _ = app.update(v(ProgramMsg::MoveSelection(-9)));
    assert_eq!(app.program.add.at, 0);
}

/// A searcher over text songs, one per `(number, title)`, in library `test`.
fn songs(app: &mut App, songs: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for (n, title) in songs {
        let song = format!("Title: {title}\nNumber: {n}\n\n[Verse 1]\nline\n");
        std::fs::write(dir.path().join(format!("{n}.txt")), song).expect("song");
    }
    let hymns = sda_core::index::refresh_index(dir.path(), "test", &[]);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    dir
}

fn groups(app: &App) -> Vec<Group> {
    app.program
        .add
        .results
        .iter()
        .map(program::hit_group)
        .collect()
}

fn count(app: &App, g: Group) -> usize {
    groups(app).into_iter().filter(|x| *x == g).count()
}

#[test]
fn each_group_keeps_its_cap() {
    let mut app = app();
    // Eight songs, four files and seven verses all hold the word.
    let titles: Vec<String> = (1..=8).map(|i| format!("Mercy song {i}")).collect();
    let list: Vec<(String, &str)> = (1..=8)
        .map(|i| (i.to_string(), titles[i - 1].as_str()))
        .collect();
    let list: Vec<(&str, &str)> = list.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    let _songs = songs(&mut app, &list);
    let _dir = downloads(
        &mut app,
        &["mercy a.mp3", "mercy b.mp3", "mercy c.mp3", "mercy d.mp3"],
    );
    let verses = (1..=7).map(|i| format!("mercy verse {i}")).collect();
    let mut books = vec![bible::Book { chapters: vec![] }; 66];
    books[0].chapters = vec![verses];
    app.bible.bible = Some(Arc::new(bible::Bible {
        code: "bible_mini".into(),
        books,
    }));
    app.bible.version = Some("bible_mini".into());
    query(&mut app, "mercy");
    assert_eq!(count(&app, Group::Hymns), 6, "at most six hymns");
    assert_eq!(count(&app, Group::VerseText), 5, "at most five verses");
    assert_eq!(count(&app, Group::Files), 3, "at most three files");
    assert_eq!(app.program.add.results.len(), 15, "no total cap");
    let mut want = vec![Group::Hymns; 6];
    want.extend([Group::VerseText; 5]);
    want.extend([Group::Files; 3]);
    want.push(Group::New);
    assert_eq!(groups(&app), want, "the groups keep their order");
}

#[test]
fn a_reference_gives_at_most_two_rows_before_the_hymns() {
    let mut app = app();
    with_bible(&mut app);
    let _songs = songs(
        &mut app,
        &[("1", "John 3 16 song"), ("2", "John 3 16 hymn")],
    );
    query(&mut app, "john 3 16");
    assert_eq!(count(&app, Group::Reference), 2);
    assert_eq!(
        &groups(&app)[..3],
        [Group::Reference, Group::Reference, Group::Hymns]
    );
}

#[test]
fn a_reference_with_verses_gives_the_range_then_the_chapter() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "john 3:16-18");
    let range = Reference {
        book: 42,
        chapter: 3,
        verses: Some((16, 18)),
    };
    let chapter = Reference {
        verses: None,
        ..range
    };
    let results = &app.program.add.results;
    assert_eq!(
        results[..2],
        [AddHit::Reference(range), AddHit::Reference(chapter)]
    );
    let texts = |h: &AddHit| {
        (
            program::hit_label(&app, h),
            program::hit_detail(&app, h),
            program::hit_tag(&app, h),
        )
    };
    let tag = Some("MINI".to_string());
    assert_eq!(
        texts(&results[0]),
        ("John 3:16-18".into(), "3 verses".into(), tag.clone())
    );
    assert_eq!(
        texts(&results[1]),
        ("John 3".into(), "18 verses".into(), tag)
    );
}

#[test]
fn a_chapter_reference_gives_one_row() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "john 3");
    let chapter = Reference {
        book: 42,
        chapter: 3,
        verses: None,
    };
    let refs: Vec<&AddHit> = app
        .program
        .add
        .results
        .iter()
        .filter(|h| program::hit_group(h) == Group::Reference)
        .collect();
    assert_eq!(refs, [&AddHit::Reference(chapter)]);
}

#[test]
fn a_word_gives_verse_rows_with_a_snippet() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "earth");
    let verses: Vec<&AddHit> = app
        .program
        .add
        .results
        .iter()
        .filter(|h| program::hit_group(h) == Group::VerseText)
        .collect();
    assert_eq!(verses.len(), 2, "{verses:?}");
    let AddHit::Verse(r, snippet) = verses[0] else {
        panic!("a verse row");
    };
    assert_eq!(program::hit_label(&app, verses[0]), "Genesis 1:1");
    assert_eq!(r.verses, Some((1, 1)));
    assert_eq!(snippet, "…ed the heaven and the earth.");
    assert_eq!(program::hit_detail(&app, verses[0]), *snippet);
    assert_eq!(program::hit_tag(&app, verses[0]), Some("MINI".into()));
    let AddHit::Verse(_, near) = verses[1] else {
        panic!("a verse row");
    };
    assert_eq!(near, "And the earth was without form", "no cut, no mark");
}

#[test]
fn a_short_query_a_number_or_a_reference_gives_no_verse_rows() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "he");
    assert_eq!(count(&app, Group::VerseText), 0, "two letters");
    query(&mut app, "the");
    assert!(count(&app, Group::VerseText) > 0, "three letters do");
    // A verse that holds the digits still gives no row for a bare number.
    let mut books = vec![bible::Book { chapters: vec![] }; 66];
    books[0].chapters = vec![vec![
        "psalm 150 of praise".into(),
        "read john 3 today".into(),
    ]];
    app.bible.bible = Some(Arc::new(bible::Bible {
        code: "bible_mini".into(),
        books,
    }));
    query(&mut app, "150");
    assert_eq!(count(&app, Group::VerseText), 0, "a bare number");
    query(&mut app, "psalm 150 of");
    assert_eq!(count(&app, Group::VerseText), 1, "words with a number do");
    query(&mut app, "john 3");
    assert_eq!(count(&app, Group::Reference), 1);
    assert_eq!(count(&app, Group::VerseText), 0, "a reference");
}

#[test]
fn a_verse_pick_adds_that_one_verse() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "world");
    let at = app
        .program
        .add
        .results
        .iter()
        .position(|h| matches!(h, AddHit::Verse(..)))
        .expect("a verse row");
    let _ = app.update(v(ProgramMsg::ResultPick(at)));
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    let want = Point::Bible {
        version: "bible_mini".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    assert_eq!(points, [&want]);
}

/// Two hymnals that both hold hymn 23, the second one current. IC920 also
/// holds hymn 300 `Ioan 3 cântare`.
fn two_hymnals(app: &mut App) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let mut libs = Vec::new();
    for (code, name, abbr, title) in [
        (
            "ro_ic736",
            "Imnuri Creștine 736",
            "IC736",
            "Isus e Păstorul",
        ),
        (
            "ro_ic920",
            "Imnuri Creștine 920",
            "IC920",
            "Domnul e Păstorul meu",
        ),
    ] {
        let dir = tmp.path().join(code);
        std::fs::create_dir_all(&dir).expect("dir");
        let song = format!("Title: {title}\nNumber: 23\n\n[Verse 1]\nline\n");
        std::fs::write(dir.join("23.txt"), song).expect("song");
        libs.push(sda_core::library::Library {
            name: name.into(),
            path: dir.to_string_lossy().into_owned(),
            enabled: true,
            managed_by_git: true,
            code: Some(code.into()),
            language: None,
            abbreviation: Some(abbr.into()),
        });
    }
    let song = "Title: Ioan 3 cântare\nNumber: 300\n\n[Verse 1]\nline\n";
    std::fs::write(tmp.path().join("ro_ic920/300.txt"), song).expect("song");
    app.core.cfg.libraries = libs;
    // The index lists IC736 first, so only the current bonus puts IC920 first.
    app.core.cfg.hymnal = Some("Imnuri Creștine 920".into());
    let hymns = sda_core::refresh::index_with_cache(&app.core.cfg, true, None);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    tmp
}

fn hymn_texts(app: &App) -> Vec<(String, String, Option<String>)> {
    app.program
        .add
        .results
        .iter()
        .filter(|h| program::hit_group(h) == Group::Hymns)
        .map(|h| {
            (
                program::hit_label(app, h),
                program::hit_detail(app, h),
                program::hit_tag(app, h),
            )
        })
        .collect()
}

#[test]
fn a_number_lists_it_from_every_hymnal_the_current_first() {
    let mut app = app();
    let _tmp = two_hymnals(&mut app);
    query(&mut app, "23");
    assert_eq!(
        hymn_texts(&app),
        [
            (
                "23 Domnul e Păstorul meu".to_string(),
                "Imnuri Creștine 920".to_string(),
                Some("IC920".to_string())
            ),
            (
                "23 Isus e Păstorul".to_string(),
                "Imnuri Creștine 736".to_string(),
                Some("IC736".to_string())
            ),
        ]
    );
}

#[test]
fn another_hymnal_reorders_the_hymns_and_highlights_the_first() {
    let mut app = app();
    let _tmp = two_hymnals(&mut app);
    let _dir = downloads(&mut app, &["23 intro.mp3"]);
    query(&mut app, "23");
    let _ = app.update(v(ProgramMsg::MoveSelection(2)));
    assert_eq!(app.program.add.at, 2);
    let _ = app.update(v(ProgramMsg::NextHymnal));
    assert_eq!(app.program.add.at, 0, "the first hymn row");
    assert_eq!(hymn_texts(&app)[0].2, Some("IC736".into()), "it wraps");
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Imnuri Creștine 736"));
    let current = sda_core::library::current(&app.core.cfg).map(|l| l.name.as_str());
    assert_eq!(
        current,
        Some("Imnuri Creștine 736"),
        "the Hymns tab shares it"
    );
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    let _ = app.update(v(ProgramMsg::AddHymnal("Imnuri Creștine 920".into())));
    assert_eq!(app.program.add.at, 0);
    assert_eq!(hymn_texts(&app)[0].2, Some("IC920".into()));
}

#[test]
fn the_highlight_goes_to_the_first_hymn_after_the_references() {
    let mut app = app();
    with_bible(&mut app);
    let _tmp = two_hymnals(&mut app);
    // `ioan 3` is a chapter and the title of a hymn.
    query(&mut app, "ioan 3");
    assert_eq!(&groups(&app)[..2], [Group::Reference, Group::Hymns]);
    let _ = app.update(v(ProgramMsg::NextHymnal));
    assert_eq!(app.program.add.at, 1);
}

#[test]
fn escape_closes_the_results_then_clears_the_text() {
    let mut app = abc();
    query(&mut app, "150");
    assert!(program::results_shown(&app));
    let _ = app.update(Msg::Clear);
    assert!(!program::results_shown(&app), "the results close");
    assert_eq!(app.program.add.query, "150", "the text stays");
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.query, "");
    assert!(app.program.add.results.is_empty());
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(app.program.deck.len(), 3);
}

#[test]
fn down_opens_closed_results_again() {
    let mut app = abc();
    let _dir = downloads(&mut app, &["150 intro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(Msg::Clear);
    assert!(!program::results_shown(&app));
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    assert!(program::results_shown(&app), "the results open again");
    assert_eq!(
        app.program.selected,
        Some(1),
        "the list keeps its selection"
    );
}

#[test]
fn a_pick_closes_the_results() {
    let mut app = app();
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    assert!(!app.program.add.open);
    query(&mut app, "150");
    assert!(app.program.add.open, "typing opens them");
}

fn key_event(key: Key, text: Option<&str>, modifiers: keyboard::Modifiers) -> iced::Event {
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

#[test]
fn cmd_l_in_the_add_box_gives_the_next_hymnal_and_types_nothing() {
    let mut app = app();
    let _tmp = two_hymnals(&mut app);
    query(&mut app, "23");
    // macOS sends the letter as text with Cmd held.
    let press = key_event(
        Key::Character("l".into()),
        Some("l"),
        keyboard::Modifiers::COMMAND,
    );
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(sda_app::view::program::ADD_ID))
        .expect("the add box");
    let status = ui.simulate([
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(
            keyboard::Modifiers::COMMAND,
        )),
        press.clone(),
    ]);
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        !msgs
            .iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::Query(_)))),
        "no letter typed: {msgs:?}"
    );
    let status = status.last().copied().unwrap_or(event::Status::Captured);
    let filter =
        |s, tab| sda_app::shortcuts::filter(press.clone(), s, window::Id::unique(), tab, None);
    let msg = filter(status, Tab::Program).expect("the key maps");
    assert!(matches!(msg, Msg::Program(ProgramMsg::NextHymnal)));
    assert!(
        matches!(
            filter(event::Status::Captured, Tab::Program),
            Some(Msg::Program(ProgramMsg::NextHymnal))
        ),
        "it passes a field that took it"
    );
    assert!(filter(event::Status::Captured, Tab::Hymns).is_none());
    let _ = app.update(msg);
    assert_eq!(app.program.add.query, "23");
    assert_eq!(hymn_texts(&app)[0].2, Some("IC736".into()));
}

fn cmd_k(tab: Tab) -> Option<Msg> {
    let k = Key::Character("k".into());
    let e = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::COMMAND,
        text: None,
        repeat: false,
    });
    sda_app::shortcuts::filter(e, event::Status::Ignored, window::Id::unique(), tab, None)
}

#[test]
fn the_search_key_focuses_the_add_box() {
    let mut app = app();
    let msg = cmd_k(Tab::Program).expect("the key maps on the Program tab");
    assert!(matches!(msg, Msg::FocusSearch));
    let task = app.update(msg);
    assert_eq!(app.tab, Tab::Program);
    assert!(task.units() > 0, "a focus task");
}

#[test]
fn a_blank_query_gives_no_results() {
    let mut app = app();
    query(&mut app, "   ");
    assert!(app.program.add.results.is_empty());
    assert_eq!(app.program.add.query, "   ");
}

#[test]
fn no_match_gives_nothing_and_enter_adds_nothing() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "zzqqxxjj");
    assert!(app.program.add.results.is_empty());
    let _ = app.update(v(ProgramMsg::ResultPick(app.program.add.at)));
    assert!(app.program.deck.is_empty());
}

#[test]
fn a_reference_pick_lists_every_verse_of_its_range() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-3");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    query(&mut app, "gen 1");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    let range = Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![1, 2, 3],
    };
    let chapter = Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![],
    };
    assert_eq!(points, [&range, &chapter]);
}

#[test]
fn a_pick_with_replace_swaps_the_point_in_place() {
    let mut app = abc();
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Err("broken".into()))));
    assert!(app.program.deck.items()[1].error.is_some());
    app.program.add.replace = Some(id);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 3);
    assert_eq!(items[1].id, id);
    assert_eq!(items[1].point, hymn_point(&app, &hymn("150.pptx")));
    assert_eq!(items[1].error, None);
    assert!(!items[1].missing);
    assert!(!items[1].slides.is_empty(), "the hymn slides are filled");
    assert_eq!(app.program.add.replace, None);
    let first = &app.program.deck.items()[0].point;
    assert_eq!(first, &Point::file(PathBuf::from("a.jpg"), Kind::Image));
}

#[test]
fn a_replace_of_a_gone_row_adds_instead() {
    let mut app = abc();
    app.program.add.replace = Some(999);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 4);
    assert_eq!(items[2].point, hymn_point(&app, &hymn("150.pptx")));
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn typing_in_the_field_fills_the_results() {
    let mut app = app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(sda_app::view::program::ADD_ID))
        .expect("the add box");
    ui.typewrite("150");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(app.program.add.query, "150");
    assert_eq!(app.program.add.results[0], AddHit::Hymn(hymn("150.pptx")));
}

#[test]
fn a_click_on_a_result_adds_it() {
    let mut app = app();
    let dir = downloads(&mut app, &["psalm.mp3"]);
    query(&mut app, "psalm");
    let mut ui = Simulator::new(app.view_operator());
    ui.click("psalm.mp3").expect("the result row");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    assert_eq!(
        points,
        [&Point::file(dir.path().join("psalm.mp3"), Kind::Audio)]
    );
}

#[test]
fn the_menu_wins_when_it_is_open() {
    let mut app = app();
    let _dir = downloads(&mut app, &["150 intro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MenuToggle));
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    assert_eq!(app.program.add.at, 0, "the menu takes the arrows");
    let _ = app.update(Msg::Clear);
    assert!(app.program.menu.is_none());
    assert_eq!(app.program.add.query, "150", "the menu takes Escape first");
    assert_eq!(
        app.program.add.results.len(),
        3,
        "a hymn, a file, a new text slide"
    );
}

#[test]
fn the_stored_preview_follows_the_highlight() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-2");
    assert!(matches!(app.program.add.results[0], AddHit::Reference(_)));
    assert!(matches!(app.program.add.results[1], AddHit::Reference(_)));
    assert!(matches!(app.program.add.results[2], AddHit::Hymn(_)));
    let preview = &app.program.add.preview;
    assert!(
        matches!(preview, Some(SlideContent::Verses { .. })),
        "{preview:?}"
    );
    let _ = app.update(v(ProgramMsg::MoveSelection(2)));
    let preview = &app.program.add.preview;
    assert!(
        matches!(preview, Some(SlideContent::Styled(_))),
        "{preview:?}"
    );
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.preview, None);
}

#[test]
fn an_outside_click_closes_the_results_and_keeps_the_text() {
    let mut app = abc();
    query(&mut app, "150");
    assert!(program::results_shown(&app));
    let _ = app.update(v(ProgramMsg::ResultsClose));
    assert!(!program::results_shown(&app), "the results close");
    assert_eq!(app.program.add.query, "150", "the text stays");
}

#[test]
fn a_click_on_the_preview_closes_the_results() {
    let mut app = app();
    query(&mut app, "150");
    let mut ui = Simulator::new(app.view_operator());
    ui.point_at((900.0, 500.0));
    let _ = ui.simulate(iced_test::simulator::click());
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(!program::results_shown(&app));
    assert_eq!(app.program.add.query, "150");
}

#[test]
fn a_click_in_the_add_box_keeps_the_results() {
    let mut app = app();
    query(&mut app, "150");
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(sda_app::view::program::ADD_ID))
        .expect("the add box");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(program::results_shown(&app));
}

#[test]
fn escape_on_no_match_closes_the_card_and_keeps_the_text() {
    let mut app = app();
    query(&mut app, "zzqqxxjj");
    let none = app.core.strings.results_none_fmt.replace("{}", "zzqqxxjj");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(none.as_str()).is_ok(), "the no match card shows");
    drop(ui);
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.query, "zzqqxxjj", "the text stays");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(none.as_str()).is_err(), "the card closes");
    drop(ui);
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.query, "");
}

#[test]
fn a_file_result_names_the_place_and_the_kind() {
    let mut app = app();
    let dir = downloads(&mut app, &["psalm.mp3"]);
    let hit = AddHit::File(dir.path().join("psalm.mp3"));
    assert_eq!(program::hit_detail(&app, &hit), "Downloads · Sound");
}

#[test]
fn the_main_bible_loads_at_start_without_the_bible_tab() {
    let mut app = App::for_test();
    let dir = app.core.paths.bibles_dir.clone();
    std::fs::create_dir_all(&dir).expect("bibles dir");
    std::fs::copy(FIXTURE, dir.join("ro_mini.json")).expect("copy fixture");
    app.core.cfg.bible_version = Some("ro_mini".into());
    let tab = app.tab;
    let _ = app.start();
    assert_eq!(app.tab, tab, "the start tab stays");
    assert_eq!(
        app.bible.busy.as_deref(),
        Some("ro_mini"),
        "the load started"
    );
    let b = bible::load(&dir.join("ro_mini.json")).expect("fixture bible");
    let _ = app.update(Msg::Bible(sda_app::msg::BibleMsg::Loaded(
        "ro_mini".into(),
        Ok(Arc::new(b)),
    )));
    let _ = app.update(Msg::Tab(Tab::Program));
    query(&mut app, "ioan 3 16");
    let first = app.program.add.results.first().cloned().expect("a result");
    assert!(matches!(first, AddHit::Reference(_)), "{first:?}");
    assert_eq!(program::hit_label(&app, &first), "Ioan 3:16");
    assert!(
        app.program.add.preview.is_some(),
        "the reference has a preview"
    );
    query(&mut app, "earth");
    assert!(
        app.program
            .add
            .results
            .iter()
            .any(|h| matches!(h, AddHit::Verse(..))),
        "verse text rows"
    );
}

#[test]
fn the_results_end_with_a_new_text_slide_that_the_keys_reach() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-2");
    let results = &app.program.add.results;
    assert!(
        matches!(results[0], AddHit::Reference(_)),
        "the order stays"
    );
    assert_eq!(results.last(), Some(&AddHit::NewText));
    assert_eq!(groups(&app).last(), Some(&Group::New));
    assert_eq!(groups(&app).iter().filter(|g| **g == Group::New).count(), 1);
    let n = app.program.add.results.len();
    let _ = app.update(v(ProgramMsg::MoveSelection(99)));
    assert_eq!(app.program.add.at, n - 1, "the arrows reach the entry");
    let _ = app.update(v(ProgramMsg::ResultPick(app.program.add.at)));
    let e = app.editor.as_ref().expect("the editor opens");
    match &e.content {
        sda_app::state::editor::Content::Text(t) => {
            assert_eq!(t.title.text().trim_end(), "gen 1 1-2");
            assert!(t.item.is_none());
        }
        _ => panic!("not a text slide"),
    }
    assert!(app.program.deck.is_empty(), "nothing is added yet");
    assert_eq!(app.program.add.query, "", "the box empties");
}

#[test]
fn the_new_text_row_reads_the_query() {
    let mut app = app();
    query(&mut app, "150");
    let s = app.core.strings.clone();
    assert_eq!(program::hit_label(&app, &AddHit::NewText), s.text_new);
    assert_eq!(
        program::hit_detail(&app, &AddHit::NewText),
        s.text_new_detail_fmt.replace("{}", "150")
    );
    let mut ui = Simulator::new(app.view_operator());
    ui.click(s.text_new.as_str()).expect("the row");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter().any(|m| matches!(
            m,
            Msg::Program(ProgramMsg::ResultPick(i)) if *i == app.program.add.results.len() - 1
        )),
        "{msgs:?}"
    );
}

#[test]
fn the_no_match_card_offers_a_new_text_slide_with_the_query() {
    let mut app = app();
    query(&mut app, "zzqqxxjj");
    assert!(app.program.add.results.is_empty());
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    let detail = s.text_new_detail_fmt.replace("{}", "zzqqxxjj");
    assert!(ui.find(detail.as_str()).is_ok());
    ui.click(s.text_new.as_str()).expect("the entry");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter().any(|m| matches!(
            m,
            Msg::Editor(sda_app::msg::EditorMsg::NewText(q)) if q == "zzqqxxjj"
        )),
        "{msgs:?}"
    );
}

#[test]
fn a_blank_query_shows_no_new_text_entry() {
    let mut app = app();
    query(&mut app, "  ");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.text_new.as_str()).is_err());
}
