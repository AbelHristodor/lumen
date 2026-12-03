//! The projector window and the small Identify windows.

use crate::app::App;
use crate::msg::Msg;
use crate::state::projector::display_of;
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{center, container, mouse_area, text};
use iced::{Element, Fill, mouse, window};

pub fn show(app: &App, id: window::Id) -> Element<'_, Msg> {
    if !app.gpu_ok {
        return center(text(&app.core.strings.gpu_unavailable)).into();
    }
    let size = display_of(app, id)
        .map(|d| {
            let (_, _, w, h) = d.rect;
            ((w as f32 * d.scale) as u32, (h as f32 * d.scale) as u32)
        })
        .unwrap_or((1920, 1080));
    // One key per window. Iced prepares every scene before it renders any.
    let index = app
        .projectors
        .iter()
        .find(|(w, _)| *w == id)
        .map(|(_, d)| *d);
    let scene = container(scene_view(
        key(("projector", index)),
        app.live.scene(size, app.now),
    ))
    .width(Fill)
    .height(Fill);
    mouse_area(scene)
        .interaction(mouse::Interaction::Hidden)
        .into()
}

/// The display number shown by an Identify window.
pub fn identify<'a>(number: usize) -> Element<'a, Msg> {
    center(text(number.to_string()).size(96)).into()
}
