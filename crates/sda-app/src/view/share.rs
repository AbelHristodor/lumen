//! The receive card over the Program tab. A phone scans its QR code and
//! sends files into the Lumen folder.

use crate::app::App;
use crate::msg::{Msg, ShareMsg};
use crate::state::share::Body;
use crate::ui_theme;
use crate::widgets::card::card;
use crate::widgets::icon::{Icon, icon};
use iced::widget::{
    button, center, column, container, mouse_area, opaque, qr_code, row, space, text,
};
use iced::{Alignment, Color, Element, Fill};

/// Id around the Receive button in the head of the explorer.
pub const BUTTON_ID: &str = "share_open";
/// Id of the card.
pub const CARD_ID: &str = "share_card";
/// How many received names the card lists.
const SHOWN: usize = 5;

fn sh(m: ShareMsg) -> Msg {
    Msg::Share(m)
}

/// The scrim and the card. None while the card is closed.
pub fn layer(app: &App) -> Option<Element<'_, Msg>> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let v = &app.share;
    let close = button(icon(Icon::X, 15.0))
        .padding(6)
        .style(ui_theme::quiet_button)
        .on_press(sh(ShareMsg::Close));
    let header = row![
        text(&s.share_title).size(16).font(ui_theme::BOLD),
        space::horizontal(),
        close,
    ]
    .align_y(Alignment::Center);
    let mut col = column![header]
        .spacing(ui_theme::SPACING)
        .align_x(Alignment::Center);
    col = match &v.body {
        Body::Closed => return None,
        Body::Starting => col.push(text(&s.share_starting).size(13).color(pal.muted)),
        Body::Failed => col.push(text(&s.share_no_network).size(13)),
        Body::Ready { url, qr } => {
            // Dark on light on every palette, or a phone cannot scan it.
            let code = qr_code(qr).total_size(280).style(|_| qr_code::Style {
                cell: Color::BLACK,
                background: Color::WHITE,
            });
            let white = |_: &iced::Theme| container::Style {
                background: Some(Color::WHITE.into()),
                ..container::Style::default()
            };
            col.push(container(code).padding(12).style(white))
                .push(
                    text(url.as_str())
                        .size(13)
                        .font(ui_theme::BOLD)
                        .wrapping(text::Wrapping::WordOrGlyph),
                )
                .push(text(&s.share_hint).size(13))
                .push(text(&s.share_trouble).size(12).color(pal.muted))
        }
    };
    if !v.received.is_empty() {
        let mut names = column![text(&s.share_received).size(12).font(ui_theme::BOLD)].spacing(4);
        for name in v.received.iter().rev().take(SHOWN) {
            // A name may be one long word, so it breaks by glyph too.
            names = names.push(
                text(name.as_str())
                    .size(12)
                    .color(pal.muted)
                    .wrapping(text::Wrapping::WordOrGlyph),
            );
        }
        col = col.push(container(names).width(Fill));
    }
    let dim = |_: &iced::Theme| container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.6).into()),
        ..container::Style::default()
    };
    Some(
        mouse_area(
            center(opaque(card(col).id(CARD_ID).width(420)))
                .width(Fill)
                .height(Fill)
                .style(dim),
        )
        .on_press(sh(ShareMsg::Close))
        .into(),
    )
}
