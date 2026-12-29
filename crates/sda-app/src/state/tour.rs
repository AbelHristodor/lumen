//! The first start tour: its steps and where it stands.

use crate::app::App;
use crate::msg::settings::Section;
use crate::msg::{BibleMsg, Msg, ProgramMsg, Tab, TourMsg};
use crate::shortcuts::Action;
use crate::state::{bible, program, share};
use iced::Task;
use iced::advanced::widget::{operate, operation::focusable};
use sda_core::i18n::{TOUR_LEN, TourStrings, TourText};

/// The part of the window a step points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Tabs,
    LiveStrip,
    Projector,
    LiveControls,
    ProgramList,
    ProgramAdd,
    ProgramExplorer,
    ProgramPreview,
    HymnSearch,
    HymnPreview,
    HymnActions,
    HymnalBar,
    BibleVersions,
    BibleInput,
    BibleVerses,
    BiblePreview,
    ThemeList,
    ThemeEditor,
    SettingsNav,
    TourAgain,
}

/// Where the card sits, so it never covers its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dock {
    Left,
    Center,
    Right,
}

pub struct Step {
    pub tab: Tab,
    pub section: Option<Section>,
    pub target: Target,
    pub dock: Dock,
    /// The shortcuts the card lists, six at most.
    pub keys: &'static [Action],
    pub text: fn(&TourStrings) -> &TourText,
}

const fn step(
    tab: Tab,
    target: Target,
    dock: Dock,
    keys: &'static [Action],
    text: fn(&TourStrings) -> &TourText,
) -> Step {
    Step {
        tab,
        section: None,
        target,
        dock,
        keys,
        text,
    }
}

const fn settings(
    target: Target,
    keys: &'static [Action],
    text: fn(&TourStrings) -> &TourText,
) -> Step {
    Step {
        section: Some(Section::General),
        ..step(Tab::Settings, target, Dock::Right, keys, text)
    }
}

// Short names keep each row of the table on one line.
use Action as A;
use Dock::{Center, Left, Right};
use Tab::{Bible, Hymns, Program, Themes};
use Target as T;

pub const STEPS: [Step; TOUR_LEN] = [
    step(Program, T::Tabs, Center, &[A::Tabs], |s| &s.welcome),
    step(Program, T::LiveStrip, Center, &[], |s| &s.live_strip),
    step(Program, T::Projector, Center, &[A::Projector], |s| {
        &s.projector
    }),
    step(
        Program,
        T::LiveControls,
        Center,
        &[A::Next, A::Prev, A::Space, A::Jump, A::Blank, A::Stop],
        |s| &s.live_keys,
    ),
    step(
        Program,
        T::ProgramList,
        Right,
        &[A::ProgramMenu, A::NewProgram, A::Rename],
        |s| &s.program,
    ),
    step(
        Program,
        T::ProgramAdd,
        Right,
        &[A::FocusSearch, A::NextHymnal],
        |s| &s.program_add,
    ),
    step(Program, T::ProgramExplorer, Left, &[A::AddFiles], |s| {
        &s.program_files
    }),
    step(
        Program,
        T::ProgramPreview,
        Left,
        &[A::Present, A::Down],
        |s| &s.program_live,
    ),
    step(
        Program,
        T::LiveControls,
        Center,
        &[A::NextPoint, A::Next],
        |s| &s.program_next,
    ),
    step(
        Program,
        T::ProgramList,
        Right,
        &[A::ItemUp, A::Remove, A::Undo, A::ClearProgram],
        |s| &s.program_edit,
    ),
    step(
        Hymns,
        T::HymnSearch,
        Right,
        &[A::FocusSearch, A::Down],
        |s| &s.hymns,
    ),
    step(
        Hymns,
        T::HymnPreview,
        Left,
        &[A::Present, A::Next, A::Prev],
        |s| &s.hymn_live,
    ),
    step(Hymns, T::HymnActions, Left, &[A::AddToProgram], |s| {
        &s.hymn_actions
    }),
    step(Hymns, T::HymnalBar, Right, &[], |s| &s.hymnals),
    step(Bible, T::BibleVersions, Center, &[], |s| &s.bible_versions),
    step(Bible, T::BibleInput, Center, &[A::FocusSearch], |s| {
        &s.bible_find
    }),
    step(
        Bible,
        T::BibleVerses,
        Right,
        &[A::Present, A::AddToProgram, A::Clear, A::PreviewNext],
        |s| &s.bible_select,
    ),
    step(Bible, T::BiblePreview, Left, &[A::Next, A::Prev], |s| {
        &s.bible_read
    }),
    step(Themes, T::ThemeList, Right, &[], |s| &s.themes),
    step(Themes, T::ThemeEditor, Left, &[], |s| &s.theme_edit),
    settings(T::SettingsNav, &[], |s| &s.settings),
    settings(T::TourAgain, &[A::Sheet], |s| &s.done),
];

pub struct TourState {
    /// Index into `STEPS`.
    pub at: usize,
    /// The tab to go back to on Close.
    pub from: Tab,
}

pub fn update(app: &mut App, msg: TourMsg) -> Task<Msg> {
    let Some(at) = app.tour.as_ref().map(|t| t.at) else {
        // A projector is up during a service, so the tour waits.
        if !matches!(msg, TourMsg::Open) || !app.projectors.is_empty() {
            return Task::none();
        }
        app.tour = Some(TourState {
            at: 0,
            from: app.tab,
        });
        // A dialog, a card or a menu would draw over the rings.
        share::close(app);
        let bible = bible::update(app, BibleMsg::ManageClose);
        app.program.menu = None;
        let results = program::update(app, ProgramMsg::ResultsClose);
        // A focused text field would swallow the keys the tour shows.
        return Task::batch([bible, results, go(app, 0), operate(focusable::unfocus())]);
    };
    match msg {
        TourMsg::Open => Task::none(),
        TourMsg::Next if at + 1 < TOUR_LEN => go(app, at + 1),
        TourMsg::Back if at > 0 => go(app, at - 1),
        TourMsg::Back => Task::none(),
        TourMsg::Next | TourMsg::Close => {
            let from = app.tour.take().map_or(app.tab, |t| t.from);
            app.open_tab(from)
        }
    }
}

/// Move to step `i` and show its tab and section.
fn go(app: &mut App, i: usize) -> Task<Msg> {
    if let Some(t) = app.tour.as_mut() {
        t.at = i;
    }
    let step = &STEPS[i];
    if let Some(s) = step.section {
        app.settings.section = s;
    }
    if app.tab == step.tab {
        Task::none()
    } else {
        app.open_tab(step.tab)
    }
}

/// The target of the open step.
pub fn target(app: &App) -> Option<Target> {
    app.tour.as_ref().map(|t| STEPS[t.at].target)
}
