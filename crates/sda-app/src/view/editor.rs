//! The editor window. Later tasks add the boxes and the footer.

use crate::app::App;
use crate::msg::Msg;
use crate::state::editor::EditorState;
use crate::ui_theme;
use iced::widget::{column, container, text};
use iced::{Element, Fill};

pub fn show<'a>(app: &'a App, e: &'a EditorState) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let hymn = app.core.searcher.as_ref().and_then(|x| x.hymn_at(&e.hymn));
    let name = hymn.map_or(String::new(), |h| match &h.number {
        Some(n) => format!("{n} · {}", h.title),
        None => h.title.clone(),
    });
    let header = column![
        text(&s.editor_hymn_title).size(16).font(ui_theme::BOLD),
        text(name).size(13).color(ui_theme::palette().muted),
    ]
    .spacing(4);
    container(container(header).max_width(600))
        .center_x(Fill)
        .padding(12)
        .into()
}
