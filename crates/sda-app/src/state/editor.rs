//! The editor window. One at a time. It edits the text of one hymn and
//! stores the result as a local fix, or it edits one text slide of the
//! program.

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
use sda_core::program::{Look, Point as ProgramPoint};
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use sda_core::richtext::Block;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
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
    Text(TextEdit),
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

/// One text slide of the program.
pub struct TextEdit {
    /// The deck item this edits. `None` for a slide that is not added yet.
    pub item: Option<u64>,
    pub title: text_editor::Content,
    pub body: text_editor::Content,
    pub title_block: Block,
    pub body_block: Block,
    pub look: Look,
    /// The point as it was loaded, to tell if something changed.
    pub clean: ProgramPoint,
    /// True when the cursor was last in the title.
    pub in_title: bool,
    /// The point left the open program while the editor was open.
    pub gone: bool,
    /// The picture of `look` is not on disk. Set on events, read by views.
    pub picture_gone: bool,
    /// The resolved preview slide and the blocks and theme it was made of,
    /// so the renderer sees one `Arc` and keeps its text.
    preview: Box<Mutex<Option<PreviewCache>>>,
}

/// The blocks and the theme key of the preview slide, and the slide.
type PreviewCache = ((Block, Block, u64), Arc<ResolvedSlide>);

impl TextEdit {
    /// The point the boxes and the look make now.
    pub fn point(&self) -> ProgramPoint {
        ProgramPoint::Text {
            title: self.title_block.clone(),
            body: self.body_block.clone(),
            look: self.look.clone(),
        }
    }

    /// Both boxes hold no text.
    pub fn is_empty(&self) -> bool {
        self.title_block.text.trim().is_empty() && self.body_block.text.trim().is_empty()
    }

    /// The box with the cursor and its block.
    fn active(&mut self) -> (&mut text_editor::Content, &mut Block) {
        if self.in_title {
            (&mut self.title, &mut self.title_block)
        } else {
            (&mut self.body, &mut self.body_block)
        }
    }
}

impl EditorState {
    pub fn hymn(&self) -> Option<&HymnEdit> {
        match &self.content {
            Content::Hymn(h) => Some(h),
            Content::Text(_) => None,
        }
    }

    fn hymn_mut(&mut self) -> Option<&mut HymnEdit> {
        match &mut self.content {
            Content::Hymn(h) => Some(h),
            Content::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&TextEdit> {
        match &self.content {
            Content::Text(t) => Some(t),
            Content::Hymn(_) => None,
        }
    }

    pub(crate) fn text_mut(&mut self) -> Option<&mut TextEdit> {
        match &mut self.content {
            Content::Text(t) => Some(t),
            Content::Hymn(_) => None,
        }
    }
}

/// The selected characters of `c` as offsets into `c.text()`. `None` with
/// no selection. The cursor columns of Iced count bytes of their line.
pub fn selection(c: &text_editor::Content) -> Option<Range<usize>> {
    let cursor = c.cursor();
    let anchor = cursor.selection?;
    let lines: Vec<_> = c.lines().collect();
    // The first character of each line, as `Content::text` joins them.
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for (i, line) in lines.iter().enumerate() {
        starts.push(at);
        let ending = match line.ending {
            text_editor::LineEnding::None if i + 1 < lines.len() => {
                text_editor::LineEnding::default()
            }
            e => e,
        };
        at += line.text.chars().count() + ending.as_str().chars().count();
    }
    let offset = |p: text_editor::Position| {
        let line = &lines.get(p.line)?.text;
        let col = line.get(..p.column).unwrap_or(line).chars().count();
        Some(starts[p.line] + col)
    };
    let (a, b) = (offset(anchor)?, offset(cursor.position)?);
    let (lo, hi) = (a.min(b), a.max(b));
    let picked: Vec<char> = c.selection()?.chars().collect();
    let n = picked.len();
    if n == 0 {
        return None;
    }
    if hi - lo == n {
        return Some(lo..hi);
    }
    // A word or a line selection reaches past both ends, so find the
    // selected text around them.
    let chars: Vec<char> = c.text().chars().collect();
    (hi.saturating_sub(n)..=lo)
        .find(|s| chars.get(*s..s + n) == Some(&picked[..]))
        .map(|s| s..s + n)
        .or(Some(lo..hi).filter(|r| !r.is_empty()))
}

/// The widget id of the title box of a text slide.
pub fn title_id() -> widget::Id {
    widget::Id::new("editor_text_title")
}

/// The widget id of the body box of a text slide.
pub fn body_id() -> widget::Id {
    widget::Id::new("editor_text_body")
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
/// A text slide follows the app language.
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
        Content::Text(t) => t.point() != t.clean,
    }
}

/// True when Save may run: a changed text slide with some text that is
/// still in the open program, or a new one from the add box.
pub fn can_save_text(t: &TextEdit) -> bool {
    !t.gone && !t.is_empty() && (t.item.is_none() || t.point() != t.clean)
}

/// The window title: "Edit hymn 150 · Title".
pub fn title(app: &App, e: &EditorState) -> String {
    let s = &app.core.strings;
    if let Some(t) = e.text() {
        return t
            .point()
            .text_title()
            .map_or_else(|| s.text_editor_title.clone(), str::to_string);
    }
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
    let text = app.editor.as_ref().is_some_and(|e| e.text().is_some());
    match msg {
        EditorMsg::OpenHymn(path, slide) => return open_hymn(app, &path, slide),
        EditorMsg::NewText(title) => return open_text(app, None, ProgramPoint::text(&title)),
        EditorMsg::OpenText(id) => {
            let deck = &app.program.deck;
            let point = deck.index_of(id).map(|i| deck.items()[i].point.clone());
            if let Some(point @ ProgramPoint::Text { .. }) = point {
                return open_text(app, Some(id), point);
            }
        }
        EditorMsg::LookPicture => return choose_picture(),
        m @ (EditorMsg::TitleEdit(_)
        | EditorMsg::BodyEdit(_)
        | EditorMsg::Bold
        | EditorMsg::Color(_)
        | EditorMsg::Plain
        | EditorMsg::LookLive
        | EditorMsg::LookTheme(_)
        | EditorMsg::PictureChosen(_)) => return text_update(app, m),
        m @ (EditorMsg::Letter(_) | EditorMsg::Focus(_)) if text => return text_update(app, m),
        EditorMsg::Save if text => return save_text(app),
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

/// The messages of a text slide. Each edit gives its block the new text,
/// so the spans follow the words they style.
fn text_update(app: &mut App, msg: EditorMsg) -> Task<Msg> {
    let Some(e) = app.editor.as_mut() else {
        return Task::none();
    };
    e.error = None;
    let Some(t) = e.text_mut() else {
        return Task::none();
    };
    match msg {
        EditorMsg::TitleEdit(a) => edit_box(t, true, a),
        EditorMsg::BodyEdit(a) => edit_box(t, false, a),
        EditorMsg::Letter(ch) => {
            let (c, b) = t.active();
            c.perform(text_editor::Action::Edit(text_editor::Edit::Insert(ch)));
            b.retext(&c.text());
            return focus_text(t);
        }
        EditorMsg::Focus(_) => {
            t.in_title = !t.in_title;
            return focus_text(t);
        }
        EditorMsg::Bold => {
            restyle(t, |b, r| {
                let on = !b.all_bold(r.clone());
                b.set_bold(r, on);
            });
            return focus_text(t);
        }
        EditorMsg::Color(c) => {
            restyle(t, |b, r| b.set_color(r, Some(c)));
            return focus_text(t);
        }
        EditorMsg::Plain => {
            restyle(t, Block::clear);
            return focus_text(t);
        }
        EditorMsg::LookLive => t.look = Look::LiveTheme,
        EditorMsg::LookTheme(name) => {
            t.look = Look::Theme { name };
            return load_preview(app);
        }
        EditorMsg::PictureChosen(Some(path))
            if sda_core::media::kind_of(&path) == Some(sda_core::media::Kind::Image) =>
        {
            t.look = Look::Picture { path };
            t.picture_gone = program::picture_gone(&t.look);
            return load_preview(app);
        }
        _ => {}
    }
    Task::none()
}

/// Decode the picture the editor preview shows over.
fn load_preview(app: &mut App) -> Task<Msg> {
    match app.editor.as_ref().and_then(EditorState::text) {
        Some(t) => {
            let (look, gone) = (t.look.clone(), t.picture_gone);
            program::load_look(app, &look, gone)
        }
        None => Task::none(),
    }
}

/// The theme the editor preview draws under: the look, else the live theme.
pub fn preview_theme(app: &App, t: &TextEdit) -> sda_core::theme::Theme {
    program::look_theme_as(app, &t.look, t.picture_gone)
        .0
        .unwrap_or_else(|| app.live.theme.clone())
}

/// The slide of the editor resolved under `preview_theme`. The same `Arc`
/// comes back until the text, the look or the theme changes.
pub fn preview_slide(app: &App, t: &TextEdit) -> Option<Arc<ResolvedSlide>> {
    let theme = preview_theme(app, t);
    let key = (
        t.title_block.clone(),
        t.body_block.clone(),
        theme.cache_key(),
    );
    let mut cache = t.preview.lock().ok()?;
    if let Some((k, slide)) = cache.as_ref()
        && *k == key
    {
        return Some(slide.clone());
    }
    let page = SlideContent::Text {
        title: key.0.clone(),
        body: key.1.clone(),
    };
    let slide = Arc::new(resolve(&theme, &page, None)?);
    *cache = Some((key, slide.clone()));
    Some(slide)
}

/// The frame the editor preview draws.
pub fn preview_scene(app: &App, t: &TextEdit) -> Option<Arc<sda_render::Scene>> {
    let slide = preview_slide(app, t)?;
    let theme = preview_theme(app, t);
    Some(crate::state::present::still(
        &theme,
        program::preview_bitmaps(app, &theme),
        sda_render::Layer::Text(slide),
        (1280, 720),
    ))
}

fn edit_box(t: &mut TextEdit, title: bool, action: text_editor::Action) {
    use text_editor::{Action, Edit};
    let action = match action {
        // The title is one line.
        Action::Edit(Edit::Enter) if title => return,
        Action::Edit(Edit::Paste(p)) if title => {
            Action::Edit(Edit::Paste(Arc::new(p.replace(['\r', '\n'], " "))))
        }
        a => a,
    };
    if !matches!(action, Action::Scroll { .. }) {
        t.in_title = title;
    }
    let (c, b) = if title {
        (&mut t.title, &mut t.title_block)
    } else {
        (&mut t.body, &mut t.body_block)
    };
    c.perform(action);
    b.retext(&c.text());
}

/// Run `f` on the selection of the box with the cursor, or on all of it
/// when nothing is selected.
fn restyle(t: &mut TextEdit, f: impl FnOnce(&mut Block, Range<usize>)) {
    let (c, b) = t.active();
    let r = selection(c).unwrap_or(0..b.text.chars().count());
    f(b, r);
}

/// A button press took the focus, so the box with the cursor gets it back.
fn focus_text(t: &TextEdit) -> Task<Msg> {
    operation::focus(if t.in_title { title_id() } else { body_id() })
}

fn choose_picture() -> Task<Msg> {
    Task::perform(
        async {
            rfd::AsyncFileDialog::new()
                .pick_file()
                .await
                .map(|h| h.path().to_path_buf())
        },
        |p| Msg::Editor(EditorMsg::PictureChosen(p)),
    )
}

/// Add a new slide after the selected row, or put the edited one in place.
fn save_text(app: &mut App) -> Task<Msg> {
    let Some(t) = app.editor.as_ref().and_then(EditorState::text) else {
        return Task::none();
    };
    if !can_save_text(t) {
        return Task::none();
    }
    let (item, point) = (t.item, t.point());
    let done = match item {
        Some(id) => {
            program::set_text(app, id, point);
            Task::none()
        }
        None => program::add_points(app, vec![point]),
    };
    Task::batch([done, close(app)])
}

/// Mark a text slide whose point left the open program. It stays marked,
/// a point that comes back by undo is a new item.
pub fn check_gone(app: &mut App) {
    let deck = &app.program.deck;
    if let Some(t) = app.editor.as_mut().and_then(EditorState::text_mut)
        && let Some(id) = t.item
        && deck.index_of(id).is_none()
    {
        t.gone = true;
    }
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
    let Some(e) = app.editor.as_mut().filter(|e| e.hymn().is_some()) else {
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
    let hymn = e.hymn().map(|h| h.hymn.clone()).unwrap_or_default();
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

/// A changed editor or one whose save or reset runs keeps its content. It
/// says so and takes the focus. `None` when a new open may go ahead.
fn refuse_open(app: &mut App) -> Option<Task<Msg>> {
    let e = app.editor.as_mut().filter(|e| e.saving || dirty(e))?;
    e.busy_until = Some(Instant::now() + BUSY_FOR);
    Some(window::gain_focus(e.window))
}

fn open_hymn(app: &mut App, path: &Path, slide: usize) -> Task<Msg> {
    if let Some(busy) = refuse_open(app) {
        return busy;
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
    let (window, task) = window_for(app, false);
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

fn open_text(app: &mut App, item: Option<u64>, point: ProgramPoint) -> Task<Msg> {
    if let Some(busy) = refuse_open(app) {
        return busy;
    }
    let ProgramPoint::Text { title, body, look } = &point else {
        return Task::none();
    };
    // A new slide counts as changed once it holds text.
    let clean = match item {
        Some(_) => point.clone(),
        None => ProgramPoint::text(""),
    };
    let in_title = item.is_none() && title.text.is_empty();
    let edit = TextEdit {
        item,
        title: text_editor::Content::with_text(&title.text),
        body: text_editor::Content::with_text(&body.text),
        title_block: title.clone(),
        body_block: body.clone(),
        look: look.clone(),
        clean,
        in_title,
        gone: false,
        picture_gone: program::picture_gone(look),
        preview: Box::default(),
    };
    let (window, task) = window_for(app, true);
    let task = task.chain(focus_text(&edit));
    let decode = program::load_look(app, &edit.look, edit.picture_gone);
    app.editor = Some(EditorState {
        window,
        content: Content::Text(edit),
        saving: false,
        error: None,
        ask: None,
        busy_until: None,
    });
    Task::batch([task, decode])
}

/// The window for a hymn or a text slide. An open one is reused and takes
/// the size of the other kind.
fn window_for(app: &App, text: bool) -> (window::Id, Task<Msg>) {
    let (size, min) = if text {
        (Size::new(860.0, 620.0), Size::new(720.0, 520.0))
    } else {
        (Size::new(640.0, 720.0), Size::new(520.0, 480.0))
    };
    match &app.editor {
        Some(e) if e.text().is_some() != text => {
            let fit = Task::batch([
                window::set_min_size(e.window, Some(min)),
                window::resize(e.window, size),
            ]);
            (e.window, fit.chain(window::gain_focus(e.window)))
        }
        Some(e) => (e.window, window::gain_focus(e.window)),
        None => {
            let (id, open) = window::open(settings(app, size, min));
            (id, open.discard())
        }
    }
}

/// Next to the operator window. Centered could put it on a projector.
fn settings(app: &App, size: Size, min: Size) -> window::Settings {
    let position = match app.window_geom {
        Some(g) => window::Position::Specific(Point::new(g.x + 40.0, g.y + 40.0)),
        None => window::Position::Default,
    };
    window::Settings {
        size,
        min_size: Some(min),
        position,
        exit_on_close_request: false,
        ..window::Settings::default()
    }
}
