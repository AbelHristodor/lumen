use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::msg::{HymnalsMsg, Tab};
use sda_app::view::hymnals::{FILTER_ID, MANAGE_ID, PICKER_ID, filtered};
use sda_app::{App, Msg};
use sda_core::hymnal::HymnalInfo;
use sda_core::library::Library;
use sda_core::search::Searcher;
use std::fs;
use std::path::{Path, PathBuf};

fn song(dir: &Path, number: &str, title: &str, line: &str) {
    let text = format!("Title: {title}\nNumber: {number}\n\n[Verse 1]\n{line}\n");
    fs::write(dir.join(format!("{number}.txt")), text).unwrap();
}

fn hymnal(dir: &Path, code: &str, name: &str, abbreviation: &str) -> Library {
    Library {
        name: name.into(),
        path: dir.join(code).to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some(code.into()),
        language: Some("Română".into()),
        abbreviation: Some(abbreviation.into()),
    }
}

/// Index the libraries of the config the way the worker does, with no
/// cache, and run the search again.
fn reindex(app: &mut App) {
    let hymns = sda_core::refresh::index_with_cache(&app.core.cfg, true, None);
    app.core.searcher = Some(Searcher::new(hymns));
    let query = app.present.query.clone();
    let _ = app.update(Msg::Search(query));
}

/// An app with the downloaded hymnal `Imnuri` and the user folder
/// `Tineret`. Each holds a hymn 1 and a hymn 2.
fn two_libraries() -> (tempfile::TempDir, App) {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App::for_test();
    let hymnals = tmp.path().join("hymnals");
    app.core.paths.hymnals_dir = hymnals.clone();
    let folder = tmp.path().join("Tineret");
    fs::create_dir_all(hymnals.join("ro_ic")).unwrap();
    fs::create_dir_all(&folder).unwrap();
    song(&hymnals.join("ro_ic"), "1", "Alfa", "unu");
    song(&hymnals.join("ro_ic"), "2", "Gama", "doi");
    song(&folder, "1", "Beta", "one");
    song(&folder, "2", "Delta", "two");
    app.core.cfg.libraries = vec![
        hymnal(&hymnals, "ro_ic", "Imnuri", "IC"),
        Library {
            name: "Tineret".into(),
            path: folder.to_string_lossy().to_string(),
            enabled: true,
            ..Library::default()
        },
    ];
    reindex(&mut app);
    (tmp, app)
}

fn titles(app: &App) -> Vec<String> {
    let searcher = app.core.searcher.as_ref().unwrap();
    app.present
        .hits
        .iter()
        .filter_map(|i| searcher.entry(*i))
        .map(|h| h.title.clone())
        .collect()
}

fn names(app: &App) -> Vec<&str> {
    app.core
        .cfg
        .libraries
        .iter()
        .map(|l| l.name.as_str())
        .collect()
}

fn path_of(app: &App, title: &str) -> PathBuf {
    let searcher = app.core.searcher.as_ref().unwrap();
    (0..searcher.len())
        .filter_map(|i| searcher.entry(i))
        .find(|h| h.title == title)
        .unwrap()
        .path
        .clone()
}

fn h(msg: HymnalsMsg) -> Msg {
    Msg::Hymnals(msg)
}

#[test]
fn the_list_shows_the_current_library_and_pick_changes_it() {
    let (_tmp, mut app) = two_libraries();
    assert_eq!(titles(&app), ["Alfa", "Gama"]);
    let _ = app.update(h(HymnalsMsg::Pick("Tineret".into())));
    assert_eq!(titles(&app), ["Beta", "Delta"]);
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret"));
}

#[test]
fn a_query_searches_every_library_until_only_is_on() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(Msg::Search("1".into()));
    assert_eq!(titles(&app), ["Alfa", "Beta"]);
    let _ = app.update(h(HymnalsMsg::Only(true)));
    assert_eq!(titles(&app), ["Alfa"]);
    assert!(app.core.cfg.hymnal_only);
    let _ = app.update(h(HymnalsMsg::Only(false)));
    assert_eq!(titles(&app).len(), 2);
}

#[test]
fn downloaded_adds_the_hymnal_before_the_folders_and_only_once() {
    let (tmp, mut app) = two_libraries();
    let lib = hymnal(&tmp.path().join("hymnals"), "it_cl", "Canti", "CL");
    app.hymnals.busy = Some("it_cl".into());
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib.clone()))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);
    assert_eq!(app.hymnals.busy, None);
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);

    app.hymnals.busy = Some("xx".into());
    let _ = app.update(h(HymnalsMsg::Downloaded(Err("boom".into()))));
    assert_eq!(app.hymnals.error.as_deref(), Some("boom"));
    assert_eq!(app.hymnals.busy, None);
}

#[test]
fn remove_deletes_a_hymnal_and_leaves_folders_alone() {
    let (tmp, mut app) = two_libraries();
    app.core.cfg.hymnal = Some("Imnuri".into());
    let _ = app.update(h(HymnalsMsg::Remove("nope".into())));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);

    let _ = app.update(h(HymnalsMsg::Remove("ro_ic".into())));
    assert_eq!(names(&app), ["Tineret"]);
    assert!(!tmp.path().join("hymnals/ro_ic").exists());
    assert!(tmp.path().join("Tineret/1.txt").is_file());
    assert_eq!(app.core.cfg.hymnal, None);
}

#[test]
fn seeded_adds_what_the_first_run_installed() {
    let (tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Seeded(Ok(None))));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);
    assert!(!app.status.library_error);

    let lib = hymnal(&tmp.path().join("hymnals"), "it_cl", "Canti", "CL");
    let _ = app.update(h(HymnalsMsg::Seeded(Ok(Some(lib)))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);

    let _ = app.update(h(HymnalsMsg::Seeded(Err("status code 404".into()))));
    assert!(app.status.library_error);
    assert_eq!(
        app.status.library_detail.as_deref(),
        Some("status code 404")
    );
}

#[test]
fn open_shows_the_dialog_on_the_present_tab_and_escape_closes_it() {
    let (_tmp, mut app) = two_libraries();
    app.tab = Tab::Settings;
    let _ = app.update(h(HymnalsMsg::Open));
    assert!(app.hymnals.open);
    assert_eq!(app.tab, Tab::Present);
    assert_eq!(app.hymnals.busy.as_deref(), Some("index"));

    let _ = app.update(h(HymnalsMsg::Filter("ro".into())));
    let _ = app.update(Msg::Search("x".into()));
    let _ = app.update(Msg::Clear);
    assert!(!app.hymnals.open);
    assert!(app.hymnals.filter.is_empty());
    assert_eq!(
        app.present.query, "x",
        "the first Escape only closes the dialog"
    );
}

#[test]
fn download_needs_a_known_code_and_runs_one_at_a_time() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy, None, "the code is not in the catalog");

    app.hymnals.index = vec![sda_core::hymnal::HymnalInfo {
        code: "it_cl".into(),
        name: "Canti".into(),
        abbreviation: "CL".into(),
        language: "Italiano".into(),
        songs: 3,
        default: false,
        public_domain: None,
    }];
    app.hymnals.busy = Some("ro_ic".into());
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy.as_deref(), Some("ro_ic"));
    app.hymnals.busy = None;
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy.as_deref(), Some("it_cl"));
}

#[test]
fn a_history_entry_of_another_library_switches_to_it() {
    let (_tmp, mut app) = two_libraries();
    let beta = path_of(&app, "Beta");
    let _ = app.update(h(HymnalsMsg::Only(true)));
    sda_app::state::present::select_history(&mut app, &beta);
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret"));
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).unwrap();
    assert_eq!(hymn.title, "Beta");
}

#[test]
fn an_old_built_in_entry_is_dropped() {
    use sda_app::state::core::drop_old_built_in;
    let mut libraries = vec![
        Library {
            name: "Imnuri Creștine".into(),
            path: "/data/hymns".into(),
            enabled: true,
            managed_by_git: true,
            ..Library::default()
        },
        hymnal(Path::new("/data/hymnals"), "ro_ic", "Imnuri", "IC"),
        Library {
            name: "Mine".into(),
            path: "/mine".into(),
            enabled: true,
            ..Library::default()
        },
    ];
    drop_old_built_in(&mut libraries);
    let left: Vec<&str> = libraries.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(left, ["Imnuri", "Mine"]);
}

#[test]
fn a_hymnal_with_the_name_of_a_folder_renames_the_folder() {
    let (tmp, mut app) = two_libraries();
    app.core.cfg.hymnal = Some("Tineret".into());
    let lib = hymnal(&tmp.path().join("hymnals"), "ro_tn", "Tineret", "TN");
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib))));
    assert_eq!(names(&app), ["Imnuri", "Tineret", "Tineret 2"]);
    let libraries = &app.core.cfg.libraries;
    assert_eq!(libraries[1].code.as_deref(), Some("ro_tn"));
    assert_eq!(libraries[2].code, None);
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret 2"));
}

#[test]
fn a_failed_sync_still_installs_the_new_index() {
    let (tmp, mut app) = two_libraries();
    fs::remove_dir_all(tmp.path().join("hymnals/ro_ic")).unwrap();
    let hymns = sda_core::refresh::index_with_cache(&app.core.cfg, true, None);
    app.status.sync_busy = true;
    let generation = app.core.next_index_gen();
    let msgs = sda_app::workers::sync_messages(
        generation,
        Some(Searcher::new(hymns)),
        Some("status code 404".into()),
    );
    for msg in msgs {
        let _ = app.update(msg);
    }
    let _ = app.update(Msg::Search("1".into()));
    assert_eq!(titles(&app), ["Beta"], "no hymn of Imnuri is left");
    assert!(app.status.library_error);
    assert!(!app.status.sync_busy);
}

#[test]
fn a_tab_change_closes_the_dialog() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Open));
    let _ = app.update(Msg::Tab(Tab::Themes));
    assert!(!app.hymnals.open);
}

#[test]
fn remove_waits_for_a_running_sync_or_download() {
    let (tmp, mut app) = two_libraries();
    app.status.sync_busy = true;
    let _ = app.update(h(HymnalsMsg::Remove("ro_ic".into())));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);
    assert!(tmp.path().join("hymnals/ro_ic").is_dir());

    app.status.sync_busy = false;
    app.hymnals.busy = Some("it_cl".into());
    let _ = app.update(h(HymnalsMsg::Remove("ro_ic".into())));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);
    assert!(tmp.path().join("hymnals/ro_ic").is_dir());
}

#[test]
fn a_stale_sync_result_still_clears_the_busy_flag() {
    let (_tmp, mut app) = two_libraries();
    app.status.sync_busy = true;
    let old = app.core.next_index_gen();
    app.core.next_index_gen();
    let _ = app.update(Msg::Synced(old, Ok(None)));
    assert!(!app.status.sync_busy);
}

#[test]
fn pick_ignores_a_name_that_is_no_library() {
    let (_tmp, mut app) = two_libraries();
    app.core.cfg.hymnal = Some("Tineret".into());
    let _ = app.update(h(HymnalsMsg::Pick("Nope".into())));
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret"));
}

#[test]
fn a_downloaded_library_with_no_code_is_ignored() {
    let (tmp, mut app) = two_libraries();
    let lib = Library {
        code: None,
        ..hymnal(&tmp.path().join("hymnals"), "it_cl", "Canti", "CL")
    };
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib))));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);
}

#[test]
fn a_second_open_does_not_fetch_the_catalog_again() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Open));
    let one = sda_core::hymnal::HymnalInfo {
        code: "it_cl".into(),
        name: "Canti".into(),
        abbreviation: "CL".into(),
        language: "Italiano".into(),
        songs: 3,
        default: false,
        public_domain: None,
    };
    let _ = app.update(h(HymnalsMsg::IndexLoaded(Ok(vec![one]))));
    let _ = app.update(h(HymnalsMsg::Close));
    let _ = app.update(h(HymnalsMsg::Open));
    assert_eq!(app.hymnals.busy, None);
}

fn info(code: &str, name: &str, language: &str, songs: u32) -> HymnalInfo {
    HymnalInfo {
        code: code.into(),
        name: name.into(),
        abbreviation: code.rsplit('_').next().unwrap().to_uppercase(),
        language: language.into(),
        songs,
        default: false,
        public_domain: None,
    }
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn the_bar_has_a_picker_a_scope_switch_and_a_button() {
    let (_tmp, mut app) = two_libraries();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(PICKER_ID))).is_ok());
    assert!(ui.find("All hymnals").is_ok());
    ui.click("This hymnal").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.core.cfg.hymnal_only);

    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(Id::new(MANAGE_ID))).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.hymnals.open);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(FILTER_ID))).is_ok());
}

#[test]
fn the_scope_switch_hides_with_one_library() {
    let (_tmp, mut app) = two_libraries();
    app.core.cfg.libraries.truncate(1);
    reindex(&mut app);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(PICKER_ID))).is_ok());
    assert!(ui.find("All hymnals").is_err());
}

#[test]
fn rows_carry_a_library_tag_only_when_hits_are_mixed() {
    let (_tmp, mut app) = two_libraries();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("IC").is_err(), "one library is listed");
    drop(ui);

    let _ = app.update(Msg::Search("1".into()));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("IC").is_ok());
    assert!(ui.find("Tineret").is_ok());
}

#[test]
fn no_library_shows_the_hint() {
    let (_tmp, mut app) = two_libraries();
    app.core.cfg.libraries.clear();
    reindex(&mut app);
    let mut ui = Simulator::new(app.view_operator());
    assert!(
        ui.find("No hymnal yet. Open Hymnals to download one.")
            .is_ok()
    );
    assert!(ui.find("No results.").is_err());
}

#[test]
fn the_dialog_lists_the_catalog_and_the_filter_narrows_it() {
    let (_tmp, mut app) = two_libraries();
    app.hymnals.open = true;
    app.hymnals.index = vec![
        info("ro_ic", "Imnuri Creștine", "Română", 921),
        info("it_cl", "Canti di lode", "Italiano", 561),
        info("en_sdah", "SDA Hymnal", "English", 695),
    ];
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Imnuri Creștine").is_ok());
    assert!(ui.find("921 songs").is_ok());
    assert!(ui.find("Italiano").is_ok());
    assert!(ui.find("Remove").is_ok(), "ro_ic is installed");
    assert!(ui.find("Download").is_ok(), "the others are not");
    drop(ui);

    assert_eq!(filtered(&app).len(), 3);
    app.hymnals.filter = "ital".into();
    assert_eq!(filtered(&app)[0].code, "it_cl");
    app.hymnals.filter = "SDAH".into();
    assert_eq!(filtered(&app)[0].code, "en_sdah");
    app.hymnals.filter = "crestine".into();
    assert_eq!(filtered(&app).len(), 1);

    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Canti di lode").is_err());
}

#[test]
fn the_dialog_shows_an_error_and_a_loading_line() {
    let (_tmp, mut app) = two_libraries();
    app.hymnals.open = true;
    app.hymnals.busy = Some("index".into());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Loading hymn library…").is_ok());
    drop(ui);

    app.hymnals.busy = None;
    app.hymnals.error = Some("status code 404".into());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("status code 404").is_ok());
}

fn clicked(app: &App, label: &str) -> Vec<Msg> {
    let mut ui = Simulator::new(app.view_operator());
    ui.click(label).unwrap();
    ui.into_messages().collect()
}

#[test]
fn dialog_buttons_wait_for_a_running_sync_or_download() {
    let (_tmp, mut app) = two_libraries();
    app.hymnals.open = true;
    app.hymnals.index = vec![
        info("ro_ic", "Imnuri Creștine", "Română", 921),
        info("it_cl", "Canti di lode", "Italiano", 561),
    ];
    let download = |m: &[Msg]| matches!(m, [Msg::Hymnals(HymnalsMsg::Download(c))] if c == "it_cl");
    let remove = |m: &[Msg]| matches!(m, [Msg::Hymnals(HymnalsMsg::Remove(c))] if c == "ro_ic");
    assert!(download(&clicked(&app, "Download")));
    assert!(remove(&clicked(&app, "Remove")));

    app.status.sync_busy = true;
    assert!(clicked(&app, "Download").is_empty());
    assert!(clicked(&app, "Remove").is_empty());

    app.status.sync_busy = false;
    app.hymnals.busy = Some("en_sdah".into());
    assert!(clicked(&app, "Download").is_empty());
    assert!(clicked(&app, "Remove").is_empty());
}

#[test]
fn settings_lists_the_downloaded_hymnals() {
    use sda_app::msg::SettingsMsg;
    use sda_app::msg::settings::Section;
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::Library)));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Imnuri · Română").is_ok());
    ui.click("Hymnals").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.hymnals.open);
    assert_eq!(app.tab, Tab::Present);
}

#[test]
fn seeded_clears_the_busy_flag_of_the_boot() {
    let (_tmp, mut app) = two_libraries();
    app.status.sync_busy = true;
    let _ = app.update(h(HymnalsMsg::Seeded(Ok(None))));
    assert!(!app.status.sync_busy);

    app.status.sync_busy = true;
    let _ = app.update(h(HymnalsMsg::Seeded(Err("status code 404".into()))));
    assert!(!app.status.sync_busy);
}

#[test]
fn force_sync_waits_for_a_running_sync() {
    let (_tmp, mut app) = two_libraries();
    app.status.sync_busy = true;
    let before = app.core.index_gen;
    let _ = app.update(Msg::ForceSync);
    assert_eq!(app.core.index_gen, before);
}

#[test]
fn a_stale_sync_that_changed_the_disk_reindexes() {
    let (_tmp, mut app) = two_libraries();
    let old = app.core.next_index_gen();
    app.core.next_index_gen();

    let before = app.core.index_gen;
    let _ = app.update(Msg::Synced(old, Ok(None)));
    assert_eq!(app.core.index_gen, before, "nothing changed on disk");

    let _ = app.update(Msg::Synced(old, Err("x".into())));
    assert!(app.core.index_gen > before);
}

#[test]
fn the_catalog_is_sorted_by_language() {
    let (_tmp, mut app) = two_libraries();
    let index = vec![
        info("ro_a", "Imnuri A", "Română", 1),
        info("it_x", "Canti", "Italiano", 1),
        info("ro_b", "Imnuri B", "Română", 1),
    ];
    let _ = app.update(h(HymnalsMsg::IndexLoaded(Ok(index))));
    let codes: Vec<&str> = app.hymnals.index.iter().map(|h| h.code.as_str()).collect();
    assert_eq!(codes, ["it_x", "ro_a", "ro_b"]);
}

#[test]
fn a_long_title_never_pushes_the_tag_out_of_the_row() {
    let (tmp, mut app) = two_libraries();
    let _ = app.update(Msg::Search("1".into()));
    let mut ui = Simulator::new(app.view_operator());
    let natural = ui.find("IC").unwrap().bounds().width;
    drop(ui);

    let wide = "Mmmmmmmm Wwwwwwww Mmmmmmmm Wwwwwwww";
    song(&tmp.path().join("hymnals/ro_ic"), "3", wide, "trei");
    song(&tmp.path().join("Tineret"), "3", "Zeta", "three");
    reindex(&mut app);
    let _ = app.update(Msg::Search("3".into()));
    let mut ui = Simulator::new(app.view_operator());
    let tag = ui.find("IC").unwrap().bounds();
    assert!(
        (tag.width - natural).abs() < 0.5,
        "the tag is {} wide and needs {natural}",
        tag.width
    );
}

#[test]
fn the_news_chip_opens_hymnals_and_goes_away() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::News(true)));
    assert!(app.hymnals.news);
    let mut ui = Simulator::new(app.view_operator());
    ui.click("New hymnals available").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert_eq!(msgs.len(), 1);
    assert!(matches!(msgs[0], Msg::Hymnals(HymnalsMsg::Open)));
    // The catalog task `Open` returns is dropped, so no network is used.
    drain(&mut app, msgs);
    assert!(!app.hymnals.news);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("New hymnals available").is_err());
}

#[test]
fn no_news_shows_no_chip() {
    let (_tmp, app) = two_libraries();
    assert!(!app.hymnals.news);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("New hymnals available").is_err());
}
