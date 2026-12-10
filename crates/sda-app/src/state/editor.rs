//! The editor window. One at a time. It edits the text of one hymn and
//! stores the result as a local fix.

use crate::app::App;
use crate::msg::{EditorMsg, Msg};
use crate::state::program;
use crate::workers;
use iced::widget::{self, operation, scrollable::RelativeOffset, text_editor};
use iced::{Point, Size, Task, window};
use sda_core::edits::{self, Draft, SaveError};
use sda_core::i18n::Strings;
use sda_core::library::Library;
use sda_core::model::Hymn;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the busy notice stays in the footer.
pub const BUSY_FOR: Duration = Duration::from_secs(4);

pub enum Ask {
    /// Close the editor without saving?
    Close,
    /// Quit Lumen without saving?
    Quit,
    Reset,
}

pub struct EditorState {
    pub window: window::Id,
    pub content: Content,
    pub saving: bool,
    pub error: Option<String>,
    pub ask: Option<Ask>,
    /// "Save or cancel the open edit first." until this instant.
    pub busy_until: Option<Instant>,
}

/// What the editor edits.
pub enum Content {
    Hymn(HymnEdit),
}

/// The text of one hymn, one box per slide.
pub struct HymnEdit {
    pub hymn: PathBuf,
    pub draft: Draft,
    pub boxes: Vec<text_editor::Content>,
    /// The text of each box when the editor loaded it.
    pub clean: Vec<String>,
    /// The box that had the focus last.
    pub focus: usize,
}

impl EditorState {
    pub fn hymn(&self) -> Option<&HymnEdit> {
        match &self.content {
            Content::Hymn(h) => Some(h),
        }
    }

    fn hymn_mut(&mut self) -> Option<&mut HymnEdit> {
        match &mut self.content {
            Content::Hymn(h) => Some(h),
        }
    }
}

/// The letter keys for a language code. English and unknown codes get none.
pub fn letters(lang: &str) -> &'static [char] {
    match lang {
        // Comma below forms. The cedilla forms are wrong for Romanian.
        "ro" => &['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț', '’'],
        "it" => &['à', 'è', 'é', 'ì', 'ò', 'ù', 'À', 'È', 'É', 'Ì', 'Ò', 'Ù'],
        _ => &[],
    }
}

/// The language of the hymnal: its code before `_`, else the app language.
pub fn language(app: &App, e: &EditorState) -> String {
    let path = e.hymn().map(|h| &h.hymn);
    let hymn = path.and_then(|p| app.core.searcher.as_ref()?.hymn_at(p));
    let code = hymn
        .and_then(|h| app.core.cfg.libraries.iter().find(|l| l.name == h.library))
        .and_then(|l| l.code.as_deref());
    match code {
        Some(c) => c.split('_').next().unwrap_or(c).to_string(),
        None => app.core.language.code().to_string(),
    }
}

/// The widget id of box `i`.
pub fn box_id(i: usize) -> widget::Id {
    widget::Id::from(format!("editor_box_{i}"))
}

/// The widget id of the scrollable that holds the boxes.
pub fn boxes_scroll_id() -> widget::Id {
    widget::Id::new("editor_boxes")
}

/// The relative scroll of box `focus` of `n`. Boxes differ in height, so
/// it is close, not exact.
pub fn scroll_y(focus: usize, n: usize) -> f32 {
    if n < 2 {
        return 0.0;
    }
    focus.min(n - 1) as f32 / (n - 1) as f32
}

pub fn dirty(e: &EditorState) -> bool {
    match &e.content {
        Content::Hymn(h) => h.boxes.iter().zip(&h.clean).any(|(b, c)| b.text() != *c),
    }
}

/// The window title: "Edit hymn 150 · Title".
pub fn title(app: &App, e: &EditorState) -> String {
    let s = &app.core.strings;
    let path = e.hymn().map(|h| &h.hymn);
    let hymn = path.and_then(|p| app.core.searcher.as_ref()?.hymn_at(p));
    match hymn {
        Some(h) => match &h.number {
            Some(n) => format!("{} {n} · {}", s.editor_hymn_title, h.title),
            None => format!("{} · {}", s.editor_hymn_title, h.title),
        },
        None => s.editor_hymn_title.clone(),
    }
}

/// The operator window was asked to close. True when the editor took the
/// question and the app must not quit.
pub fn holds_quit(app: &mut App) -> bool {
    match &mut app.editor {
        Some(e) if dirty(e) => {
            e.ask = Some(Ask::Quit);
            true
        }
        _ => false,
    }
}

/// Close a clean editor. A changed one asks first. A running save is
/// never cut off.
fn ask_close(app: &mut App) -> Task<Msg> {
    match &mut app.editor {
        Some(e) if e.saving => Task::none(),
        Some(e) if dirty(e) => {
            e.ask = Some(Ask::Close);
            Task::none()
        }
        Some(_) => close(app),
        None => Task::none(),
    }
}

/// Drop the editor and its window. After `Ask::Quit` Lumen quits too.
/// A worked save ends here as well.
pub fn close(app: &mut App) -> Task<Msg> {
    let Some(e) = app.editor.take() else {
        return Task::none();
    };
    if matches!(e.ask, Some(Ask::Quit)) {
        return app.quit();
    }
    window::close(e.window)
}

pub fn update(app: &mut App, msg: EditorMsg) -> Task<Msg> {
    match msg {
        EditorMsg::OpenHymn(path, slide) => return open_hymn(app, &path, slide),
        EditorMsg::Edit(i, action) => {
            if let Some(e) = &mut app.editor
                && let Some(h) = e.hymn_mut()
                && let Some(b) = h.boxes.get_mut(i)
            {
                let edit = action.is_edit();
                b.perform(action);
                h.focus = i;
                // The save error stays until the next edit.
                if edit {
                    e.error = None;
                }
            }
        }
        EditorMsg::CloseAsked | EditorMsg::Cancel => return ask_close(app),
        EditorMsg::Keep => {
            if let Some(e) = &mut app.editor {
                e.ask = None;
            }
        }
        EditorMsg::Discard if app.editor.as_ref().is_some_and(|e| e.saving) => {}
        EditorMsg::Discard => return close(app),
        // The question stays so a worked save closes through `close` and
        // quits after `Ask::Quit`. A failed save keeps the editor open.
        EditorMsg::SaveAndClose => return update(app, EditorMsg::Save),
        // A press outside a focused `text_editor` unfocuses it and leaves
        // its cursor in the content. So the letter goes in at that cursor
        // and a focus operation gives the box its focus back.
        EditorMsg::Letter(c) => {
            if let Some(e) = &mut app.editor
                && let Some(h) = e.hymn_mut()
                && let Some(b) = h.boxes.get_mut(h.focus)
            {
                b.perform(text_editor::Action::Edit(text_editor::Edit::Insert(c)));
                let focus = h.focus;
                e.error = None;
                return operation::focus(box_id(focus));
            }
        }
        // `text_editor` types no tab, a tab is a control character.
        EditorMsg::Focus(forward) => {
            if let Some(h) = app.editor.as_mut().and_then(EditorState::hymn_mut)
                && !h.boxes.is_empty()
            {
                let n = h.boxes.len();
                let step = if forward { 1 } else { n - 1 };
                h.focus = (h.focus + step) % n;
                return operation::focus(box_id(h.focus));
            }
        }
        EditorMsg::Save => return save(app),
        EditorMsg::Saved(r) => {
            let fmt = app.core.strings.saved_toast_fmt.clone();
            return done(app, r, &fmt);
        }
        EditorMsg::ResetAsk => {
            let fixed = app
                .editor
                .as_ref()
                .and_then(EditorState::hymn)
                .is_some_and(|h| {
                    app.core
                        .searcher
                        .as_ref()
                        .is_some_and(|s| s.is_edited(&h.hymn))
                });
            if let Some(e) = &mut app.editor
                && fixed
                && !e.saving
            {
                e.ask = Some(Ask::Reset);
            }
        }
        EditorMsg::Reset => return reset(app),
        EditorMsg::ResetDone(r) => {
            let fmt = app.core.strings.restored_toast_fmt.clone();
            return done(app, r, &fmt);
        }
    }
    Task::none()
}

/// Why a save was refused, in the app language. A disk error keeps the
/// text of the system.
pub fn save_error(s: &Strings, e: &SaveError) -> String {
    match e {
        SaveError::Empty(_) => s.editor_empty_slide.clone(),
        SaveError::Structure(i) => s.editor_structure_fmt.replace("{}", &i.to_string()),
        SaveError::Io(e) => e.clone(),
    }
}

/// The hymn of the editor, its library and the fix it shows, as the
/// workers need them.
fn source(app: &App, path: &Path) -> Option<(Hymn, Library, Option<PathBuf>)> {
    let searcher = app.core.searcher.as_ref()?;
    let hymn = searcher.hymn_at(path)?;
    let lib = app
        .core
        .cfg
        .libraries
        .iter()
        .find(|l| l.name == hymn.library)?;
    let linked = searcher.fix_of(path).map(Path::to_path_buf);
    Some((hymn.clone(), lib.clone(), linked))
}

fn save(app: &mut App) -> Task<Msg> {
    let Some(e) = &app.editor else {
        return Task::none();
    };
    if e.saving || !dirty(e) {
        return Task::none();
    }
    let Some(h) = e.hymn() else {
        return Task::none();
    };
    let found = source(app, &h.hymn);
    let edits_dir = app.core.paths.edits_dir.clone();
    let strings = app.core.strings.clone();
    let Some(e) = &mut app.editor else {
        return Task::none();
    };
    let Some((hymn, lib, linked)) = found else {
        e.error = Some(strings.editor_not_indexed);
        return Task::none();
    };
    let Some(h) = e.hymn_mut() else {
        return Task::none();
    };
    let texts: Vec<String> = h.boxes.iter().map(text_editor::Content::text).collect();
    let applied = edits::apply(&mut h.draft, &texts);
    let draft = h.draft.clone();
    if let Err(err) = applied {
        e.error = Some(save_error(&strings, &err));
        return Task::none();
    }
    e.saving = true;
    e.error = None;
    workers::editor_save(edits_dir, lib, hymn, draft, linked, strings)
}

fn reset(app: &mut App) -> Task<Msg> {
    let Some(e) = &app.editor else {
        return Task::none();
    };
    let Some(h) = e.hymn().filter(|_| !e.saving) else {
        return Task::none();
    };
    let path = h.hymn.clone();
    let found = source(app, &path);
    let edits_dir = app.core.paths.edits_dir.clone();
    let missing = app.core.strings.editor_no_fix.clone();
    let Some(e) = &mut app.editor else {
        return Task::none();
    };
    e.ask = None;
    let Some((_, lib, linked)) = found else {
        e.error = Some(app.core.strings.editor_not_indexed.clone());
        return Task::none();
    };
    e.saving = true;
    e.error = None;
    workers::editor_reset(edits_dir, lib, path, linked, missing)
}

/// A save or a reset landed. A worked one closes the editor, shows `toast`
/// in the top bar and reindexes so the fix shows everywhere.
fn done(app: &mut App, r: Result<(), String>, toast: &str) -> Task<Msg> {
    let Some(e) = &mut app.editor else {
        // The fix is on disk, so it must show even with no editor left.
        return match r {
            Ok(()) => workers::reindex(&mut app.core),
            Err(_) => Task::none(),
        };
    };
    e.saving = false;
    if let Err(err) = r {
        // A failed save after the quit question keeps Lumen open, so the
        // footer drops the question and shows the error.
        e.ask = None;
        e.error = Some(err);
        return Task::none();
    }
    let Some(hymn) = e.hymn().map(|h| h.hymn.clone()) else {
        return close(app);
    };
    let name = app
        .core
        .searcher
        .as_ref()
        .and_then(|s| s.hymn_at(&hymn))
        .map(|h| h.number.clone().unwrap_or_else(|| h.title.clone()))
        .unwrap_or_default();
    let chip = program::show_toast(
        app,
        program::ToastKind::Added,
        toast.replace("{}", &name),
        program::ADDED_TOAST_SECS,
    );
    let reindex = workers::reindex(&mut app.core);
    app.present.live_swap = Some((app.core.index_gen, hymn));
    Task::batch([chip, reindex, close(app)])
}

fn open_hymn(app: &mut App, path: &Path, slide: usize) -> Task<Msg> {
    if let Some(e) = &mut app.editor
        && dirty(e)
    {
        e.busy_until = Some(Instant::now() + BUSY_FOR);
        return window::gain_focus(e.window);
    }
    let Some(hymn) = app.core.searcher.as_ref().and_then(|s| s.hymn_at(path)) else {
        log::warn!("edit: {} is not indexed", path.display());
        return Task::none();
    };
    if edits::lossy(hymn) {
        app.status.notice = Some(app.core.strings.editor_lossy.clone());
        return Task::none();
    }
    let Some(lib) = app
        .core
        .cfg
        .libraries
        .iter()
        .find(|l| l.name == hymn.library)
    else {
        log::warn!("edit: no library {} for {}", hymn.library, path.display());
        return Task::none();
    };
    let draft = match edits::load(
        &app.core.paths.edits_dir,
        lib,
        hymn,
        app.core.searcher.as_ref().and_then(|s| s.fix_of(path)),
    ) {
        Ok(d) => d,
        Err(e) => {
            log::warn!("edit: loading {} failed: {e:#}", path.display());
            app.status.notice = Some(format!("{e:#}"));
            return Task::none();
        }
    };
    let boxes: Vec<_> = edits::boxes(&draft)
        .iter()
        .map(|b| text_editor::Content::with_text(&b.text))
        .collect();
    let clean = boxes.iter().map(text_editor::Content::text).collect();
    // A title slide has no box, so it lands on the first one.
    let focus = draft.box_of.get(slide).copied().flatten().unwrap_or(0);
    let (window, task) = match &app.editor {
        Some(e) => (e.window, window::gain_focus(e.window)),
        None => {
            let (id, open) = window::open(settings(app));
            (id, open.discard())
        }
    };
    let n = boxes.len();
    let task = task
        .chain(operation::focus(box_id(focus)))
        .chain(operation::snap_to(
            boxes_scroll_id(),
            RelativeOffset {
                x: 0.0,
                y: scroll_y(focus, n),
            },
        ));
    app.editor = Some(EditorState {
        window,
        content: Content::Hymn(HymnEdit {
            hymn: path.to_path_buf(),
            draft,
            boxes,
            clean,
            focus,
        }),
        saving: false,
        error: None,
        ask: None,
        busy_until: None,
    });
    task
}

/// Next to the operator window. Centered could put it on a projector.
fn settings(app: &App) -> window::Settings {
    let position = match app.window_geom {
        Some(g) => window::Position::Specific(Point::new(g.x + 40.0, g.y + 40.0)),
        None => window::Position::Default,
    };
    window::Settings {
        size: Size::new(640.0, 720.0),
        min_size: Some(Size::new(520.0, 480.0)),
        position,
        exit_on_close_request: false,
        ..window::Settings::default()
    }
}
