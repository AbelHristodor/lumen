//! Keyboard shortcuts. One table is the whole truth: `filter` maps key
//! presses to messages from it, buttons show its key labels through `hint`,
//! and the shortcut sheet lists it. Runs on every event the widgets did not
//! capture, so nothing fires while a text field has focus. Escape, modifier
//! changes, and left button releases are forwarded before the captured
//! check: Escape so it clears the Bible search while the field has focus,
//! Cmd L on the Program tab so it works in the add box, the others as `Msg::Modifiers` and a `Release` for the row drag of the tab.
//! Events of the editor window never reach the table. That window has its
//! own few keys, so nothing typed there moves the projector.

use crate::msg::{BibleMsg, EditorMsg, Msg, ProgramMsg, Tab, TourMsg};
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::{Event, event, window};
use sda_core::i18n::Strings;

/// What a shortcut does. `filter` turns it into a `Msg` for the current tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tabs,
    FocusSearch,
    Projector,
    Present,
    Clear,
    Stop,
    Next,
    /// Space. Pauses a live video, else the next slide.
    Space,
    Prev,
    /// Go live on the next or the previous point of the program.
    NextPoint,
    PrevPoint,
    Blank,
    Jump,
    Up,
    Down,
    /// Move the selected deck item up or down.
    ItemUp,
    ItemDown,
    /// Remove the selected deck item.
    Remove,
    /// Bring back the last removed point.
    Undo,
    AddFiles,
    /// Open or close the program menu.
    ProgramMenu,
    NewProgram,
    /// Rename the open program.
    Rename,
    /// Empty the open program. It asks first.
    ClearProgram,
    /// Move the add box to the next hymnal.
    NextHymnal,
    PreviewPrev,
    PreviewNext,
    AddToProgram,
    Sheet,
}

/// The key half of a shortcut. `Digit` stands for 1 to 9 and `TabDigit`
/// for 1 to 5, both listed once in the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyDef {
    Char(&'static str),
    Named(Named),
    Digit,
    TabDigit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Everywhere,
    /// The tabs with a list the arrows move in: Program and Hymns.
    Lists,
    /// The tabs whose preview steps with the bracket keys: Bible and Program.
    Preview,
    Program,
    /// The tabs that present content: Program, Hymns, Bible.
    Content,
    /// The tabs points come from: Hymns and Bible.
    Sources,
}

impl Scope {
    fn covers(self, tab: Tab) -> bool {
        match self {
            Scope::Everywhere => true,
            Scope::Lists => matches!(tab, Tab::Program | Tab::Hymns),
            Scope::Preview => matches!(tab, Tab::Bible | Tab::Program),
            Scope::Program => tab == Tab::Program,
            Scope::Content => matches!(tab, Tab::Program | Tab::Hymns | Tab::Bible),
            Scope::Sources => matches!(tab, Tab::Hymns | Tab::Bible),
        }
    }
}

pub struct Shortcut {
    pub action: Action,
    key: KeyDef,
    /// Needs Cmd on macOS, Ctrl elsewhere.
    cmd: bool,
    pub scope: Scope,
}

const fn sc(action: Action, key: KeyDef, cmd: bool, scope: Scope) -> Shortcut {
    Shortcut {
        action,
        key,
        cmd,
        scope,
    }
}

/// Every shortcut, in the order the sheet shows them.
pub const TABLE: &[Shortcut] = &[
    sc(Action::Tabs, KeyDef::TabDigit, true, Scope::Everywhere),
    sc(
        Action::FocusSearch,
        KeyDef::Char("k"),
        true,
        Scope::Everywhere,
    ),
    sc(
        Action::FocusSearch,
        KeyDef::Char("f"),
        true,
        Scope::Everywhere,
    ),
    sc(
        Action::Present,
        KeyDef::Named(Named::Enter),
        false,
        Scope::Content,
    ),
    sc(
        Action::Clear,
        KeyDef::Named(Named::Escape),
        false,
        Scope::Everywhere,
    ),
    sc(
        Action::Next,
        KeyDef::Named(Named::ArrowRight),
        false,
        Scope::Everywhere,
    ),
    sc(
        Action::Space,
        KeyDef::Named(Named::Space),
        false,
        Scope::Everywhere,
    ),
    sc(
        Action::Prev,
        KeyDef::Named(Named::ArrowLeft),
        false,
        Scope::Everywhere,
    ),
    sc(
        Action::NextPoint,
        KeyDef::Named(Named::ArrowRight),
        true,
        Scope::Everywhere,
    ),
    sc(
        Action::PrevPoint,
        KeyDef::Named(Named::ArrowLeft),
        true,
        Scope::Everywhere,
    ),
    sc(Action::Blank, KeyDef::Char("b"), false, Scope::Everywhere),
    sc(Action::Stop, KeyDef::Char("."), true, Scope::Everywhere),
    sc(
        Action::Projector,
        KeyDef::Char("o"),
        true,
        Scope::Everywhere,
    ),
    sc(Action::Jump, KeyDef::Digit, false, Scope::Everywhere),
    sc(
        Action::Up,
        KeyDef::Named(Named::ArrowUp),
        false,
        Scope::Lists,
    ),
    sc(
        Action::Down,
        KeyDef::Named(Named::ArrowDown),
        false,
        Scope::Lists,
    ),
    sc(
        Action::ItemUp,
        KeyDef::Named(Named::ArrowUp),
        true,
        Scope::Program,
    ),
    sc(
        Action::ItemDown,
        KeyDef::Named(Named::ArrowDown),
        true,
        Scope::Program,
    ),
    sc(
        Action::Remove,
        KeyDef::Named(Named::Delete),
        false,
        Scope::Program,
    ),
    sc(
        Action::Remove,
        KeyDef::Named(Named::Backspace),
        false,
        Scope::Program,
    ),
    sc(
        Action::ClearProgram,
        KeyDef::Named(Named::Backspace),
        true,
        Scope::Program,
    ),
    sc(Action::Undo, KeyDef::Char("z"), true, Scope::Program),
    sc(Action::AddFiles, KeyDef::Char("i"), true, Scope::Program),
    sc(Action::ProgramMenu, KeyDef::Char("p"), true, Scope::Program),
    sc(Action::NewProgram, KeyDef::Char("n"), true, Scope::Program),
    sc(
        Action::Rename,
        KeyDef::Named(Named::F2),
        false,
        Scope::Program,
    ),
    // Not Option H: on macOS that types a letter into the focused field.
    sc(Action::NextHymnal, KeyDef::Char("l"), true, Scope::Program),
    sc(
        Action::PreviewPrev,
        KeyDef::Char("["),
        false,
        Scope::Preview,
    ),
    sc(
        Action::PreviewNext,
        KeyDef::Char("]"),
        false,
        Scope::Preview,
    ),
    sc(
        Action::AddToProgram,
        KeyDef::Named(Named::Enter),
        true,
        Scope::Sources,
    ),
    sc(Action::Sheet, KeyDef::Char("/"), true, Scope::Everywhere),
];

/// Map a key press to a message on `tab`. `editor` is the editor window,
/// when one is open.
pub fn filter(
    event: Event,
    status: event::Status,
    id: window::Id,
    tab: Tab,
    editor: Option<window::Id>,
) -> Option<Msg> {
    if editor == Some(id) {
        return editor_key(event);
    }
    if let Event::Keyboard(keyboard::Event::ModifiersChanged(m)) = event {
        return Some(Msg::Modifiers(m));
    }
    // A release can land outside every row. It must still end a drag. Both
    // messages do nothing when no drag runs.
    if let Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) = event {
        return Some(if tab == Tab::Program {
            Msg::Program(ProgramMsg::Release)
        } else {
            Msg::Bible(BibleMsg::Release)
        });
    }
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    let escape = matches!(key, Key::Named(Named::Escape));
    // The next hymnal key works while the add box has the focus.
    let hymnal = tab == Tab::Program
        && modifiers.command()
        && matches!(key.as_ref(), Key::Character(c) if c.eq_ignore_ascii_case("l"));
    if status == event::Status::Captured && !escape && !hymnal {
        return None;
    }
    let cmd = modifiers.command();
    let key = key.as_ref();
    let digit = |max: usize| match key {
        Key::Character(d) => d.parse::<usize>().ok().filter(|n| (1..=max).contains(n)),
        _ => None,
    };
    for s in TABLE {
        if s.cmd != cmd || !s.scope.covers(tab) {
            continue;
        }
        let hit = match s.key {
            KeyDef::Char(c) => matches!(key, Key::Character(k) if k.eq_ignore_ascii_case(c)),
            KeyDef::Named(n) => key == Key::Named(n),
            KeyDef::Digit => digit(9).is_some(),
            KeyDef::TabDigit => digit(5).is_some(),
        };
        if !hit {
            continue;
        }
        return Some(match s.action {
            Action::Tabs => Msg::Tab(Tab::nth(digit(5).unwrap_or(1) - 1)),
            Action::Jump => Msg::LiveJump(digit(9).unwrap_or(1)),
            a => message(a, tab),
        });
    }
    None
}

/// What `App::subscription` calls for every event. While the tour is open
/// only its own keys pass, so nothing moves the projector. The editor
/// window keeps its keys.
pub fn route(
    event: Event,
    status: event::Status,
    id: window::Id,
    tab: Tab,
    editor: Option<window::Id>,
    tour: bool,
) -> Option<Msg> {
    if !tour || editor == Some(id) {
        return filter(event, status, id, tab, editor);
    }
    let key = match event {
        Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => return Some(Msg::Modifiers(m)),
        Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => key,
        _ => return None,
    };
    let msg = match key {
        Key::Named(Named::ArrowRight | Named::Enter | Named::Space) => TourMsg::Next,
        Key::Named(Named::ArrowLeft) => TourMsg::Back,
        Key::Named(Named::Escape) => TourMsg::Close,
        _ => return None,
    };
    Some(Msg::Tour(msg))
}

impl Shortcut {
    /// A key press that matches this row. Tests use it to walk the table.
    #[doc(hidden)]
    pub fn press(&self) -> Event {
        let key = match self.key {
            KeyDef::Char(c) => Key::Character(c.into()),
            KeyDef::Named(n) => Key::Named(n),
            KeyDef::Digit | KeyDef::TabDigit => Key::Character("1".into()),
        };
        let modifiers = if self.cmd {
            keyboard::Modifiers::COMMAND
        } else {
            keyboard::Modifiers::default()
        };
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }
}

/// The keys of the editor window. They work while a box has the focus, so
/// the captured status does not matter. Every other event is dropped.
fn editor_key(event: Event) -> Option<Msg> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    let cmd = modifiers.command();
    let msg = match key.as_ref() {
        Key::Named(Named::Escape) => EditorMsg::Cancel,
        Key::Named(Named::Tab) if !cmd => EditorMsg::Focus(!modifiers.shift()),
        Key::Character(c) if cmd && c.eq_ignore_ascii_case("s") => EditorMsg::Save,
        Key::Character(c) if cmd && c.eq_ignore_ascii_case("w") => EditorMsg::CloseAsked,
        Key::Character(c) if cmd && c.eq_ignore_ascii_case("b") => EditorMsg::Bold,
        _ => return None,
    };
    Some(Msg::Editor(msg))
}

/// The message an action sends on `tab`. `Tabs` and `Jump` carry a digit
/// and are built in `filter`, here they take the first one.
pub fn message(action: Action, tab: Tab) -> Msg {
    match action {
        Action::FocusSearch => Msg::FocusSearch,
        Action::Projector => Msg::ProjectorToggle,
        Action::Present if tab == Tab::Bible => Msg::Bible(BibleMsg::Present),
        Action::Present if tab == Tab::Program => Msg::Program(ProgramMsg::GoLive),
        Action::Present => Msg::GoLive,
        Action::Clear => Msg::Clear,
        Action::Stop => Msg::LiveStop,
        Action::Next => Msg::LiveNext,
        Action::Space => Msg::LiveSpace,
        Action::Prev => Msg::LivePrev,
        Action::NextPoint => Msg::Program(ProgramMsg::NextPoint),
        Action::PrevPoint => Msg::Program(ProgramMsg::PrevPoint),
        Action::Blank => Msg::LiveBlank,
        Action::Up if tab == Tab::Program => Msg::Program(ProgramMsg::MoveSelection(-1)),
        Action::Down if tab == Tab::Program => Msg::Program(ProgramMsg::MoveSelection(1)),
        Action::Up => Msg::MoveSelection(-1),
        Action::Down => Msg::MoveSelection(1),
        Action::ItemUp => Msg::Program(ProgramMsg::MoveSelected(-1)),
        Action::ItemDown => Msg::Program(ProgramMsg::MoveSelected(1)),
        Action::Remove => Msg::Program(ProgramMsg::RemoveSelected),
        Action::Undo => Msg::Program(ProgramMsg::Undo),
        Action::AddFiles => Msg::Program(ProgramMsg::Add),
        Action::ProgramMenu => Msg::Program(ProgramMsg::MenuToggle),
        Action::NewProgram => Msg::Program(ProgramMsg::New),
        Action::Rename => Msg::Program(ProgramMsg::RenameStart),
        Action::ClearProgram => Msg::Program(ProgramMsg::Clear),
        Action::NextHymnal => Msg::Program(ProgramMsg::NextHymnal),
        Action::PreviewPrev if tab == Tab::Program => Msg::Program(ProgramMsg::Step(-10)),
        Action::PreviewNext if tab == Tab::Program => Msg::Program(ProgramMsg::Step(10)),
        Action::PreviewPrev => Msg::Bible(BibleMsg::PreviewStep(-1)),
        Action::PreviewNext => Msg::Bible(BibleMsg::PreviewStep(1)),
        Action::AddToProgram => Msg::AddToProgram,
        Action::Sheet => Msg::ToggleShortcuts,
        Action::Tabs => Msg::Tab(Tab::Program),
        Action::Jump => Msg::LiveJump(1),
    }
}

/// Short key label for a button, the first binding of `action`: `⌘K`,
/// `⏎`, `Esc`, `→`. Cmd reads `⌘` on macOS and `Ctrl+` elsewhere.
pub fn hint(action: Action) -> String {
    TABLE
        .iter()
        .find(|s| s.action == action)
        .map(key_label)
        .unwrap_or_default()
}

/// Every key label of `action`, for the sheet: `⌘K, ⌘F`.
pub fn hints(action: Action) -> String {
    TABLE
        .iter()
        .filter(|s| s.action == action)
        .map(key_label)
        .collect::<Vec<_>>()
        .join("  ")
}

fn key_label(s: &Shortcut) -> String {
    let key = match s.key {
        KeyDef::Char(c) => c.to_uppercase(),
        KeyDef::Named(Named::Enter) => "⏎".into(),
        KeyDef::Named(Named::Escape) => "Esc".into(),
        KeyDef::Named(Named::Space) => "Space".into(),
        KeyDef::Named(Named::ArrowLeft) => "←".into(),
        KeyDef::Named(Named::ArrowRight) => "→".into(),
        KeyDef::Named(Named::ArrowUp) => "↑".into(),
        KeyDef::Named(Named::ArrowDown) => "↓".into(),
        KeyDef::Named(Named::Delete) => "Del".into(),
        KeyDef::Named(Named::Backspace) => "⌫".into(),
        KeyDef::Named(n) => format!("{n:?}"),
        KeyDef::Digit => "1 … 9".into(),
        KeyDef::TabDigit => "1 … 5".into(),
    };
    if s.cmd {
        format!("{}{key}", cmd_label())
    } else {
        key
    }
}

pub(crate) fn cmd_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

/// The actions in sheet order, each once.
pub fn actions() -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    for s in TABLE {
        if !out.contains(&s.action) {
            out.push(s.action);
        }
    }
    out
}

/// Translated description of an action for the sheet.
pub fn label(action: Action, s: &Strings) -> &str {
    match action {
        Action::Tabs => &s.sc_tabs,
        Action::FocusSearch => &s.sc_search,
        Action::Projector => &s.sc_projector,
        Action::Present => &s.sc_present,
        Action::Clear => &s.sc_clear,
        Action::Stop => &s.sc_stop,
        Action::Next => &s.sc_next,
        Action::Space => &s.sc_space,
        Action::Prev => &s.sc_prev,
        Action::NextPoint | Action::PrevPoint => &s.sc_next_point,
        Action::Blank => &s.sc_blank,
        Action::Jump => &s.sc_jump,
        Action::Up | Action::Down => &s.sc_move,
        Action::ItemUp | Action::ItemDown => &s.sc_item_move,
        Action::Remove => &s.sc_remove,
        Action::Undo => &s.sc_undo,
        Action::AddFiles => &s.sc_add_files,
        Action::ProgramMenu => &s.sc_program_menu,
        Action::NewProgram => &s.sc_new_program,
        Action::Rename => &s.sc_rename,
        Action::ClearProgram => &s.sc_clear_program,
        Action::NextHymnal => &s.sc_next_hymnal,
        Action::PreviewPrev | Action::PreviewNext => &s.sc_preview_step,
        Action::AddToProgram => &s.sc_add_to_program,
        Action::Sheet => &s.sc_sheet,
    }
}
