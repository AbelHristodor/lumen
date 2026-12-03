//! Open and close the projector windows, the Identify windows, and the frame
//! clock the live scene is drawn with.

use crate::app::App;
use crate::displays::{self, Display};
use crate::msg::Msg;
use iced::{Point, Size, Task, window};
use std::time::{Duration, Instant};

/// How long the Identify windows stay up.
const IDENTIFY_FOR: Duration = Duration::from_secs(3);

fn settings(d: &Display, size: Size, offset: f32) -> window::Settings {
    let (x, y, _, _) = d.rect;
    window::Settings {
        size,
        position: window::Position::Specific(Point::new(x as f32 + offset, y as f32 + offset)),
        decorations: false,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        ..window::Settings::default()
    }
}

/// Open a projector window fullscreen on `display`.
pub fn open(app: &mut App, display: &Display) -> Task<Msg> {
    let (_, _, w, h) = display.rect;
    let (id, task) = window::open(settings(display, Size::new(w as f32, h as f32), 1.0));
    app.projectors.push((id, display.index));
    task.then(move |_| window::set_mode::<Msg>(id, window::Mode::Fullscreen))
        .discard()
}

/// Close every projector window.
pub fn close(app: &mut App) -> Task<Msg> {
    Task::batch(app.projectors.drain(..).map(|(id, _)| window::close(id)))
}

/// The displays the projector shows on. These are the connected screens of
/// the active preset, else the single display choice.
pub fn outputs(app: &App) -> Vec<usize> {
    let preset = app
        .core
        .cfg
        .output_preset
        .and_then(|i| app.core.cfg.output_presets.get(i));
    let found: Vec<usize> = preset
        .map(|p| displays::resolve(&p.screens, &app.displays))
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    if !found.is_empty() {
        return found;
    }
    app.projector_display
        .filter(|i| app.displays.iter().any(|d| d.index == *i))
        .into_iter()
        .collect()
}

/// One entry of the display pick list.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A display index and its label.
    Screen(usize, String),
    /// A preset index and its label.
    Preset(usize, String),
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Target::Screen(_, label) | Target::Preset(_, label)) = self;
        f.write_str(label)
    }
}

/// Every display, then every preset with at least one connected screen.
pub fn targets(app: &App) -> Vec<Target> {
    let screens = app
        .displays
        .iter()
        .map(|d| Target::Screen(d.index, d.label.clone()));
    let presets = app
        .core
        .cfg
        .output_presets
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let found = displays::resolve(&p.screens, &app.displays)
                .iter()
                .flatten()
                .count();
            (found > 0)
                .then(|| Target::Preset(i, format!("{} · {}/{}", p.name, found, p.screens.len())))
        });
    screens.chain(presets).collect()
}

/// The pick list entry in use. The active preset when it can show, else the
/// single display choice.
pub fn active_target(app: &App) -> Option<Target> {
    let all = targets(app);
    let preset = app.core.cfg.output_preset;
    let display = app.projector_display;
    all.iter()
        .find(|t| matches!(t, Target::Preset(i, _) if Some(*i) == preset))
        .or_else(|| {
            all.iter()
                .find(|t| matches!(t, Target::Screen(i, _) if Some(*i) == display))
        })
        .cloned()
}

fn open_on(app: &mut App, index: usize) -> Task<Msg> {
    match app.displays.iter().find(|d| d.index == index).cloned() {
        Some(d) => open(app, &d),
        None => Task::none(),
    }
}

/// Close when open, else open on every output. Without a GPU the projector
/// would show plain text, so the toggle does nothing. With fewer than two
/// displays known the list is refreshed, a projector may have been plugged
/// in since boot.
pub fn toggle(app: &mut App) -> Task<Msg> {
    if !app.projectors.is_empty() {
        return close(app);
    }
    if !app.gpu_ok {
        return Task::none();
    }
    if let Some(i) = app.projector_display
        && app.core.cfg.output_display != Some(i as i32)
    {
        app.core.cfg.output_display = Some(i as i32);
        app.core.save_cfg();
    }
    let outs = outputs(app);
    if outs.is_empty() {
        return refresh_displays();
    }
    let mut tasks: Vec<Task<Msg>> = outs.into_iter().map(|i| open_on(app, i)).collect();
    if app.displays.len() < 2 {
        tasks.push(refresh_displays());
    }
    Task::batch(tasks)
}

/// Ask the OS for the display list again.
pub fn refresh_displays() -> Task<Msg> {
    Task::perform(async { displays::list() }, Msg::DisplaysListed)
}

/// Pick the single display, leave any preset and move open windows there.
pub fn choose_display(app: &mut App, index: usize) -> Task<Msg> {
    app.projector_display = Some(index);
    let cfg = &mut app.core.cfg;
    if cfg.output_display != Some(index as i32) || cfg.output_preset.is_some() {
        cfg.output_display = Some(index as i32);
        cfg.output_preset = None;
        app.core.save_cfg();
    }
    retarget(app)
}

/// Make a preset active and move open windows to its screens.
pub fn choose_preset(app: &mut App, index: usize) -> Task<Msg> {
    app.core.cfg.output_preset = Some(index);
    app.core.save_cfg();
    retarget(app)
}

/// Close windows off the outputs and open the missing ones. A window that
/// stays on its display is left alone. Does nothing while off.
pub fn retarget(app: &mut App) -> Task<Msg> {
    if app.projectors.is_empty() {
        return Task::none();
    }
    let outs = outputs(app);
    let mut tasks = Vec::new();
    app.projectors.retain(|(id, d)| {
        let keep = outs.contains(d);
        if !keep {
            tasks.push(window::close(*id));
        }
        keep
    });
    for i in outs {
        if !app.projectors.iter().any(|(_, d)| *d == i) {
            tasks.push(open_on(app, i));
        }
    }
    Task::batch(tasks)
}

/// The display a projector window is on.
pub fn display_of(app: &App, id: window::Id) -> Option<&Display> {
    let (_, i) = app.projectors.iter().find(|(w, _)| *w == id)?;
    app.displays.iter().find(|d| d.index == *i)
}

/// One small numbered window per display for a few seconds.
pub fn identify(app: &mut App) -> Task<Msg> {
    let mut tasks = vec![identify_done(app)];
    for d in app.displays.clone() {
        let (id, task) = window::open(settings(&d, Size::new(240.0, 160.0), 40.0));
        app.identify.push(id);
        tasks.push(task.discard());
    }
    app.identify_seq += 1;
    let seq = app.identify_seq;
    tasks.push(Task::perform(
        async { tokio::time::sleep(IDENTIFY_FOR).await },
        move |_| Msg::IdentifyDone(seq),
    ));
    Task::batch(tasks)
}

pub fn identify_done(app: &mut App) -> Task<Msg> {
    Task::batch(app.identify.drain(..).map(window::close))
}

/// The display number an Identify window shows, or `None` for other ids.
pub fn identify_number(app: &App, id: window::Id) -> Option<usize> {
    app.identify.iter().position(|w| *w == id).map(|i| i + 1)
}

/// A window went away. Forget it if it was ours.
pub fn closed(app: &mut App, id: window::Id) {
    app.projectors.retain(|(w, _)| *w != id);
    app.identify.retain(|w| *w != id);
}

/// A frame arrived. Advance the clock and drop a finished transition so the
/// frames subscription stops.
pub fn tick(app: &mut App, now: Instant) {
    app.now = now;
    app.live.settle(now);
}
