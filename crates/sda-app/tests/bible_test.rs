use iced::keyboard::Modifiers;
use iced::{Settings, Size};
use iced_test::{Simulator, selector};
use sda_app::msg::BibleMsg;
use sda_app::state::bible as pane;
use sda_app::{App, Msg, Tab};
use sda_core::bible::{self, Bible, Coverage, VersionInfo};
use sda_core::i18n::Language;
use sda_core::present::Source;
use sda_core::resolve::SlideContent;
use sda_core::theme::Prop;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

fn mini() -> Arc<Bible> {
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/bible_mini.json"
    ));
    Arc::new(bible::load(path).expect("fixture bible"))
}

fn app() -> App {
    let mut app = App::for_test();
    app.bible.bible = Some(mini());
    app.bible.version = Some("bible_mini".into());
    app.bible.installed = vec!["bible_mini".into()];
    let _ = app.update(Msg::Tab(Tab::Bible));
    app
}

#[test]
fn input_jumps_on_short_reference() {
    let mut app = app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(sda_app::view::bible::INPUT_ID))
        .expect("input");
    ui.typewrite("joh 3 16-18");
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.bible.book, 42);
    assert_eq!(app.bible.chapter, 3);
    assert_eq!(app.bible.selected, BTreeSet::from([16, 17, 18]));
    assert_eq!(app.bible.preview_slide, 0);
}

#[test]
fn present_builds_verse_slides() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16, 17, 18]);
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    let n = app.live.present.slides.len();
    assert!((1..=3).contains(&n), "packed into {n} slides");
    assert_eq!(app.live.present.title, "John 3:16-18");
    assert!(matches!(
        &app.live.present.source,
        Source::Bible { version, reference }
            if version == "bible_mini" && reference == "John 3:16-18"
    ));
    app.live.theme.verses.min_size = 60.0;
    app.live.theme.text.margin = Prop::Set(0.45);
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert_eq!(
        app.live.present.slides.len(),
        3,
        "a tiny box gives one verse per slide"
    );
}

#[test]
fn version_pick_list_lists_installed() {
    let app = app();
    let mut ui = Simulator::new(app.view_operator());
    assert!(
        ui.find("MINI").is_ok(),
        "installed version abbreviation shows"
    );
}

fn press(app: &mut App, n: u32) {
    let _ = app.update(Msg::Bible(BibleMsg::Press(n)));
    let _ = app.update(Msg::Bible(BibleMsg::Release));
}

#[test]
fn click_toggles_shift_click_ranges() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    press(&mut app, 2);
    assert_eq!(app.bible.selected, BTreeSet::from([2]));
    press(&mut app, 4);
    assert_eq!(app.bible.selected, BTreeSet::from([2, 4]));
    press(&mut app, 2);
    assert_eq!(
        app.bible.selected,
        BTreeSet::from([4]),
        "second click deselects"
    );
    assert_eq!(app.bible.anchor, Some(2));

    let _ = app.update(Msg::Modifiers(Modifiers::SHIFT));
    press(&mut app, 6);
    assert_eq!(app.bible.selected, BTreeSet::from([2, 3, 4, 5, 6]));
    assert_eq!(app.bible.anchor, Some(2), "shift keeps the anchor");
    let _ = app.update(Msg::Modifiers(Modifiers::empty()));

    let _ = app.update(Msg::Bible(BibleMsg::ClearSelection));
    assert!(app.bible.selected.is_empty());
    let _ = app.update(Msg::Bible(BibleMsg::Book(0)));
    assert_eq!(app.bible.chapter, 1);
    assert_eq!(app.bible.anchor, None);
}

#[test]
fn drag_selects_a_range() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    let _ = app.update(Msg::Bible(BibleMsg::Press(3)));
    assert!(app.bible.dragging);
    let _ = app.update(Msg::Bible(BibleMsg::Enter(5)));
    assert_eq!(app.bible.selected, BTreeSet::from([3, 4, 5]));
    let _ = app.update(Msg::Bible(BibleMsg::Enter(1)));
    assert_eq!(
        app.bible.selected,
        BTreeSet::from([1, 2, 3]),
        "drag upward replaces the drag range"
    );
    let _ = app.update(Msg::Bible(BibleMsg::Release));
    assert!(!app.bible.dragging);
    let _ = app.update(Msg::Bible(BibleMsg::Enter(9)));
    assert_eq!(
        app.bible.selected,
        BTreeSet::from([1, 2, 3]),
        "hover after release does nothing"
    );
}

#[test]
fn verse_row_click_selects_without_a_checkbox() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    // Tall enough that verse 16 is on screen without scrolling.
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(1400.0, 3000.0),
        app.view_operator(),
    );
    assert!(ui.find("Select to here").is_err());
    ui.click("For God so loved the world").expect("verse row");
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    // The simulator click emits only the press, so end the drag here.
    let _ = app.update(Msg::Bible(BibleMsg::Release));
    assert!(!app.bible.dragging);
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
}

#[test]
fn text_mode_searches_and_a_result_jumps() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::TextMode(true)));
    let _ = app.update(Msg::Bible(BibleMsg::Input("so loved".into())));
    assert_eq!(app.bible.results.len(), 1);
    let mut ui = Simulator::new(app.view_operator());
    ui.click("John 3:16").expect("search result button");
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.bible.book, 42);
    assert_eq!(app.bible.chapter, 3);
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
    let _ = app.update(Msg::Bible(BibleMsg::TextMode(false)));
    assert!(
        app.bible.results.is_empty(),
        "leaving text mode clears results"
    );
}

#[test]
fn submit_in_text_mode_jumps_to_the_first_result() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::TextMode(true)));
    let _ = app.update(Msg::Bible(BibleMsg::Input("so loved".into())));
    let _ = app.update(Msg::Bible(BibleMsg::Submit));
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
}

#[test]
fn preview_slides_follow_the_selection() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    assert!(
        !sda_app::state::bible::preview_slides(&app).is_empty(),
        "whole chapter when nothing is selected"
    );
    press(&mut app, 16);
    let slides = sda_app::state::bible::preview_slides(&app);
    assert_eq!(slides.len(), 1);
    match &slides[0] {
        sda_core::resolve::SlideContent::Verses {
            reference, verses, ..
        } => {
            assert_eq!(reference, "John 3:16");
            assert_eq!(verses.len(), 1);
        }
        _ => panic!("verses slide"),
    }
    let _ = app.update(Msg::Bible(BibleMsg::PreviewSlide(5)));
    assert_eq!(app.bible.preview_slide, 0, "clamped to the slide count");
}

#[test]
fn preview_footer_matches_the_projector() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16, 17, 18]);
    app.live.theme.footer = true;
    let slides = sda_app::state::bible::preview_slides(&app);
    let scene =
        sda_app::state::bible::preview_scene(&app, &slides[0], (320, 180)).expect("preview scene");
    match &scene.current {
        Some(sda_render::Layer::Text(slide)) => {
            assert_eq!(slide.footer, Some("John 3:16-18".into()));
        }
        _ => panic!("text layer"),
    }
}

#[test]
fn stale_version_load_is_dropped() {
    let mut app = App::for_test();
    app.bible.installed = vec!["bible_mini".into(), "other".into()];
    let _ = app.update(Msg::Bible(BibleMsg::Version("other".into())));
    assert_eq!(app.bible.version.as_deref(), Some("other"));
    assert_eq!(app.bible.busy.as_deref(), Some("other"));

    let _ = app.update(Msg::Bible(BibleMsg::Loaded(
        "bible_mini".into(),
        Ok(mini()),
    )));
    assert!(
        app.bible.bible.is_none(),
        "a load for another code is dropped"
    );
    assert_eq!(app.bible.busy.as_deref(), Some("other"), "still loading");

    let _ = app.update(Msg::Bible(BibleMsg::Version("bible_mini".into())));
    assert_eq!(
        app.bible.version.as_deref(),
        Some("other"),
        "the picker is a no op while a load runs"
    );

    let _ = app.update(Msg::Bible(BibleMsg::Loaded("other".into(), Ok(mini()))));
    assert!(app.bible.bible.is_some());
    assert!(app.bible.busy.is_none());
}

#[test]
fn drag_keeps_verses_selected_before_it() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    press(&mut app, 5);
    let _ = app.update(Msg::Bible(BibleMsg::Press(3)));
    let _ = app.update(Msg::Bible(BibleMsg::Enter(6)));
    assert_eq!(app.bible.selected, BTreeSet::from([3, 4, 5, 6]));
    let _ = app.update(Msg::Bible(BibleMsg::Enter(4)));
    assert_eq!(
        app.bible.selected,
        BTreeSet::from([3, 4, 5]),
        "verse 5 stays selected"
    );
    let _ = app.update(Msg::Bible(BibleMsg::Release));
}

#[test]
fn left_release_anywhere_ends_the_drag() {
    use iced::{event, mouse, window};
    let release = sda_app::shortcuts::filter(
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        event::Status::Captured,
        window::Id::unique(),
        Tab::Hymns,
        None,
    );
    assert!(matches!(release, Some(Msg::Bible(BibleMsg::Release))));
    let mut app = app();
    app.bible.dragging = true;
    if let Some(m) = release {
        let _ = app.update(m);
    }
    assert!(!app.bible.dragging);
}

#[test]
fn a_tab_change_ends_a_verse_drag() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    let _ = app.update(Msg::Bible(BibleMsg::Press(3)));
    assert!(app.bible.dragging);
    let _ = app.update(Msg::Tab(Tab::Program));
    assert!(!app.bible.dragging);
}

fn text_layer(scene: &sda_render::Scene) -> Arc<sda_core::resolve::ResolvedSlide> {
    match &scene.current {
        Some(sda_render::Layer::Text(slide)) => slide.clone(),
        _ => panic!("text layer"),
    }
}

#[test]
fn preview_scene_reuses_the_resolved_slide() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16, 17, 18]);
    let slides = sda_app::state::bible::preview_slides(&app);
    let scene = |app: &App, slides: &[sda_core::resolve::SlideContent]| {
        sda_app::state::bible::preview_scene(app, &slides[0], (320, 180)).expect("preview scene")
    };
    let a = text_layer(&scene(&app, &slides));
    let b = text_layer(&scene(&app, &slides));
    assert!(Arc::ptr_eq(&a, &b), "same slide keeps its Arc");

    // John 3 of the fixture ends at 18, so drop 18 to change the slide.
    press(&mut app, 18);
    let slides = sda_app::state::bible::preview_slides(&app);
    let c = text_layer(&scene(&app, &slides));
    assert!(!Arc::ptr_eq(&a, &c), "a new selection resolves anew");
}

#[test]
fn preview_slide_resets_from_slide_two() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.live.theme.verses.min_size = 60.0;
    app.live.theme.text.margin = Prop::Set(0.4);
    let all: BTreeSet<u32> = bible::verses(
        app.bible.bible.as_ref().expect("bible"),
        &app.bible.reference(),
    )
    .into_iter()
    .map(|(n, _)| n)
    .collect();
    app.bible.selected = all;
    let n = sda_app::state::bible::preview_slides(&app).len();
    assert!(n >= 2, "packed into {n} slides");
    let _ = app.update(Msg::Bible(BibleMsg::PreviewSlide(1)));
    assert_eq!(app.bible.preview_slide, 1);
    press(&mut app, 16);
    assert_eq!(app.bible.preview_slide, 0);
}

#[test]
fn book_names_follow_the_bible_language_not_the_ui() {
    use sda_app::state::bible::BibleState;
    use sda_core::i18n::Language;
    let mut st = BibleState::default();
    assert_eq!(st.language(), Language::En);
    st.version = Some("ro_vdc".into());
    assert_eq!(st.language(), Language::Ro);
    st.version = Some("it_riveduta".into());
    assert_eq!(st.language(), Language::It);
    st.version = Some("de_sch1951".into());
    assert_eq!(st.language(), Language::En);
}

#[test]
fn presenting_records_one_history_row_that_restores_the_selection() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16, 17, 18]);
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert_eq!(app.core.verse_history.len(), 1, "three verses are one row");
    assert_eq!(app.core.verse_history[0].verses, vec![16, 17, 18]);
    // Presenting the same selection again moves it up, no duplicate.
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert_eq!(app.core.verse_history.len(), 1);

    // `opened` rescanned the disk, the fixture is not installed there.
    app.bible.installed = vec!["bible_mini".into()];
    // Move away so the only "John 3:16-18" on screen is the history row.
    app.bible.selected.clear();
    app.bible.chapter = 1;
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(1400.0, 900.0),
        app.view_operator(),
    );
    ui.click("John 3:16-18").expect("history row");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Bible(BibleMsg::OpenHistory(0))))
    );
    let _ = app.update(Msg::Bible(BibleMsg::OpenHistory(0)));
    assert_eq!(app.bible.chapter, 3);
    assert_eq!(app.bible.selected, BTreeSet::from([16, 17, 18]));
}

#[test]
fn enter_in_the_bar_presents_once_the_preview_is_filled() {
    let mut app = app();
    // Reference mode: typing already jumped, Enter presents.
    let _ = app.update(Msg::Bible(BibleMsg::Input("joh 3 16".into())));
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
    let _ = app.update(Msg::Bible(BibleMsg::Submit));
    assert_eq!(app.live.present.title, "John 3:16");
    // Text mode: the first Enter jumps to the top hit, the second presents.
    let _ = app.update(Msg::LiveStop);
    let _ = app.update(Msg::Clear);
    let _ = app.update(Msg::Bible(BibleMsg::TextMode(true)));
    let _ = app.update(Msg::Bible(BibleMsg::Input("loved the world".into())));
    assert!(!app.bible.results.is_empty());
    let _ = app.update(Msg::Bible(BibleMsg::Submit));
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
    assert!(!app.live.present.is_loaded());
    let _ = app.update(Msg::Bible(BibleMsg::Submit));
    assert_eq!(app.live.present.title, "John 3:16");
}

#[test]
fn escape_clears_the_selection_then_closes_the_dialog() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::Input("joh 3 16".into())));
    let _ = app.update(Msg::Clear);
    assert!(app.bible.selected.is_empty());
    assert!(app.bible.input.is_empty());
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    let _ = app.update(Msg::Bible(BibleMsg::ManageFilter("kj".into())));
    let _ = app.update(Msg::Clear);
    assert!(!app.bible.manage_open);
    assert!(app.bible.manage_filter.is_empty());
}

#[test]
fn bibles_dialog_filter_narrows_the_list() {
    use sda_app::view::bible::filtered_versions;
    let mut app = app();
    let v = |code: &str, lang: &str, name: &str| VersionInfo {
        code: code.into(),
        language: lang.into(),
        name: name.into(),
        abbreviation: code.rsplit('_').next().unwrap().into(),
        public_domain: None,
        coverage: None,
    };
    app.bible.index = vec![
        v("en_kjv", "English", "King James Version"),
        v("ro_vdc", "Romanian", "Versiunea Dumitru Cornilescu"),
        v("it_riveduta", "Italian", "Riveduta"),
    ];
    assert_eq!(filtered_versions(&app.bible, Language::En).len(), 3);
    app.bible.manage_filter = "roman".into();
    assert_eq!(
        filtered_versions(&app.bible, Language::En)[0].code,
        "ro_vdc"
    );
    app.bible.manage_filter = "KJV".into();
    assert_eq!(
        filtered_versions(&app.bible, Language::En)[0].code,
        "en_kjv"
    );
    app.bible.manage_filter = "cornilescu".into();
    assert_eq!(filtered_versions(&app.bible, Language::En).len(), 1);
}

fn entry(code: &str, lang: &str, abbr: &str, coverage: Option<Coverage>) -> VersionInfo {
    VersionInfo {
        code: code.into(),
        language: lang.into(),
        name: format!("Name {abbr}"),
        abbreviation: abbr.into(),
        public_domain: None,
        coverage,
    }
}

#[test]
fn the_dialog_lists_the_app_language_first() {
    use sda_app::view::bible::filtered_versions;
    let mut app = app();
    app.bible.index = vec![
        entry("en_kjv", "English", "KJV", None),
        entry("ro_ntr", "Romanian", "NTR", None),
        entry("ro_vdc", "Romanian", "VDC", None),
        entry("it_x", "Italian", "X", None),
    ];
    let codes = |lang| -> Vec<String> {
        filtered_versions(&app.bible, lang)
            .iter()
            .map(|v| v.code.clone())
            .collect()
    };
    assert_eq!(codes(Language::Ro), ["ro_ntr", "ro_vdc", "en_kjv", "it_x"]);
    assert_eq!(codes(Language::En), ["en_kjv", "ro_ntr", "ro_vdc", "it_x"]);
}

#[test]
fn the_dialog_draws_200_rows_and_then_the_hint() {
    let mut app = app();
    app.bible.index = (0..1048)
        .map(|i| entry(&format!("aa_v{i:04}"), "L", &format!("V{i:04}"), None))
        .collect();
    app.bible
        .index
        .push(entry("ro_ntr", "Romanian", "NTR", None));
    app.bible.manage_open = true;
    let hint = app.core.strings.bible_narrow_hint.clone();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("V0199").is_ok());
        assert!(ui.find("V0200").is_err());
        assert!(ui.find(hint.as_str()).is_ok());
    }
    app.bible.manage_filter = "ro_ntr".into();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("NTR").is_ok());
    assert!(ui.find(hint.as_str()).is_err());
}

#[test]
fn the_dialog_flags_coverage() {
    let mut app = app();
    app.bible.manage_open = true;
    app.bible.index = vec![
        entry("en_a", "English", "A", Some(Coverage::Nt)),
        entry("en_b", "English", "B", Some(Coverage::Partial)),
    ];
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("New Testament").is_ok());
        assert!(ui.find("Incomplete").is_ok());
    }
    app.bible.index = vec![
        entry("en_c", "English", "C", Some(Coverage::Full)),
        entry("en_d", "English", "D", None),
        entry("en_e", "English", "E", Some(Coverage::Other)),
    ];
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Name E").is_ok());
    assert!(ui.find("New Testament").is_err());
    assert!(ui.find("Incomplete").is_err());
}

/// The fixture under another code. A worker loads it the same way.
fn version(code: &str) -> Arc<Bible> {
    let mut b = (*mini()).clone();
    b.code = code.into();
    Arc::new(b)
}

/// Install `code`, add it as an extra version and finish its load.
fn add_extra(app: &mut App, code: &str) {
    add_extra_bible(app, code, version(code));
}

/// Like `add_extra` with a Bible of its own shape.
fn add_extra_bible(app: &mut App, code: &str, bible: Arc<Bible>) {
    if !app.bible.installed.iter().any(|c| c == code) {
        app.bible.installed.push(code.into());
    }
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion(code.into())));
    let _ = app.update(Msg::Bible(BibleMsg::ExtraLoaded(code.into(), Ok(bible))));
}

/// John 3:16 selected.
fn at_john_3_16(app: &mut App) {
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16]);
}

fn first_verse(app: &App) -> (bool, String) {
    match &sda_app::state::bible::preview_slides(app)[0] {
        sda_core::resolve::SlideContent::Verses {
            verses, stacked, ..
        } => (*stacked, verses[0].1.clone()),
        _ => panic!("verses slide"),
    }
}

const JOHN_3_16: &str = "For God so loved the world";

#[test]
fn an_extra_version_stacks_under_the_main_text() {
    let mut app = app();
    at_john_3_16(&mut app);
    add_extra(&mut app, "en_two");
    assert_eq!(app.core.cfg.bible_extra, vec!["en_two".to_string()]);
    assert_eq!(app.bible.extra.len(), 1);
    assert_eq!(
        first_verse(&app),
        (true, format!("{JOHN_3_16}\n{JOHN_3_16}"))
    );
}

#[test]
fn a_symbol_separator_joins_the_versions() {
    let mut app = app();
    at_john_3_16(&mut app);
    add_extra(&mut app, "en_two");
    let _ = app.update(Msg::Bible(BibleMsg::Separator(Some("~".into()))));
    assert_eq!(app.core.cfg.bible_separator.as_deref(), Some("~"));
    assert_eq!(
        first_verse(&app),
        (true, format!("{JOHN_3_16}\n~ {JOHN_3_16}"))
    );
    let _ = app.update(Msg::Bible(BibleMsg::Separator(None)));
    assert_eq!(app.core.cfg.bible_separator, None);
}

#[test]
fn a_third_extra_version_is_refused() {
    let mut app = app();
    add_extra(&mut app, "en_two");
    add_extra(&mut app, "en_three");
    assert_eq!(app.core.cfg.bible_extra.len(), 2);
    add_extra(&mut app, "en_four");
    assert_eq!(
        app.core.cfg.bible_extra,
        vec!["en_two".to_string(), "en_three".to_string()]
    );
    assert_eq!(app.bible.extra.len(), 2);
}

#[test]
fn add_version_ignores_the_main_an_unknown_and_a_repeat() {
    let mut app = app();
    app.bible.installed = vec!["bible_mini".into()];
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("bible_mini".into())));
    assert!(app.core.cfg.bible_extra.is_empty(), "the main version");
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("en_gone".into())));
    assert!(app.core.cfg.bible_extra.is_empty(), "not installed");
    add_extra(&mut app, "en_two");
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("en_two".into())));
    assert_eq!(app.core.cfg.bible_extra, vec!["en_two".to_string()]);
}

#[test]
fn removing_the_extra_version_restores_plain_slides() {
    let mut app = app();
    at_john_3_16(&mut app);
    add_extra(&mut app, "en_two");
    assert!(first_verse(&app).0);
    let _ = app.update(Msg::Bible(BibleMsg::RemoveVersion("en_two".into())));
    assert!(app.core.cfg.bible_extra.is_empty());
    assert!(app.bible.extra.is_empty());
    assert_eq!(first_verse(&app), (false, JOHN_3_16.to_string()));
}

#[test]
fn a_late_load_of_a_removed_extra_is_dropped() {
    let mut app = app();
    app.bible.installed.push("en_two".into());
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("en_two".into())));
    assert_eq!(app.core.cfg.bible_extra.len(), 1);
    let _ = app.update(Msg::Bible(BibleMsg::RemoveVersion("en_two".into())));
    let _ = app.update(Msg::Bible(BibleMsg::ExtraLoaded(
        "en_two".into(),
        Ok(version("en_two")),
    )));
    assert!(app.bible.extra.is_empty());
    assert!(app.core.cfg.bible_extra.is_empty());
}

#[test]
fn a_failed_extra_load_drops_the_code_and_shows_the_error() {
    let mut app = app();
    app.bible.installed.push("en_two".into());
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("en_two".into())));
    assert_eq!(app.core.cfg.bible_extra.len(), 1);
    let _ = app.update(Msg::Bible(BibleMsg::ExtraLoaded(
        "en_two".into(),
        Err("bad json".into()),
    )));
    assert!(app.core.cfg.bible_extra.is_empty());
    assert!(app.bible.extra.is_empty());
    assert_eq!(app.bible.error.as_deref(), Some("bad json"));
}

#[test]
fn picking_an_extra_as_main_drops_it_from_the_extras() {
    let mut app = app();
    add_extra(&mut app, "en_two");
    assert_eq!(app.bible.extra.len(), 1);
    let _ = app.update(Msg::Bible(BibleMsg::Version("en_two".into())));
    assert_eq!(app.bible.version.as_deref(), Some("en_two"));
    assert!(app.core.cfg.bible_extra.is_empty());
    assert!(app.bible.extra.is_empty());
}

#[test]
fn present_with_an_extra_version_lists_both_in_the_live_strip() {
    let mut app = app();
    at_john_3_16(&mut app);
    add_extra(&mut app, "en_two");
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert_eq!(app.live.present.subtitle.as_deref(), Some("MINI · TWO"));
    assert!(matches!(
        &app.live.present.source,
        Source::Bible { version, .. } if version == "bible_mini"
    ));
    assert!(matches!(
        &app.live.present.slides[0],
        sda_core::resolve::SlideContent::Verses { stacked: true, .. }
    ));
    assert_eq!(app.core.verse_history[0].version, "bible_mini");
}

#[test]
fn extra_versions_show_as_chips_with_the_separator_picker() {
    use sda_app::view::bible::{ADD_VERSION_ID, SEPARATOR_ID, separator_choices};
    let mut app = app();
    app.bible.installed = vec!["bible_mini".into()];
    add_extra(&mut app, "en_two");
    app.bible.installed.push("en_three".into());
    let size = Size::new(1400.0, 900.0);
    {
        let mut ui = Simulator::with_size(Settings::default(), size, app.view_operator());
        assert!(ui.find("TWO").is_ok(), "extra chip");
        // A pick list draws its label without a text widget. Look for the
        // id around it and check its label below.
        assert!(ui.find(selector::id(SEPARATOR_ID)).is_ok(), "separator");
        assert!(ui.find(selector::id(ADD_VERSION_ID)).is_ok(), "add picker");
    }
    let s = &app.core.strings;
    let (_, current) = separator_choices(s, &app.core.cfg.bible_separator);
    assert_eq!(
        current.map(|c| c.label),
        Some(s.bible_separator_line.clone())
    );
    add_extra(&mut app, "en_three");
    let mut ui = Simulator::with_size(Settings::default(), size, app.view_operator());
    assert!(ui.find("THREE").is_ok());
    assert!(
        ui.find(selector::id(ADD_VERSION_ID)).is_err(),
        "no add picker with three versions"
    );
}

#[test]
fn opening_the_tab_drops_extras_that_are_not_installed() {
    let mut app = app();
    let dir = app.core.paths.bibles_dir.clone();
    std::fs::create_dir_all(&dir).expect("bibles dir");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-core/tests/fixtures/bible_mini.json"
        ),
        dir.join("en_two.json"),
    )
    .expect("copy fixture");
    app.core.cfg.bible_extra = vec!["en_gone".into(), "en_two".into()];
    let _ = app.update(Msg::Tab(Tab::Bible));
    assert_eq!(app.core.cfg.bible_extra, vec!["en_two".to_string()]);
}

/// Present John 3:16, then Genesis 1:1, and return what each showed.
fn present_both(app: &mut App) -> [(bool, Option<String>); 2] {
    let shown = |app: &mut App| {
        let _ = app.update(Msg::Bible(BibleMsg::Present));
        let stacked = first_verse(app).0;
        (stacked, app.live.present.subtitle.clone())
    };
    at_john_3_16(app);
    let john = shown(app);
    app.bible.book = 0;
    app.bible.chapter = 1;
    app.bible.selected = BTreeSet::from([1]);
    [john, shown(app)]
}

#[test]
fn an_extra_with_another_verse_split_is_left_out_of_that_chapter() {
    let mut app = app();
    let mut short = (*version("en_short")).clone();
    short.books[42].chapters[2].pop();
    add_extra_bible(&mut app, "en_short", Arc::new(short));
    assert_eq!(
        present_both(&mut app),
        [
            (false, Some("MINI".into())),
            (true, Some("MINI · SHORT".into())),
        ]
    );
}

#[test]
fn an_extra_with_fewer_books_is_left_out() {
    let mut app = app();
    let mut fewer = (*version("en_fewer")).clone();
    fewer.books.pop();
    add_extra_bible(&mut app, "en_fewer", Arc::new(fewer));
    assert_eq!(
        present_both(&mut app),
        [(false, Some("MINI".into())), (false, Some("MINI".into()))]
    );
}

#[test]
fn opening_the_tab_keeps_a_repeated_extra_once() {
    let mut app = app();
    let dir = app.core.paths.bibles_dir.clone();
    std::fs::create_dir_all(&dir).expect("bibles dir");
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/bible_mini.json"
    );
    for code in ["en_two", "en_three"] {
        std::fs::copy(fixture, dir.join(format!("{code}.json"))).expect("copy fixture");
    }
    app.core.cfg.bible_extra = vec!["en_two".into(), "en_two".into(), "en_three".into()];
    let _ = app.update(Msg::Tab(Tab::Bible));
    assert_eq!(
        app.core.cfg.bible_extra,
        vec!["en_two".to_string(), "en_three".to_string()]
    );
}

#[test]
fn a_failed_switch_keeps_the_bible_on_screen_as_main() {
    let mut app = app();
    app.bible.installed = vec!["bible_mini".into(), "en_two".into()];
    let _ = app.update(Msg::Bible(BibleMsg::Version("en_two".into())));
    let _ = app.update(Msg::Bible(BibleMsg::Loaded(
        "en_two".into(),
        Err("bad json".into()),
    )));
    assert_eq!(app.bible.version.as_deref(), Some("bible_mini"));
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("bible_mini".into())));
    assert!(app.core.cfg.bible_extra.is_empty());

    let mut empty = App::for_test();
    empty.bible.installed = vec!["en_two".into()];
    let _ = empty.update(Msg::Bible(BibleMsg::Version("en_two".into())));
    let _ = empty.update(Msg::Bible(BibleMsg::Loaded(
        "en_two".into(),
        Err("bad json".into()),
    )));
    assert_eq!(empty.bible.version, None, "no Bible on screen");
    assert_eq!(empty.bible.error.as_deref(), Some("bad json"));
}

#[test]
fn a_failed_extra_load_shows_its_error_over_the_loaded_bible() {
    let mut app = app();
    app.bible.installed.push("en_two".into());
    let _ = app.update(Msg::Bible(BibleMsg::AddVersion("en_two".into())));
    let _ = app.update(Msg::Bible(BibleMsg::ExtraLoaded(
        "en_two".into(),
        Err("bad json in en_two".into()),
    )));
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(1400.0, 900.0),
        app.view_operator(),
    );
    assert!(ui.find("bad json in en_two").is_ok());
}

fn nt() -> Arc<Bible> {
    let path = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/bible_nt.json"
    ));
    // Named like the version `nt_app` loads, as a worker names it.
    let mut b = bible::load(path).expect("fixture bible");
    b.code = "sq_x".into();
    Arc::new(b)
}

/// An app with the New Testament only fixture as the main version.
fn nt_app() -> App {
    let mut app = App::for_test();
    app.bible.bible = Some(nt());
    app.bible.version = Some("sq_x".into());
    app.bible.installed = vec!["sq_x".into()];
    let _ = app.update(Msg::Tab(Tab::Bible));
    app
}

#[test]
fn the_book_list_shows_only_books_the_version_has() {
    let mut app = nt_app();
    // Off Genesis so the verses title does not name it.
    app.bible.book = 39;
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(1400.0, 3000.0),
        app.view_operator(),
    );
    assert!(ui.find("Matthew").is_ok());
    assert!(ui.find("Genesis").is_err(), "a book with no text is hidden");
    assert!(ui.find("Revelation").is_ok());
    for gone in ["Exodus", "Psalms", "Malachi"] {
        assert!(ui.find(gone).is_err(), "{gone} is hidden");
    }
    for shown in ["Mark", "Jude"] {
        assert!(ui.find(shown).is_ok(), "{shown} shows");
    }
}

#[test]
fn loading_a_version_without_the_current_book_moves_to_its_first_book() {
    let mut app = app();
    app.bible.chapter = 2;
    app.bible.selected = BTreeSet::from([1]);
    app.bible.version = Some("sq_x".into());
    let _ = app.update(Msg::Bible(BibleMsg::Loaded("sq_x".into(), Ok(nt()))));
    assert_eq!((app.bible.book, app.bible.chapter), (39, 1));
    assert!(app.bible.selected.is_empty());
}

#[test]
fn a_reference_or_a_history_row_for_a_missing_book_shows_nothing() {
    use sda_app::state::bible::preview_slides;
    let mut app = nt_app();
    let _ = app.update(Msg::Bible(BibleMsg::Input("gen 1".into())));
    let _ = app.update(Msg::Bible(BibleMsg::Submit));
    assert!(app.bible.chapter_verses().is_empty());
    assert!(preview_slides(&app).is_empty());
    assert!(!app.live.present.is_loaded());

    app.bible.book = 39;
    app.core.verse_history.insert(
        0,
        sda_core::history::VerseHistoryEntry {
            version: "sq_x".into(),
            book: 0,
            chapter: 1,
            verses: vec![1],
            presented_at: 0,
        },
    );
    let _ = app.update(Msg::Bible(BibleMsg::OpenHistory(0)));
    assert!(preview_slides(&app).is_empty());
    let pick = app.core.strings.bible_pick_chapter.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(pick.as_str()).is_ok(), "the empty chapter state");
}

#[test]
fn a_history_row_for_a_version_without_its_book_lands_on_the_first_book() {
    let mut app = app();
    app.bible.installed = vec!["bible_mini".into(), "sq_x".into()];
    app.core.verse_history.insert(
        0,
        sda_core::history::VerseHistoryEntry {
            version: "sq_x".into(),
            book: 0,
            chapter: 1,
            verses: vec![1],
            presented_at: 0,
        },
    );
    let _ = app.update(Msg::Bible(BibleMsg::OpenHistory(0)));
    assert_eq!(app.bible.version.as_deref(), Some("sq_x"));
    let _ = app.update(Msg::Bible(BibleMsg::Loaded("sq_x".into(), Ok(nt()))));
    assert_eq!(app.bible.version.as_deref(), Some("sq_x"));
    assert_eq!((app.bible.book, app.bible.chapter), (39, 1));
    assert!(app.bible.selected.is_empty());
    let genesis = bible::verses(
        &mini(),
        &bible::Reference {
            book: 0,
            chapter: 1,
            verses: Some((1, 1)),
        },
    );
    let slides = format!("{:?}", sda_app::state::bible::preview_slides(&app));
    assert!(!slides.contains(&genesis[0].1), "no Genesis text of A");
}

#[test]
fn a_slide_shows_only_the_versions_that_have_the_passage() {
    let mut app = app();
    add_extra_bible(&mut app, "sq_x", nt());
    app.bible.book = 0;
    app.bible.chapter = 1;
    app.bible.selected = BTreeSet::from([1]);
    assert!(sda_app::state::bible::shown_extras(&app).is_empty());
    let (stacked, text) = first_verse(&app);
    assert!(!stacked);
    assert!(!text.contains('\n'), "only the main text: {text}");

    // Matthew 1 has the same shape in both, so both show.
    let mut app = nt_app();
    let mut other = (*nt()).clone();
    other.code = "sq_y".into();
    add_extra_bible(&mut app, "sq_y", Arc::new(other));
    app.bible.book = 39;
    app.bible.chapter = 1;
    app.bible.selected = BTreeSet::from([3]);
    assert_eq!(first_verse(&app), (true, "m3\nm3".to_string()));
}

#[test]
fn the_bibles_dialog_fetches_the_index_once_per_session() {
    let mut app = App::for_test();
    let dir = app.core.paths.bibles_dir.clone();
    std::fs::create_dir_all(&dir).expect("bibles dir");
    std::fs::write(dir.join("index.json"), NEW_INDEX).expect("index");
    let _ = app.update(Msg::Tab(Tab::Bible));
    assert_eq!(app.bible.index.len(), 1, "the index on disk loads");
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    assert_eq!(app.bible.busy.as_deref(), Some("index"), "fetched anyway");
    assert_eq!(app.bible.index.len(), 1, "the disk index stays meanwhile");
    let fresh = app.bible.index.clone();
    let _ = app.update(Msg::Bible(BibleMsg::IndexLoaded(Ok(fresh))));
    let _ = app.update(Msg::Bible(BibleMsg::ManageClose));
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    assert_eq!(app.bible.busy, None, "no second fetch in one session");
}

const NEW_INDEX: &str =
    r#"[{"code":"en_kjv","language":"English","name":"King James","abbreviation":"KJV"}]"#;

#[test]
fn a_failed_index_fetch_keeps_the_loaded_index_and_shows_why() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Bible));
    app.bible.index = bible::parse_index(NEW_INDEX).expect("index");
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    let _ = app.update(Msg::Bible(BibleMsg::IndexLoaded(Err("HTTP 404".into()))));
    assert_eq!(app.bible.index.len(), 1);
    assert_eq!(app.bible.error.as_deref(), Some("HTTP 404"));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("HTTP 404").is_ok());
    assert!(ui.find("King James").is_ok());
}

#[test]
fn the_title_and_footer_name_only_verses_on_the_slide() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    // Verse 2 of the fixture is empty.
    app.bible.selected = BTreeSet::from([2, 3]);
    app.live.theme.footer = true;
    let slides = sda_app::state::bible::preview_slides(&app);
    let scene =
        sda_app::state::bible::preview_scene(&app, &slides[0], (320, 180)).expect("preview scene");
    assert_eq!(text_layer(&scene).footer.as_deref(), Some("Matthew 1:3"));
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert_eq!(app.live.present.title, "Matthew 1:3");
}

#[test]
fn an_empty_chapter_shows_the_empty_state() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 2;
    let pick = app.core.strings.bible_pick_chapter.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(pick.as_str()).is_ok());
}

#[test]
fn an_installed_version_the_index_lacks_can_be_removed() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Bible));
    app.bible.index = bible::parse_index(NEW_INDEX).expect("index");
    app.bible.installed = vec!["en_old".into()];
    app.bible.manage_open = true;
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("OLD").is_ok(), "a row for en_old");
    ui.click("Remove").expect("its Remove button");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Bible(BibleMsg::Remove(c)) if c == "en_old"))
    );
    app.bible.manage_filter = "kjv".into();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("OLD").is_err(), "the filter applies to it too");
}

#[test]
fn nothing_goes_live_while_another_version_loads() {
    let mut app = app();
    at_john_3_16(&mut app);
    app.bible.version = Some("en_two".into());
    let _ = app.update(Msg::Bible(BibleMsg::Present));
    assert!(!app.live.present.is_loaded());
}

#[test]
fn an_old_index_on_disk_gives_no_error_and_the_new_one_is_fetched() {
    let mut app = App::for_test();
    let dir = app.core.paths.bibles_dir.clone();
    std::fs::create_dir_all(&dir).expect("bibles dir");
    std::fs::write(
        dir.join("index.json"),
        r#"[{"language":"English","versions":[{"name":"KJV","abbreviation":"en_kjv"}]}]"#,
    )
    .expect("old index");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-core/tests/fixtures/bible_mini.json"
        ),
        dir.join("en_old.json"),
    )
    .expect("copy fixture");
    let _ = app.update(Msg::Tab(Tab::Bible));
    assert!(app.bible.index.is_empty());
    assert_eq!(app.bible.error, None);
    assert!(app.bible.installed.contains(&"en_old".to_string()));
    // The saved version load finishes so the dialog may fetch the index.
    let _ = app.update(Msg::Bible(BibleMsg::Loaded("en_old".into(), Ok(mini()))));
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    assert_eq!(app.bible.busy.as_deref(), Some("index"));
    assert_eq!(app.bible.error, None);
    assert!(app.bible.installed.contains(&"en_old".to_string()));
    assert!(dir.join("en_old.json").exists());
}

fn m(msg: BibleMsg) -> Msg {
    Msg::Bible(msg)
}

fn live_verses(app: &App) -> Vec<u32> {
    match app.live.present.current() {
        Some(SlideContent::Verses { verses, .. }) => verses.iter().map(|(n, _)| *n).collect(),
        _ => Vec::new(),
    }
}

/// John 3 with `verses` selected and live.
fn john3_live(verses: &[u32]) -> App {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    for n in verses {
        let _ = app.update(m(BibleMsg::Press(*n)));
        let _ = app.update(m(BibleMsg::Release));
    }
    let _ = app.update(m(BibleMsg::Present));
    app
}

#[test]
fn next_on_the_last_live_verse_shows_the_following_verse_alone() {
    let mut app = john3_live(&[15, 16]);
    let last = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(last));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(app.live.present.slides.len(), last + 1);
    assert_eq!(app.live.present.index, last);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [18]);
}

#[test]
fn space_reads_on_like_next() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LiveSpace);
    assert_eq!(live_verses(&app), [17]);
}

#[test]
fn next_stops_at_the_last_verse_of_the_book() {
    let mut app = john3_live(&[18]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present, before);
}

#[test]
fn prev_on_the_first_live_verse_shows_the_verse_before() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slides.len(), 2);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [16]);
}

#[test]
fn a_selection_with_a_gap_reads_on_from_its_ends() {
    let mut app = john3_live(&[14, 16]);
    let own: Vec<SlideContent> = app.live.present.slides.clone();
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [13]);
    let last = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(last));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    let n = app.live.present.slides.len();
    assert_eq!(&app.live.present.slides[1..n - 1], &own[..]);
}

#[test]
fn the_title_names_the_verse_on_screen_once_reading_on() {
    let mut app = john3_live(&[16]);
    let first = app.live.present.title.clone();
    let _ = app.update(Msg::LiveNext);
    assert_ne!(app.live.present.title, first);
    assert!(app.live.present.title.ends_with("17"));
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.title, first);
}

#[test]
fn reading_on_crosses_an_empty_verse_and_an_empty_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(1)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [3]);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [1]);
    assert_eq!(app.live.reading.as_ref().unwrap().chapters.last(), Some(&3));
    assert!(app.live.present.title.contains("3"));
    let len = app.live.present.slides.len();
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.slides.len(), len);
}

#[test]
fn reading_on_keeps_blank_and_writes_no_history() {
    let mut app = john3_live(&[16]);
    let rows = app.core.verse_history.len();
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(Msg::LiveNext);
    assert!(app.live.present.blank);
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(app.core.verse_history.len(), rows);
}

#[test]
fn a_version_switch_on_the_tab_does_not_change_what_is_read_next() {
    let mut app = john3_live(&[16]);
    app.bible.bible = Some(nt());
    app.bible.version = Some("sq_x".into());
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
}

#[test]
fn a_hymn_does_not_read_on() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    assert!(app.live.present.is_loaded());
    let n = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(n));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.slides.len(), n);
    assert!(app.live.reading.is_none());
}

#[test]
fn a_step_into_a_chapter_an_extra_lacks_drops_the_extra() {
    let mut app = nt_app();
    let mut other = (*nt()).clone();
    other.code = "sq_y".into();
    // Matthew 3 of the extra splits its verses another way.
    other.books[39].chapters[2].push("m3 2".into());
    add_extra_bible(&mut app, "sq_y", Arc::new(other));
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    assert_eq!(app.live.present.subtitle.as_deref(), Some("X · Y"));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [1]);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Verses { stacked: false, .. })
    ));
    assert_eq!(app.live.present.subtitle.as_deref(), Some("X"));
}

fn app_with_a_live_hymn() -> App {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    app
}

#[test]
fn the_pane_knows_the_live_verses_of_the_shown_chapter() {
    let mut app = john3_live(&[15, 16]);
    assert!(pane::chapter_is_live(&app));
    assert_eq!(pane::live_verses(&app), live_verses(&app));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(pane::live_verses(&app), live_verses(&app));
    app.bible.chapter = 2;
    assert!(!pane::chapter_is_live(&app));
    assert!(pane::live_verses(&app).is_empty());
}

#[test]
fn nothing_is_marked_for_a_hymn_or_another_version() {
    let mut app = john3_live(&[16]);
    app.bible.bible = Some(nt());
    assert!(!pane::chapter_is_live(&app));
    let mut app = app_with_a_live_hymn();
    app.bible.book = 42;
    app.bible.chapter = 3;
    assert!(!pane::chapter_is_live(&app));
}

#[test]
fn the_pane_follows_the_reading_into_the_next_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.bible.chapter, 3);
    assert!(app.bible.selected.is_empty());
    assert_eq!(pane::live_verses(&app), [1]);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.bible.chapter, 1);
}

#[test]
fn the_pane_stays_when_the_operator_looks_at_another_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    app.bible.book = 40;
    app.bible.chapter = 1;
    let _ = app.update(Msg::LiveNext);
    assert_eq!((app.bible.book, app.bible.chapter), (40, 1));
}

#[test]
fn a_verse_can_be_selected_and_live_at_once() {
    let app = john3_live(&[16]);
    assert_eq!(pane::live_verses(&app), live_verses(&app));
    assert_eq!(pane::live_verses(&app), [16]);
    assert!(app.bible.selected.contains(&16));
}

#[test]
fn the_mark_comes_back_after_a_look_at_another_book() {
    let mut app = john3_live(&[16]);
    let _ = app.update(m(BibleMsg::Book(0)));
    assert!(!pane::chapter_is_live(&app));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.bible.book, 0);
    let _ = app.update(m(BibleMsg::Book(42)));
    let _ = app.update(m(BibleMsg::Chapter(3)));
    assert!(pane::chapter_is_live(&app));
    assert_eq!(pane::live_verses(&app), [17]);
}

fn click(app: &mut App, n: u32) {
    let _ = app.update(m(BibleMsg::Press(n)));
    let _ = app.update(m(BibleMsg::Release));
}

/// The number of verses on a verses slide.
fn count_verses(s: &SlideContent) -> usize {
    match s {
        SlideContent::Verses { verses, .. } => verses.len(),
        _ => 0,
    }
}

#[test]
fn a_click_on_a_verse_of_the_live_chapter_puts_it_live() {
    let mut app = john3_live(&[16]);
    let rows = app.core.verse_history.len();
    click(&mut app, 5);
    assert_eq!(live_verses(&app), [5]);
    assert_eq!(app.live.present.slides.len(), 1);
    assert!(app.live.present.title.ends_with("5"));
    assert_eq!(app.bible.selected.iter().copied().collect::<Vec<_>>(), [5]);
    assert_eq!(app.bible.anchor, Some(5));
    assert_eq!(app.core.verse_history.len(), rows);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [6]);
}

#[test]
fn a_click_selects_while_nothing_of_the_chapter_is_live() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    click(&mut app, 5);
    assert!(app.bible.selected.contains(&5));
    assert!(!app.live.present.is_loaded());
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    app.bible.book = 0;
    app.bible.chapter = 1;
    click(&mut app, 1);
    assert!(app.bible.selected.contains(&1));
    assert_eq!(app.live.present, before);
}

#[test]
fn a_drag_in_the_live_chapter_selects_a_range_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Enter(5)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
    for n in [3, 4, 5, 16] {
        assert!(app.bible.selected.contains(&n), "{n}");
    }
    let _ = app.update(m(BibleMsg::Present));
    assert_eq!(
        app.live
            .present
            .slides
            .iter()
            .map(count_verses)
            .sum::<usize>(),
        4
    );
}

#[test]
fn a_command_click_in_the_live_chapter_selects_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Modifiers(Modifiers::COMMAND));
    click(&mut app, 5);
    assert_eq!(app.live.present, before);
    assert!(app.bible.selected.contains(&5));
    click(&mut app, 5);
    assert!(!app.bible.selected.contains(&5));
    assert_eq!(app.live.present, before);
}

#[test]
fn the_verses_pane_says_when_a_click_shows_the_verse() {
    let mut app = john3_live(&[16]);
    let key = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    let hint = app.core.strings.bible_live_hint_fmt.replace("{}", key);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(hint.as_str()).is_ok());
    }
    app.bible.chapter = 2;
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_err());
}

#[test]
fn a_shift_click_in_the_live_chapter_extends_the_selection_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Modifiers(Modifiers::SHIFT));
    click(&mut app, 18);
    assert_eq!(app.live.present, before);
    assert!(app.bible.selected.contains(&17));
}

#[test]
fn a_click_on_the_verse_that_is_alone_on_screen_does_nothing() {
    let mut app = john3_live(&[16]);
    app.live.started = None;
    click(&mut app, 16);
    assert!(app.live.started.is_none());
    assert_eq!(live_verses(&app), [16]);
}

#[test]
fn a_press_released_with_no_other_verse_entered_is_a_click() {
    let mut app = john3_live(&[16]);
    let _ = app.update(m(BibleMsg::Press(7)));
    let _ = app.update(m(BibleMsg::Enter(7)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(live_verses(&app), [7]);
}

#[test]
fn a_click_in_the_live_chapter_while_another_version_loads_presents_nothing() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    app.bible.version = Some("en_kjv".into());
    click(&mut app, 5);
    assert_eq!(app.live.present, before);
}

#[test]
fn escape_after_a_click_that_presented_clears_the_selection_and_keeps_the_verse_live() {
    let mut app = john3_live(&[16]);
    click(&mut app, 5);
    let _ = app.update(Msg::Clear);
    assert!(app.bible.selected.is_empty());
    assert_eq!(live_verses(&app), [5]);
}

#[test]
fn a_click_under_the_blank_changes_the_verse_and_keeps_the_blank() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LiveBlank);
    click(&mut app, 5);
    assert_eq!(live_verses(&app), [5]);
    assert!(app.live.present.blank);
}

/// John 3:16 live, a press on verse 5, then `between`, then the release.
/// The release must not show the verse.
fn press_then_release_after(between: impl FnOnce(&mut App)) -> App {
    let mut app = john3_live(&[16]);
    let _ = app.update(m(BibleMsg::Press(5)));
    between(&mut app);
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
    assert_eq!(app.bible.pressed, None);
    app
}

#[test]
fn escape_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let _ = app.update(Msg::Clear);
    });
}

#[test]
fn a_tab_change_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let _ = app.update(Msg::Tab(Tab::Hymns));
    });
}

#[test]
fn a_trip_to_the_program_tab_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let _ = app.update(Msg::Tab(Tab::Program));
        let _ = app.update(Msg::Tab(Tab::Bible));
    });
}

#[test]
fn a_chapter_change_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let _ = app.update(m(BibleMsg::Chapter(2)));
        let _ = app.update(m(BibleMsg::Chapter(3)));
    });
}

#[test]
fn a_book_change_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let _ = app.update(m(BibleMsg::Book(0)));
        let _ = app.update(m(BibleMsg::Book(42)));
        let _ = app.update(m(BibleMsg::Chapter(3)));
    });
}

#[test]
fn a_stop_during_a_press_drops_it() {
    // Enter puts the selection back live, so the chapter is live again at the release.
    press_then_release_after(|app| {
        let _ = app.update(Msg::LiveStop);
        let _ = app.update(m(BibleMsg::Present));
        assert!(pane::chapter_is_live(app));
    });
}

#[test]
fn a_release_on_another_tab_never_shows_the_pressed_verse() {
    // Set the tab directly so only the release guard stands between the press and the hall.
    press_then_release_after(|app| app.tab = Tab::Hymns);
}

#[test]
fn a_press_on_a_verse_the_chapter_lacks_changes_nothing() {
    let mut app = john3_live(&[16]);
    let selected = app.bible.selected.clone();
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Press(999)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
    assert_eq!(app.bible.selected, selected);
}

#[test]
fn new_live_slides_during_a_press_drop_it() {
    press_then_release_after(|app| {
        let (slides, index) = (app.live.present.slides.clone(), app.live.present.index);
        app.live.replace_slides(slides, index);
        // replace_slides drops the reading. Put it back so only the press check stands.
        app.live.read(mini(), 42, 3);
        assert!(pane::chapter_is_live(app));
    });
}

#[test]
fn a_new_live_theme_during_a_press_drops_it() {
    press_then_release_after(|app| {
        let theme = app.live.theme.clone();
        app.live.set_theme(theme);
    });
}

/// The top of the verses list, where the first row sits.
fn first_row_y(app: &App, width: f32) -> f32 {
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(width, 900.0),
        app.view_operator(),
    );
    ui.find(selector::id(app.bible.scroll.clone()))
        .expect("verses list")
        .bounds()
        .y
}

#[test]
fn the_verse_rows_stay_put_when_the_chapter_goes_live() {
    let mut app = app();
    add_extra(&mut app, "en_two");
    add_extra(&mut app, "en_three");
    app.bible.book = 42;
    app.bible.chapter = 3;
    let widths: Vec<f32> = (0..=40).map(|i| 700.0 + 20.0 * i as f32).collect();
    let before: Vec<f32> = widths.iter().map(|w| first_row_y(&app, *w)).collect();
    let _ = app.update(m(BibleMsg::Present));
    assert!(pane::chapter_is_live(&app));
    let after: Vec<f32> = widths.iter().map(|w| first_row_y(&app, *w)).collect();
    for ((w, b), a) in widths.iter().zip(&before).zip(&after) {
        assert_eq!(b, a, "first row moved at width {w}");
    }
    let _ = app.update(Msg::LiveBlank);
    let blank: Vec<f32> = widths.iter().map(|w| first_row_y(&app, *w)).collect();
    assert_eq!(before, blank);
}

#[test]
fn a_press_that_slides_off_its_verse_presents_nothing() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Press(5)));
    let _ = app.update(m(BibleMsg::Exit(5)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
}

#[test]
fn a_press_that_slides_off_and_back_stays_canceled() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Press(5)));
    let _ = app.update(m(BibleMsg::Exit(5)));
    let _ = app.update(m(BibleMsg::Enter(5)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
}

use sda_app::view::bible::{PREVIEW_LIVE_ID, PREVIEW_NEXT_ID};

/// The Preview card shows the live tag.
fn preview_is_live(app: &App) -> bool {
    let mut ui = Simulator::new(app.view_operator());
    ui.find(selector::id(PREVIEW_LIVE_ID)).is_ok()
}

/// John 3:16-18 live on three slides, one verse each.
fn john3_three_slides() -> App {
    let mut app = app();
    app.live.theme.verses.min_size = 60.0;
    app.live.theme.text.margin = Prop::Set(0.45);
    app.bible.book = 42;
    app.bible.chapter = 3;
    app.bible.selected = BTreeSet::from([16, 17, 18]);
    let _ = app.update(m(BibleMsg::Present));
    assert_eq!(app.live.present.slides.len(), 3);
    app
}

#[test]
fn the_preview_shows_the_live_slide_after_next() {
    let mut app = john3_three_slides();
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert!(pane::follows_live(&app));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(PREVIEW_LIVE_ID)).is_ok());
    assert!(ui.find("live slide 2 of 3").is_ok());
    // The Live strip reads 2 / 3 too, so only the pager could read 1 / 3.
    assert!(
        ui.find("1 / 3").is_err(),
        "pager reads the preview position"
    );
}

#[test]
fn a_command_click_stops_following_and_clear_follows_again() {
    let mut app = john3_live(&[16]);
    assert!(preview_is_live(&app));
    let _ = app.update(Msg::Modifiers(Modifiers::COMMAND));
    click(&mut app, 5);
    let _ = app.update(Msg::Modifiers(Modifiers::empty()));
    assert!(!pane::follows_live(&app));
    assert!(!preview_is_live(&app));
    let _ = app.update(m(BibleMsg::ClearSelection));
    assert!(pane::follows_live(&app));
    assert!(preview_is_live(&app));
}

#[test]
fn removing_a_presented_verse_from_the_selection_stops_following() {
    let mut app = john3_live(&[16, 17, 18]);
    assert!(preview_is_live(&app));
    let _ = app.update(Msg::Modifiers(Modifiers::COMMAND));
    click(&mut app, 17);
    assert_eq!(app.bible.selected, BTreeSet::from([16, 18]));
    assert!(!pane::follows_live(&app));
    assert!(!preview_is_live(&app));
}

#[test]
fn reading_on_keeps_following_and_a_new_chapter_forgets_the_picked_verses() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert!(pane::follows_live(&app));

    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    click(&mut app, 3);
    let _ = app.update(m(BibleMsg::Present));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.bible.chapter, 3);
    assert!(pane::follows_live(&app));
    assert!(preview_is_live(&app));
    let _ = app.update(Msg::Modifiers(Modifiers::COMMAND));
    click(&mut app, 3);
    assert_eq!(app.bible.selected, BTreeSet::from([3]));
    assert!(!pane::follows_live(&app));
}

#[test]
fn the_preview_next_chevron_moves_the_live_slide() {
    let mut app = john3_three_slides();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(PREVIEW_NEXT_ID))
        .expect("next chevron");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Msg::LiveNext)));
    for msg in msgs {
        let _ = app.update(msg);
    }
    assert_eq!(app.live.present.index, 1);
}

#[test]
fn a_plain_press_in_the_live_chapter_keeps_following() {
    let mut app = john3_live(&[16]);
    let _ = app.update(m(BibleMsg::Press(5)));
    assert!(pane::follows_live(&app));
    assert!(preview_is_live(&app));
}
