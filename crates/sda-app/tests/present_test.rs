use iced_test::{Simulator, selector};
use sda_app::msg::PresentMsg;
use sda_app::{App, Msg};
use sda_core::resolve::SlideContent;
use std::sync::Arc;

fn app() -> App {
    App::for_test()
}

fn messages(ui: Simulator<'_, Msg>) -> Vec<Msg> {
    ui.into_messages().collect()
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn typing_filters_and_selects_first() {
    let mut app = app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(iced::widget::Id::new(
        sda_app::state::present::SEARCH_ID,
    )))
    .unwrap();
    ui.typewrite("664");
    let msgs = messages(ui);
    drain(&mut app, msgs);
    assert_eq!(app.present.hits.len(), 1);
    assert_eq!(app.present.selected, Some(0));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("664b").is_ok());
}

#[test]
fn enter_goes_live_and_strip_shows_title() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    assert!(app.live.present.is_loaded());
    assert_eq!(app.live.present.index, 0);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("150").is_ok());
    assert_eq!(app.core.history[0].number.as_deref(), Some("150"));
}

#[test]
fn clicking_a_row_selects_it() {
    let mut app = app();
    let _ = app.update(Msg::Search(String::new()));
    assert_eq!(app.present.selected, Some(0));
    let mut ui = Simulator::new(app.view_operator());
    ui.click("356").unwrap();
    let msgs = messages(ui);
    drain(&mut app, msgs);
    let idx = app.present.hits[app.present.selected.unwrap()];
    let hymn = app.core.searcher.as_ref().unwrap().entry(idx).unwrap();
    assert_eq!(hymn.number.as_deref(), Some("356"));
}

#[test]
fn go_live_at_starts_on_that_slide_with_a_prefixed_title() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    let _ = app.update(Msg::GoLiveAt(app.present.preview_slide));
    assert_eq!(app.live.present.index, 1);
    assert!(app.live.present.title.starts_with("150 "));
    assert!(matches!(
        app.live.present.slides[0],
        SlideContent::Styled(_)
    ));
}

#[test]
fn as_is_toggle_saves_the_override_and_rendered_swaps_live_slides() {
    use sda_app::msg::SettingsMsg;
    use sda_core::asis::Converter;
    let mut app = app();
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(
        Converter::LibreOffice("/nonexistent/soffice".into()),
    ))));
    let _ = app.update(Msg::Search("150".into()));
    let path = {
        let idx = app.present.hits[0];
        app.core
            .searcher
            .as_ref()
            .unwrap()
            .entry(idx)
            .unwrap()
            .path
            .clone()
    };
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    assert_eq!(app.core.overrides.as_is.get(&path), Some(&true));
    assert!(app.present.as_is_busy);
    let saved: sda_core::overrides::Overrides =
        sda_core::store::json_load(&app.core.paths.overrides);
    assert_eq!(saved.as_is.get(&path), Some(&true));

    let _ = app.update(Msg::GoLive);
    let png = app.core.paths.asis_cache.join("1.png");
    let img = Arc::new(image::RgbaImage::new(4, 4));
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Ok((
        path.clone(),
        vec![(png.clone(), img)],
    )))));
    assert!(!app.present.as_is_busy);
    assert_eq!(
        app.live.present.slides,
        vec![SlideContent::Bitmap(png.clone())]
    );
    assert!(app.live.bitmaps.contains_key(&png));

    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(false)));
    assert_eq!(app.core.overrides.as_is.get(&path), None);
}

#[test]
fn second_toggle_while_busy_does_not_restart() {
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    assert!(app.present.as_is_busy);
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    assert!(app.present.as_is_busy);
}

#[test]
fn rendered_after_toggle_off_leaves_live_styled() {
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    let path = selected_path(&app);
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(false)));
    let png = app.core.paths.asis_cache.join("1.png");
    let img = Arc::new(image::RgbaImage::new(4, 4));
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Ok((
        path,
        vec![(png.clone(), img)],
    )))));
    assert!(app.live.bitmaps.contains_key(&png));
    assert!(matches!(
        app.live.present.slides[0],
        SlideContent::Styled(_)
    ));
}

#[test]
fn rendered_error_clears_busy_and_leaves_live_alone() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    app.present.as_is_busy = true;
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Err("boom".into()))));
    assert!(!app.present.as_is_busy);
    assert!(matches!(
        app.live.present.slides[0],
        SlideContent::Styled(_)
    ));
}

#[test]
fn rendered_error_shows_under_the_toggle_until_the_next_toggle() {
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    app.present.as_is_busy = true;
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Err("boom".into()))));
    assert_eq!(app.present.as_is_error.as_deref(), Some("boom"));
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("boom").is_ok());
    }

    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(false)));
    assert_eq!(app.present.as_is_error, None);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("boom").is_err());
}

#[test]
fn go_live_with_a_cold_cache_goes_styled_and_queues_a_load() {
    use sda_app::state::present::ASIS_SIZE;
    use sda_core::asis;
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    let (path, mtime) = {
        let idx = app.present.hits[0];
        let h = app.core.searcher.as_ref().unwrap().entry(idx).unwrap();
        (h.path.clone(), h.mtime)
    };
    let dir = asis::cache_dir_for(&app.core.paths.asis_cache, &path, mtime, ASIS_SIZE);
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbaImage::new(4, 4).save(dir.join("1.png")).unwrap();
    std::fs::write(dir.join(".done"), "").unwrap();
    app.core.overrides.as_is.insert(path.clone(), true);

    let _ = app.update(Msg::GoLive);
    assert!(app.present.as_is_busy);
    assert!(
        !app.present.has_pending_load(),
        "update starts the queued load right away"
    );
    assert!(matches!(
        app.live.present.slides[0],
        SlideContent::Styled(_)
    ));
}

fn app_with_converter() -> App {
    use sda_app::msg::SettingsMsg;
    use sda_core::asis::Converter;
    let mut app = app();
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(
        Converter::LibreOffice("/nonexistent/soffice".into()),
    ))));
    app
}

fn selected_path(app: &App) -> std::path::PathBuf {
    let idx = app.present.hits[app.present.selected.unwrap()];
    app.core
        .searcher
        .as_ref()
        .unwrap()
        .entry(idx)
        .unwrap()
        .path
        .clone()
}

#[test]
fn going_live_with_another_hymn_drops_the_old_bitmaps() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let png = app.core.paths.asis_cache.join("old.png");
    app.live
        .bitmaps
        .insert(png.clone(), Arc::new(image::RgbaImage::new(4, 4)));
    app.live.present.slides = vec![SlideContent::Bitmap(png.clone())];
    assert_eq!(app.live.bitmaps.len(), 1);

    let _ = app.update(Msg::Search("001".into()));
    let _ = app.update(Msg::GoLive);
    assert!(!app.live.bitmaps.contains_key(&png));
    assert!(app.live.bitmaps.is_empty());
}

#[test]
fn stale_reindex_result_is_dropped() {
    use sda_app::msg::Handoff;
    use sda_core::search::Searcher;
    let mut app = app();
    let first = app.core.next_index_gen();
    let second = app.core.next_index_gen();
    assert!(first < second);

    let newer = Handoff::new(Searcher::new(Vec::new()));
    let _ = app.update(Msg::Reindexed(second, Ok(newer)));
    assert_eq!(app.core.searcher.as_ref().unwrap().len(), 0);

    let fixtures = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures"
    ));
    let hymns = sda_core::index::refresh_index(fixtures, "test", &[]);
    let older = Handoff::new(Searcher::new(hymns));
    let _ = app.update(Msg::Reindexed(first, Ok(older.clone())));
    assert_eq!(
        app.core.searcher.as_ref().unwrap().len(),
        0,
        "the older result that arrived last is ignored"
    );
    assert!(older.take().is_some(), "the stale handoff was not consumed");

    let _ = app.update(Msg::Synced(first, Err("late failure".into())));
    assert!(!app.status.library_error, "a stale sync error is ignored");
}

#[test]
fn relative_time_buckets() {
    use sda_app::state::present::relative_time;
    use sda_core::i18n::{Language, Strings};
    let s = Strings::for_language(Language::En);
    let now = 1_000_000;
    assert_eq!(relative_time(&s, now - 10, now), "Just now");
    assert_eq!(relative_time(&s, now - 5 * 60, now), "5 min ago");
    assert_eq!(relative_time(&s, now - 3 * 3600, now), "3 h ago");
    assert_eq!(relative_time(&s, now - 30 * 3600, now), "Yesterday");
    assert!(
        relative_time(&s, now - 10 * 86400, now).contains('-'),
        "older is a date"
    );
}

#[test]
fn history_card_lists_and_opens_hymns() {
    let mut app = app();
    let _ = app.update(Msg::Search("1".into()));
    let _ = app.update(Msg::GoLive);
    assert!(!app.core.history.is_empty());
    let path = app.core.history[0].path.clone();
    let _ = app.update(Msg::Search("@@@@@@".into()));
    assert!(app.present.hits.is_empty());
    let mut ui = Simulator::new(app.view_operator());
    // Section labels render uppercased and the selector matches exactly.
    assert!(ui.find("HISTORY").is_ok());
    assert!(ui.find("NOTES").is_err());
    assert!(ui.find("RECENT").is_err());
    drop(ui);
    let _ = app.update(Msg::Present(PresentMsg::OpenHistory(path.clone())));
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).expect("selected");
    assert_eq!(hymn.path, path);
}

/// History written by an older version names files that moved. Installing
/// an index points those rows at the hymn with the same number and title,
/// saves them, and the row opens the hymn.
#[test]
fn a_history_row_with_a_moved_file_is_relinked_when_the_index_arrives() {
    use sda_app::msg::Handoff;
    use sda_core::search::Searcher;
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let real = app.core.history[0].path.clone();
    app.core.history[0].path = "/old/hymns/100-199/150.pptx".into();
    app.core.history.push(sda_core::history::HistoryEntry {
        path: "/old/hymns/1-99/001.pptx".into(),
        number: Some("1".into()),
        title: "Not in the index".into(),
        opened_at: 0,
    });
    let before = std::fs::read_to_string(&app.core.paths.history).ok();

    let fixtures = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures"
    ));
    let hymns = sda_core::index::refresh_index(fixtures, "test", &[]);
    let generation = app.core.next_index_gen();
    let _ = app.update(Msg::Reindexed(generation, Ok(Handoff::new(Searcher::new(hymns)))));

    assert_eq!(app.core.history[0].path, real, "same number and title");
    assert_eq!(
        app.core.history[1].path.to_str(),
        Some("/old/hymns/1-99/001.pptx"),
        "no hymn with that title, the row stays as it was"
    );
    let after = std::fs::read_to_string(&app.core.paths.history).unwrap();
    assert_ne!(before.as_deref(), Some(after.as_str()), "saved");
    assert!(after.contains("150.pptx") && !after.contains("100-199"));

    let _ = app.update(Msg::Search("@@@@@@".into()));
    let _ = app.update(Msg::Present(PresentMsg::OpenHistory(real.clone())));
    assert_eq!(sda_app::state::present::selected_hymn(&app).unwrap().1.path, real);
}

/// An app whose library is one text hymn in a temp folder, with a
/// converter detected.
fn text_app() -> (tempfile::TempDir, App) {
    use sda_app::msg::SettingsMsg;
    use sda_core::asis::Converter;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("700.txt"),
        "Title: Har\n\n[Verse 1]\nHar mare\n\n[Chorus]\nSlavă\n",
    )
    .unwrap();
    let mut app = app();
    let hymns = sda_core::index::refresh_index(dir.path(), "test", &[]);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(
        Converter::LibreOffice("/nonexistent/soffice".into()),
    ))));
    let _ = app.update(Msg::Search("700".into()));
    (dir, app)
}

#[test]
fn text_hymn_shows_labels_goes_live_and_has_no_original_toggle() {
    let (_dir, mut app) = text_app();
    assert_eq!(app.present.hits.len(), 1);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("2 Verse 1").is_ok());
    assert!(ui.find("3 Chorus").is_ok());
    drop(ui);
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).unwrap();
    assert!(!sda_app::state::present::as_is_available(&app, hymn));
    let _ = app.update(Msg::GoLive);
    assert!(app.live.present.is_loaded());
    assert_eq!(app.live.present.slides.len(), 3);
}

#[test]
fn pptx_hymn_keeps_the_original_toggle() {
    use sda_app::msg::SettingsMsg;
    use sda_core::asis::Converter;
    let mut app = app();
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(
        Converter::LibreOffice("/nonexistent/soffice".into()),
    ))));
    let _ = app.update(Msg::Search("150".into()));
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).unwrap();
    assert!(sda_app::state::present::as_is_available(&app, hymn));
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(None)));
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).unwrap();
    assert!(!sda_app::state::present::as_is_available(&app, hymn));
}

#[test]
fn as_is_cannot_be_turned_on_for_a_text_hymn() {
    let (_dir, mut app) = text_app();
    let path = sda_app::state::present::selected_hymn(&app)
        .unwrap()
        .1
        .path
        .clone();
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    assert_eq!(app.core.overrides.as_is.get(&path), None);
    assert!(!app.present.as_is_busy);
}

/// The number of the fixture hymn with the most slides, at least three.
fn long_hymn(app: &App) -> String {
    let s = app.core.searcher.as_ref().unwrap();
    let h = (0..s.len())
        .filter_map(|i| s.entry(i))
        .max_by_key(|h| h.slides.len())
        .unwrap();
    assert!(h.slides.len() >= 3, "a fixture hymn has three slides or more");
    h.number.clone().unwrap()
}

#[test]
fn the_preview_follows_the_live_slide_of_the_selected_hymn() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::LiveJump(3));
    assert_eq!(app.present.preview_slide, 2);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.present.preview_slide, 1);
}

#[test]
fn a_live_move_leaves_the_preview_of_another_hymn_alone() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Search("356".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 2);
    assert_eq!(app.present.preview_slide, 1);
}

#[test]
fn selecting_the_live_hymn_lands_on_its_live_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveJump(3));
    let _ = app.update(Msg::Search("356".into()));
    assert_eq!(app.present.preview_slide, 0);
    let _ = app.update(Msg::Search(long_hymn(&app)));
    assert_eq!(app.present.preview_slide, 2);
}

#[test]
fn a_hymn_with_another_live_slide_count_is_not_live_on_the_tab() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let mut slides = app.live.present.slides.clone();
    slides.extend(slides.clone());
    let last = slides.len();
    let index = app.live.present.index;
    app.live.replace_slides(slides, index);
    let _ = app.update(Msg::LiveJump(last));
    assert_eq!(app.live.present.index, last - 1);
    assert_eq!(app.present.preview_slide, 0);
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.live.present.index, last - 1);
    let _ = Simulator::new(app.view_operator());
}

#[test]
fn a_click_on_a_slide_of_the_live_hymn_moves_the_projector() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::PreviewSlide(2));
    assert_eq!(app.live.present.index, 2);
    assert_eq!(app.present.preview_slide, 2);
}

#[test]
fn a_click_on_a_slide_of_a_hymn_that_is_not_live_only_previews() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Search("356".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.present.preview_slide, 1);
    assert_eq!(app.live.present, before);
}

#[test]
fn a_click_on_a_slide_with_nothing_live_only_previews() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.present.preview_slide, 1);
    assert!(!app.live.present.is_loaded());
}

#[test]
fn enter_on_the_live_hymn_keeps_its_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search(long_hymn(&app)));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveJump(3));
    app.live.started = None;
    let _ = app.update(Msg::GoLive);
    assert_eq!(app.live.present.index, 2);
    assert!(app.live.started.is_none(), "no transition runs again");
    let _ = app.update(Msg::GoLiveAt(0));
    assert_eq!(app.live.present.index, 0, "another slide still goes live");
}

/// Whether the operator window shows `label`.
fn shows(app: &App, label: &str) -> bool {
    Simulator::new(app.view_operator()).find(label).is_ok()
}

#[test]
fn the_hymns_tab_says_when_a_click_shows_the_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let hint = app.core.strings.hymn_live_hint.clone();
    assert!(!shows(&app, &hint), "no hint before the hymn is live");
    let _ = app.update(Msg::GoLive);
    assert!(shows(&app, &hint));
    let _ = app.update(Msg::Search("356".into()));
    assert!(!shows(&app, &hint), "no hint on another hymn");
}

/// The y of the thumbnail strip on the Hymns tab.
fn thumbs_top(app: &App) -> f32 {
    let mut ui = Simulator::new(app.view_operator());
    ui.find(selector::id(sda_app::view::present::THUMBS_ID))
        .expect("the thumbnail strip")
        .bounds()
        .y
}

#[test]
fn the_preview_head_keeps_its_height_when_the_hymn_goes_live() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let before = thumbs_top(&app);
    let _ = app.update(Msg::GoLive);
    assert_eq!(thumbs_top(&app), before);
}

#[test]
fn go_live_on_the_blanked_live_hymn_shows_the_slide_again() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(Msg::GoLive);
    assert!(!app.live.present.blank);
}

#[test]
fn go_live_at_the_live_slide_of_a_blanked_hymn_shows_it_again() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(Msg::GoLiveAt(app.live.present.index));
    assert!(!app.live.present.blank);
}

#[test]
fn turning_original_off_on_the_live_hymn_restyles_the_projector() {
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    let path = selected_path(&app);
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    let pngs: Vec<_> = (1..=app.live.present.slides.len())
        .map(|i| app.core.paths.asis_cache.join(format!("{i}.png")))
        .collect();
    let bitmaps = pngs
        .iter()
        .map(|p| (p.clone(), Arc::new(image::RgbaImage::new(4, 4))))
        .collect();
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Ok((path, bitmaps)))));
    assert!(
        matches!(app.live.present.slides[1], SlideContent::Bitmap(_)),
        "the render swaps the live slides with no Go Live"
    );
    app.live.started = None;
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(false)));
    assert!(
        app.live
            .present
            .slides
            .iter()
            .all(|s| matches!(s, SlideContent::Styled(_)))
    );
    assert_eq!(app.live.present.index, 1);
    assert!(app.live.started.is_none(), "no transition on the hall screen");
}

#[test]
fn turning_original_on_with_decoded_pages_reaches_the_projector_at_once() {
    use sda_app::state::present::ASIS_SIZE;
    use sda_core::asis;
    let mut app = app_with_converter();
    let _ = app.update(Msg::Search("150".into()));
    let (path, mtime) = {
        let h = sda_app::state::present::selected_hymn(&app).unwrap().1;
        (h.path.clone(), h.mtime)
    };
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveNext);
    let dir = asis::cache_dir_for(&app.core.paths.asis_cache, &path, mtime, ASIS_SIZE);
    std::fs::create_dir_all(&dir).unwrap();
    for i in 1..=app.live.present.slides.len() {
        let png = dir.join(format!("{i}.png"));
        image::RgbaImage::new(4, 4).save(&png).unwrap();
        app.live
            .bitmaps
            .insert(png, Arc::new(image::RgbaImage::new(4, 4)));
    }
    std::fs::write(dir.join(".done"), "").unwrap();
    app.live.started = None;
    let _ = app.update(Msg::Present(PresentMsg::AsIsToggle(true)));
    assert!(
        app.live
            .present
            .slides
            .iter()
            .all(|s| matches!(s, SlideContent::Bitmap(_)))
    );
    assert_eq!(app.live.present.index, 1);
    assert!(app.live.started.is_none(), "no transition on the hall screen");
}
