//! The one app state Iced owns, its message handler, and window routing.

use crate::displays::{self, Display};
use crate::msg::{BgTarget, Handoff, Msg, Tab, TourMsg};
use crate::state::core::{Core, Paths};
use crate::state::live::LiveState;
use crate::state::{
    self, bible, downloads, editor, explorer, hymnals, present, program, projector, settings,
    share, themes, tour,
};
use crate::{shortcuts, ui_theme, view, workers};
use iced::widget::operation;
use iced::{Element, Point, Size, Subscription, Task, event, window};
use sda_core::i18n::Language;
use sda_core::library::Config;
use sda_core::search::Searcher;
use sda_core::store::{json_load, json_save};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// How long the window must stay still before its geometry is written.
pub const WINDOW_SAVE_AFTER: Duration = Duration::from_millis(500);

/// Text shown in the top right chip.
#[derive(Debug, Clone, Default)]
pub struct Status {
    pub library: String,
    /// True when `library` reports a failure. The chip shows a danger dot.
    pub library_error: bool,
    /// The full error behind a short `library` line, for the tooltip.
    pub library_detail: Option<String>,
    pub sync_busy: bool,
    pub update: Option<String>,
    /// True when a new version was staged. The chip shows a short label.
    pub update_staged: bool,
    /// True when the new version is installed. The chip restarts the app.
    pub update_restart: bool,
    /// A warning that is not about the library, such as a background file
    /// that failed to load. Cleared when the next background loads.
    pub notice: Option<String>,
}

/// Saved operator window geometry in logical points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowGeom {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl WindowGeom {
    pub const DEFAULT: WindowGeom = WindowGeom {
        x: 0.0,
        y: 0.0,
        w: 1280.0,
        h: 800.0,
    };

    /// True when a window at this place can be reached on one of
    /// `displays`. An empty list tells nothing, so it counts as yes.
    pub fn on_a_display(&self, displays: &[crate::displays::Display]) -> bool {
        displays.is_empty()
            || displays.iter().any(|d| {
                let (x, y, w, h) = d.rect;
                let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
                // Enough of the title bar to grab, and its top edge in view.
                let across = (self.x + self.w).min(x + w) - self.x.max(x);
                across >= 100.0 && self.y >= y - 16.0 && self.y <= y + h - 40.0
            })
    }
}

/// Operator window moves, resizes and file drops. Other window events are
/// dropped here so `update` never sees a redraw stream.
fn window_events(event: iced::Event, _: event::Status, id: window::Id) -> Option<Msg> {
    match event {
        iced::Event::Window(window::Event::Moved(p)) => Some(Msg::WindowMoved(id, p)),
        iced::Event::Window(window::Event::Resized(s)) => Some(Msg::WindowResized(id, s)),
        iced::Event::Window(window::Event::FileDropped(p)) => Some(Msg::FileDropped(id, p)),
        iced::Event::Window(window::Event::FileHovered(_)) => Some(Msg::FilesHover(id, true)),
        iced::Event::Window(window::Event::FilesHoveredLeft) => Some(Msg::FilesHover(id, false)),
        _ => None,
    }
}

pub struct App {
    pub core: Core,
    pub tab: Tab,
    pub live: LiveState,
    pub present: present::PresentState,
    pub hymnals: hymnals::HymnalsState,
    pub bible: bible::BibleState,
    pub program: program::ProgramState,
    pub downloads: downloads::DownloadsState,
    pub explorer: explorer::ExplorerState,
    pub share: share::ShareState,
    pub themes: themes::ThemesState,
    pub settings: settings::SettingsState,
    pub operator: window::Id,
    /// Open projector windows and the `Display.index` each shows on.
    pub projectors: Vec<(window::Id, usize)>,
    /// Index into `displays` the projector opens on.
    pub projector_display: Option<usize>,
    pub displays: Vec<Display>,
    pub status: Status,
    /// False when wgpu is unavailable. Scenes then show as plain text.
    pub gpu_ok: bool,
    pub window_geom: Option<WindowGeom>,
    /// Bumped on every move or resize. A `SaveWindow` carrying an older
    /// value is a debounce timer that lost the race and does nothing.
    pub window_geom_seq: u64,
    /// Windows opened by Identify.
    pub identify: Vec<window::Id>,
    /// Bumped on every Identify. An `IdentifyDone` carrying an older value
    /// is a timer from a previous Identify and does nothing.
    pub identify_seq: u64,
    /// The last frame time. Views draw the live scene at this instant.
    pub now: Instant,
    /// Modifier keys held right now. Shift click in the Bible tab reads it.
    pub modifiers: iced::keyboard::Modifiers,
    /// The shortcut sheet is open over the current tab.
    pub show_shortcuts: bool,
    /// The editor window, when one is open.
    pub editor: Option<editor::EditorState>,
    /// The open tour, when one is open.
    pub tour: Option<tour::TourState>,
    /// `quit` ran. No new background worker starts after it.
    quitting: bool,
}

impl App {
    fn new(core: Core, operator: window::Id, gpu_ok: bool) -> App {
        let live = LiveState::new(core.active_theme.clone());
        let status = Status {
            library: core.strings.status_loading.clone(),
            ..Status::default()
        };
        let mut app = App {
            live,
            status,
            core,
            tab: Tab::Hymns,
            present: present::PresentState::default(),
            hymnals: hymnals::HymnalsState::default(),
            bible: bible::BibleState::default(),
            program: program::ProgramState::default(),
            downloads: downloads::DownloadsState::default(),
            explorer: explorer::ExplorerState::default(),
            share: share::ShareState::default(),
            themes: themes::ThemesState::default(),
            settings: settings::SettingsState::default(),
            operator,
            projectors: Vec::new(),
            projector_display: None,
            displays: Vec::new(),
            gpu_ok,
            window_geom: None,
            window_geom_seq: 0,
            identify: Vec::new(),
            identify_seq: 0,
            now: Instant::now(),
            modifiers: iced::keyboard::Modifiers::empty(),
            show_shortcuts: false,
            editor: None,
            tour: None,
            quitting: false,
        };
        app.program.volume = app.core.cfg.video_volume;
        program::load(&mut app);
        if !app.program.deck.is_empty() {
            app.tab = Tab::Program;
        }
        app
    }

    /// Load state, open the operator window, start the boot workers.
    pub fn boot() -> (App, Task<Msg>) {
        let core = Core::load();
        let geom: Option<WindowGeom> = json_load(&core.paths.window);
        // A place saved on a screen that is gone would open out of sight.
        let geom = geom.filter(|g| g.on_a_display(&displays::list()));
        let (size, position) = match geom {
            Some(g) => (
                Size::new(g.w.max(960.0), g.h.max(640.0)),
                window::Position::Specific(Point::new(g.x, g.y)),
            ),
            None => (Size::new(1280.0, 800.0), window::Position::Centered),
        };
        let (operator, open) = window::open(window::Settings {
            size,
            position,
            min_size: Some(Size::new(960.0, 640.0)),
            icon: window::icon::from_file_data(include_bytes!("../../../assets/icon.png"), None)
                .ok(),
            // A changed editor may hold the quit, see `Msg::CloseRequested`.
            exit_on_close_request: false,
            ..window::Settings::default()
        });
        // Optimistic until the probe answers, so a working machine never
        // flashes the banner at boot.
        let mut app = App::new(core, operator, true);
        app.window_geom = geom;
        // The boot worker writes hymnal files until it ends in `Synced` or
        // `Seeded`. Hymnal actions wait for it.
        app.status.sync_busy = true;
        let task = Task::batch([open.discard(), app.start(), app.first_run_tour()]);
        (app, task)
    }

    /// The work boot starts once the window is asked for. Every part runs
    /// off the UI thread and none changes the tab.
    pub fn start(&mut self) -> Task<Msg> {
        Task::batch([
            workers::gpu_probe(),
            workers::background(BgTarget::Live, &mut self.live),
            workers::boot(&mut self.core),
            Task::perform(async { displays::list() }, Msg::DisplaysListed),
            program::load_next(self),
            program::refresh_bibles(self),
            // The add box reads references and verse text in the main Bible.
            bible::opened(self),
        ])
    }

    /// Kill every ffmpeg child before the process ends. `iced::exit` does
    /// not drop the app, so without this the children live on until their
    /// pipe breaks.
    pub fn release_media(&mut self) {
        self.live.stop();
        self.live.player = None;
        self.live.video = None;
        self.program.player = None;
        self.program.music = None;
        self.themes.preview.player = None;
        self.themes.preview.video = None;
    }

    /// Release the media and end Lumen with every window.
    pub fn quit(&mut self) -> Task<Msg> {
        self.quitting = true;
        self.release_media();
        iced::exit()
    }

    /// An app with no window, no GPU, and the four fixture hymns indexed.
    /// Files go to a fresh folder inside one shared temp dir.
    pub fn for_test() -> App {
        static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let dir = DIR.get_or_init(|| tempfile::tempdir().expect("temp dir"));
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = dir.path().join(format!("app{n}"));
        App::for_test_with_dirs(root.join("themes"))
    }

    /// Like `for_test` with the themes folder at `themes_dir`. The other
    /// files sit next to it.
    pub fn for_test_with_dirs(themes_dir: PathBuf) -> App {
        App::for_test_with_config(themes_dir, Config::default())
    }

    /// Like `for_test_with_dirs` with `cfg` as the config.
    pub fn for_test_with_config(themes_dir: PathBuf, cfg: Config) -> App {
        let root = themes_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| themes_dir.clone());
        let paths = Paths {
            themes_dir,
            ..Paths::under(&root)
        };
        let core = Core::with(cfg, None, paths, Language::En);
        let mut app = App::new(core, window::Id::unique(), false);
        let fixtures = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-core/tests/fixtures"
        ));
        let hymns = sda_core::index::refresh_index(fixtures, "test", &[]);
        app.core.searcher = Some(Searcher::new(hymns));
        app.displays = vec![Display {
            index: 0,
            name: "Built in".into(),
            label: "Display 1 · 1440x900".into(),
            rect: (0, 0, 1440, 900),
            scale: 2.0,
            is_primary: true,
        }];
        app.status.library = app.core.strings.status_library_ready.clone();
        present::run_search(&mut app);
        app
    }

    pub fn title(&self, id: window::Id) -> String {
        if let Some(e) = self.editor.as_ref().filter(|e| e.window == id) {
            editor::title(self, e)
        } else if self.projectors.iter().any(|(w, _)| *w == id) {
            "Lumen Projector".into()
        } else {
            "Lumen".into()
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Msg> {
        if let Some(e) = self.editor.as_ref().filter(|e| e.window == id) {
            view::editor::show(self, e)
        } else if self.projectors.iter().any(|(w, _)| *w == id) {
            view::projector::show(self, id)
        } else if let Some(n) = projector::identify_number(self, id) {
            view::projector::identify(n)
        } else {
            view::shell::show(self)
        }
    }

    /// The operator window content. Tests render this.
    pub fn view_operator(&self) -> Element<'_, Msg> {
        view::shell::show(self)
    }

    /// The editor window content. Tests render this.
    pub fn view_editor(&self) -> Element<'_, Msg> {
        match &self.editor {
            Some(e) => view::editor::show(self, e),
            None => iced::widget::Space::new().into(),
        }
    }

    pub fn subscription(&self) -> Subscription<Msg> {
        // The projector has no decorations, so a close request only comes
        // from the OS. The default `exit_on_close_request` lets Iced close
        // that window itself and `close_events` then clears our state.
        // `listen_with` takes a plain fn, so the tab, the editor window and
        // the tour flag ride along through `with` and the router runs in a
        // non capturing closure.
        let shortcuts = event::listen_with(|e, status, id| Some((e, status, id)))
            .with((
                self.tab,
                self.editor.as_ref().map(|e| e.window),
                self.tour.is_some(),
            ))
            .filter_map(|((tab, editor, tour), (e, status, id))| {
                shortcuts::route(e, status, id, tab, editor, tour)
            });
        let mut subs = vec![
            shortcuts,
            event::listen_with(window_events),
            window::close_events().map(Msg::ProjectorClosed),
            window::close_requests().map(Msg::CloseRequested),
        ];
        if self.live.animating() || state::program::preview_playing(self) {
            subs.push(window::frames().map(Msg::Tick));
        }
        if program::music_playing(self) {
            subs.push(
                iced::time::every(program::MUSIC_TICK)
                    .map(|_| Msg::Program(crate::msg::ProgramMsg::MusicTick)),
            );
        }
        Subscription::batch(subs)
    }

    pub fn theme(&self, _id: window::Id) -> iced::Theme {
        ui_theme::theme()
    }

    /// Swap in a searcher a worker built for index generation `g` and
    /// refresh the hit list. `None` when the handoff was already taken, so
    /// the status stays as it is.
    fn install_searcher(&mut self, handoff: &Handoff<Searcher>, g: u64) -> Option<usize> {
        let searcher = handoff.take()?;
        let len = searcher.len();
        self.core.searcher = Some(searcher);
        // A fix changes the slides of a hymn and keeps its path and mtime.
        if let Ok(mut cache) = self.present.resolved.lock() {
            cache.clear();
        }
        present::relink_history(self);
        present::run_search(self);
        program::refresh_hymns(self);
        // Only the fix the operator saved reaches the projector. A sync or
        // another reindex leaves the live slides as they are.
        if let Some((want, _)) = &self.present.live_swap
            && g >= *want
            && let Some((_, path)) = self.present.live_swap.take()
        {
            present::refresh_live(self, &path);
        }
        Some(len)
    }

    /// End the row drag of the Program tab and the verse drag of the Bible
    /// tab. A tab change mid drag would lose the release that ends them.
    fn end_drags(&mut self) {
        self.program.drag = None;
        self.bible.end_press();
    }

    /// Start the debounce timer for the window geometry.
    fn save_window_later(&mut self) -> Task<Msg> {
        self.window_geom_seq += 1;
        let seq = self.window_geom_seq;
        Task::perform(
            async { tokio::time::sleep(WINDOW_SAVE_AFTER).await },
            move |_| Msg::SaveWindow(seq),
        )
    }

    /// Run after every live slide change. Opens the player a video slide
    /// waits for.
    fn after_live_move(&mut self) -> Task<Msg> {
        let scroll = bible::after_live_move(self);
        program::follow_live(self);
        let max = program::projector_size(self);
        Task::batch([scroll, workers::live_video(&mut self.live, max)])
    }

    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        let task = self.update_inner(msg);
        editor::check_gone(self);
        present::follow_live(self);
        // After every message, so a video that starts on any path pauses the music.
        program::one_sound(self);
        // A text point or its end can change the shown background on any
        // path. A quit released the media and must not start an ffmpeg child.
        let background = if self.quitting {
            Task::none()
        } else {
            workers::background(BgTarget::Live, &mut self.live)
        };
        Task::batch([task, explorer::resume(self), background])
    }

    /// Switch to tab `t` and run what opening it needs.
    pub(crate) fn open_tab(&mut self, t: Tab) -> Task<Msg> {
        self.end_drags();
        state::hymnals::close(self);
        share::close(self);
        self.tab = t;
        match t {
            Tab::Bible => bible::opened(self),
            Tab::Themes => themes::opened(self),
            Tab::Program => {
                program::refresh_files(self);
                // A picture of a text point may have come back or vanished.
                program::refresh_texts(self);
                Task::batch([program::load_next(self), explorer::opened(self)])
            }
            Tab::Settings => {
                self.core.prune_downloads();
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// Open the tour once, on the first start that has not seen it.
    pub fn first_run_tour(&mut self) -> Task<Msg> {
        if self.core.cfg.tour_seen {
            return Task::none();
        }
        self.core.cfg.tour_seen = true;
        self.core.save_cfg();
        tour::update(self, TourMsg::Open)
    }

    fn update_inner(&mut self, msg: Msg) -> Task<Msg> {
        let s = self.core.strings.clone();
        match msg {
            Msg::Tab(t) => return self.open_tab(t),
            Msg::Modifiers(m) => self.modifiers = m,
            Msg::Search(q) => {
                self.present.query = q;
                present::run_search(self);
            }
            Msg::Select(i) => present::select(self, i),
            Msg::MoveSelection(d) => {
                if self.tab == Tab::Hymns {
                    present::move_selection(self, d);
                    return present::snap_to_selection(self);
                }
            }
            Msg::PreviewSlide(i) => {
                self.present.preview_slide = i;
                if present::live_is_selected(self) {
                    self.live.jump(i + 1);
                    return self.after_live_move();
                }
            }
            Msg::GoLive | Msg::GoLiveAt(_) => {
                let i = match msg {
                    Msg::GoLiveAt(i) => i,
                    _ => self.present.preview_slide,
                };
                // The hall already sees this slide unless blank hides it.
                // Skip then so no transition runs again.
                if present::live_is_selected(self)
                    && i == self.live.present.index
                    && !self.live.present.blank
                {
                    return Task::none();
                }
                present::go_live(self, i);
                return present::pending_load(self);
            }
            Msg::EditHymn(i) => {
                if let Some((_, hymn)) = present::selected_hymn(self) {
                    let path = hymn.path.clone();
                    return editor::update(self, crate::msg::EditorMsg::OpenHymn(path, i));
                }
            }
            Msg::AddToProgram => {
                if self.tab == Tab::Hymns
                    && let Some((_, hymn)) = present::selected_hymn(self)
                {
                    let point = program::hymn_point(hymn);
                    return program::update(self, crate::msg::ProgramMsg::AddPoint(point));
                }
                if self.tab == Tab::Bible
                    && let Some(point) = bible::selection_point(self)
                {
                    return program::update(self, crate::msg::ProgramMsg::AddPoint(point));
                }
            }
            Msg::FocusSearch => {
                self.end_drags();
                // The Bible tab has its own bar and the Program tab its add
                // box. Every other tab goes to the hymn search.
                let id = if self.tab == Tab::Bible {
                    view::bible::INPUT_ID
                } else if self.tab == Tab::Program {
                    view::program::ADD_ID
                } else {
                    self.tab = Tab::Hymns;
                    view::present::SEARCH_ID
                };
                return operation::focus(iced::widget::Id::new(id));
            }
            Msg::Clear => {
                if self.share.is_open() {
                    share::close(self);
                } else if self.show_shortcuts {
                    self.show_shortcuts = false;
                } else if self.hymnals.open {
                    state::hymnals::close(self);
                } else if self.tab == Tab::Themes && self.themes.picker.is_some() {
                    self.themes.picker = None;
                } else {
                    match self.tab {
                        Tab::Hymns if self.present.history_clear => {
                            self.present.history_clear = false;
                        }
                        Tab::Hymns => {
                            self.present.query.clear();
                            present::run_search(self);
                        }
                        Tab::Bible if self.bible.history_clear => {
                            self.bible.history_clear = false;
                        }
                        Tab::Bible => return bible::clear(self),
                        Tab::Program if self.program.menu.is_some() => {
                            program::menu_escape(self);
                        }
                        Tab::Program => {
                            if program::add_escape(self) {
                                return Task::none();
                            }
                            return program::update(self, crate::msg::ProgramMsg::CancelDrag);
                        }
                        _ => {}
                    }
                }
            }
            Msg::ToggleShortcuts => self.show_shortcuts = !self.show_shortcuts,
            Msg::LiveNext => {
                if !bible::read_on(self, true) {
                    self.live.next();
                }
                return self.after_live_move();
            }
            Msg::LiveSpace => {
                match &self.live.player {
                    Some(p) => p.toggle(),
                    // A video that is still opening is not skipped.
                    None if self.live.on_video() && !self.live.video_failed() => {}
                    None => {
                        if !bible::read_on(self, true) {
                            self.live.next();
                        }
                    }
                }
                return self.after_live_move();
            }
            Msg::LivePrev => {
                if !bible::read_on(self, false) {
                    self.live.prev();
                }
                return self.after_live_move();
            }
            Msg::LiveBlank => self.live.blank(),
            Msg::LiveJump(n) => {
                self.live.jump(n);
                return self.after_live_move();
            }
            Msg::LiveVideoOpened(path, result) => {
                if let Ok(p) = &result {
                    p.set_volume(self.program.volume);
                }
                let had = self.live.player.is_some();
                match self.live.install_player(&path, result) {
                    Some(e) => {
                        log::warn!("live video {} failed: {e}", path.display());
                        program::note_live(self, e);
                    }
                    // Only a player this result installed moves the selection.
                    None if !had && self.live.player.is_some() => {
                        program::clear_live_note(self);
                        program::follow_live(self);
                    }
                    None => {}
                }
            }
            Msg::LiveStop => {
                self.live.stop();
                return projector::close(self);
            }
            Msg::ProjectorToggle => return projector::toggle(self),
            Msg::ProjectorDisplay(i) => return projector::choose_display(self, i),
            Msg::ProjectorPreset(i) => return projector::choose_preset(self, i),
            Msg::ProjectorClosed(id) => {
                if id == self.operator {
                    return self.quit();
                }
                projector::closed(self, id);
            }
            // Only the operator and the editor windows send it. A projector
            // keeps `exit_on_close_request` and Iced closes it itself.
            Msg::CloseRequested(id) => {
                if id == self.operator {
                    if editor::holds_quit(self)
                        && let Some(e) = &self.editor
                    {
                        return window::gain_focus(e.window);
                    }
                    return self.quit();
                }
                if self.editor.as_ref().is_some_and(|e| e.window == id) {
                    return editor::update(self, crate::msg::EditorMsg::CloseAsked);
                }
            }
            Msg::Tick(now) => {
                self.live.tick_video();
                state::program::tick(self);
                projector::tick(self, now);
            }
            Msg::Identify => return projector::identify(self),
            Msg::IdentifyDone(seq) => {
                if seq == self.identify_seq {
                    return projector::identify_done(self);
                }
            }
            Msg::Synced(g, r) if !self.core.index_current(g) => {
                // The newer worker may never send its own `Synced`.
                self.status.sync_busy = false;
                log::debug!("dropping stale sync result {g} < {}", self.core.index_gen);
                // The disk may have changed after the newer index was read.
                if !matches!(r, Ok(None)) {
                    return workers::reindex(&mut self.core);
                }
            }
            Msg::Indexed(g, _) | Msg::Reindexed(g, _) if !self.core.index_current(g) => {
                log::debug!("dropping stale index result {g} < {}", self.core.index_gen);
            }
            Msg::Indexed(g, r) | Msg::Reindexed(g, r) => match r {
                Ok(h) => {
                    if let Some(n) = self.install_searcher(&h, g) {
                        self.status.library = s.status_indexed_fmt.replace("{}", &n.to_string());
                        self.status.library_error = false;
                        self.status.library_detail = None;
                    }
                }
                Err(e) => {
                    log::warn!("indexing worker failed: {e}");
                    self.status.library = s.worker_failed;
                    self.status.library_error = true;
                    self.status.library_detail = Some(e);
                }
            },
            Msg::Synced(g, r) => {
                self.status.sync_busy = false;
                match r {
                    Ok(Some(h)) => {
                        if self.install_searcher(&h, g).is_some() {
                            self.status.library = s.status_synced.clone();
                            self.status.library_error = false;
                            self.status.library_detail = None;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let reason = sda_core::sync::short_reason(&e);
                        self.status.library = s.status_sync_failed_fmt.replace("{}", &reason);
                        self.status.library_error = true;
                        self.status.library_detail = Some(e);
                    }
                }
            }
            Msg::UpdateChecked(text, staged, restart) => {
                self.status.update = Some(text);
                self.status.update_staged = staged;
                self.status.update_restart = restart;
            }
            // A restart would drop the projector in the middle of a service.
            Msg::RestartForUpdate if !self.projectors.is_empty() => {}
            Msg::RestartForUpdate => {
                self.release_media();
                let e = sda_core::update::restart();
                log::warn!("restart for update failed: {e:#}");
            }
            Msg::GpuProbed(ok) => self.gpu_ok = ok,
            Msg::BackgroundReady(target, bg, result) => {
                let live = match target {
                    BgTarget::Live => &mut self.live,
                    BgTarget::ThemePreview => &mut self.themes.preview,
                };
                match result {
                    Ok(asset) => {
                        live.install_background(&bg, asset);
                        // The other state may wait on the same file.
                        let (a, b) = (&mut self.live, &mut self.themes.preview);
                        match target {
                            BgTarget::Live => b.adopt_video(a),
                            BgTarget::ThemePreview => a.adopt_video(b),
                        }
                        if target == BgTarget::Live {
                            self.status.notice = None;
                        }
                    }
                    Err(e) => {
                        log::warn!("background load failed: {e}");
                        if live.shown_theme().background != bg {
                            return Task::none();
                        }
                        live.background_failed(&bg);
                        if target == BgTarget::Live {
                            self.status.notice = Some(s.background_failed_fmt.replace("{}", &e));
                        }
                    }
                }
            }
            Msg::ForceSync => {
                if self.status.sync_busy {
                    return Task::none();
                }
                self.status.sync_busy = true;
                self.status.library_error = false;
                self.status.library_detail = None;
                self.status.library = s.status_re_cloning;
                return workers::force_sync(&mut self.core);
            }
            Msg::Present(m) => return state::present::update(self, m),
            Msg::Hymnals(m) => return state::hymnals::update(self, m),
            Msg::Bible(m) => return state::bible::update(self, m),
            Msg::Program(m) => {
                let task = state::program::update(self, m);
                let max = program::projector_size(self);
                return Task::batch([task, workers::live_video(&mut self.live, max)]);
            }
            Msg::Downloads(m) => return state::downloads::update(self, m),
            Msg::Editor(m) => return editor::update(self, m),
            Msg::Explorer(m) => return explorer::update(self, m),
            Msg::Themes(m) => return state::themes::update(self, m),
            Msg::Settings(m) => return state::settings::update(self, m),
            Msg::Share(m) => return share::update(self, m),
            Msg::Tour(m) => return tour::update(self, m),
            Msg::DisplaysListed(list) => {
                let saved = self
                    .core
                    .cfg
                    .output_display
                    .and_then(|i| usize::try_from(i).ok())
                    .filter(|i| *i < list.len());
                self.projector_display = saved
                    .or_else(|| displays::default_display(&list))
                    .or_else(|| {
                        (displays::single_display_allowed() && !list.is_empty()).then_some(0)
                    });
                self.displays = list;
            }
            Msg::FontsListed(fonts) => self.themes.fonts = fonts,
            Msg::WindowMoved(id, p) => {
                if id == self.operator {
                    let g = self.window_geom.get_or_insert(WindowGeom::DEFAULT);
                    g.x = p.x;
                    g.y = p.y;
                    return self.save_window_later();
                }
            }
            Msg::WindowResized(id, size) => {
                if id == self.operator {
                    let g = self.window_geom.get_or_insert(WindowGeom::DEFAULT);
                    g.w = size.width;
                    g.h = size.height;
                    return self.save_window_later();
                }
            }
            // A drop would leave the tour card over the wrong tab.
            Msg::FileDropped(..) | Msg::FilesHover(..) if self.tour.is_some() => {}
            Msg::FileDropped(id, path) => {
                if id == self.operator {
                    self.end_drags();
                    self.tab = Tab::Program;
                    self.program.hover = false;
                    return program::update(self, crate::msg::ProgramMsg::FilesChosen(vec![path]));
                }
            }
            Msg::FilesHover(id, on) => {
                if id == self.operator {
                    self.program.hover = on;
                    // A new drop starts a new skipped count.
                    if on {
                        self.program.skipped = 0;
                    }
                }
            }
            Msg::SaveWindow(seq) => {
                if seq == self.window_geom_seq
                    && let Some(g) = self.window_geom
                    // Windows reports a minimized window with no size and
                    // far off screen. Saved, the next start opens there.
                    && g.w >= 1.0
                    && g.h >= 1.0
                    && let Err(e) = json_save(&self.core.paths.window, &g)
                {
                    log::warn!("saving window geometry failed: {e}");
                }
            }
            Msg::OpenReleases => {
                if let Err(e) = open::that_detached(sda_core::update::RELEASES_URL) {
                    log::warn!("opening the release page failed: {e}");
                }
            }
        }
        Task::none()
    }
}
