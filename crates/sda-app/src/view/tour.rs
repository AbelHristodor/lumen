//! The tour card over the window and the ring around the part a step names.

use crate::app::App;
use crate::msg::{Msg, TourMsg};
use crate::shortcuts::Action;
use crate::state::tour::{self, Dock, STEPS, Target};
use crate::ui_theme;
use crate::view::shell::key_row;
use crate::widgets::hint::labeled;
use iced::widget::{Column, button, column, container, opaque, row, space, stack, text};
use iced::{Alignment, Border, Color, Element, Fill};
use sda_core::i18n::TOUR_LEN;

pub const CARD_ID: &str = "tour-card";
pub const RING_ID: &str = "tour-ring";
pub const NEXT_ID: &str = "tour-next";
pub const BACK_ID: &str = "tour-back";
pub const SKIP_ID: &str = "tour-skip";

/// The scrim and the card of the open step.
pub fn layer(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let at = app.tour.as_ref().map_or(0, |t| t.at);
    let step = &STEPS[at];
    let pal = ui_theme::palette();
    let words = (step.text)(&s.tour);
    let top = row![
        text(step.tab.label(s)).size(12).color(pal.muted),
        space::horizontal(),
        text(format!("{} / {TOUR_LEN}", at + 1))
            .size(12)
            .color(pal.muted),
    ];
    let keys = Column::with_children(step.keys.iter().map(|a| key_row(*a, s))).spacing(8);
    let go =
        |label: &str, msg: TourMsg, style: fn(&iced::Theme, button::Status) -> button::Style| {
            button(text(label.to_string()).size(13))
                .padding([6, 14])
                .style(style)
                .on_press(Msg::Tour(msg))
        };
    let skip = button(labeled(None, &s.tour_skip, 13.0, Some(Action::Clear)))
        .padding([6, 10])
        .style(ui_theme::ghost_button)
        .on_press(Msg::Tour(TourMsg::Close));
    let mut buttons = row![container(skip).id(SKIP_ID), space::horizontal()]
        .spacing(8)
        .align_y(Alignment::Center);
    if at > 0 {
        let back = go(&s.tour_back, TourMsg::Back, ui_theme::ghost_button);
        buttons = buttons.push(container(back).id(BACK_ID));
    }
    let next_label = if at + 1 == TOUR_LEN {
        &s.tour_done
    } else {
        &s.tour_next
    };
    let next = go(next_label, TourMsg::Next, ui_theme::accent_button);
    buttons = buttons.push(container(next).id(NEXT_ID));
    let card = container(
        column![
            top,
            text(&words.title).size(18).font(ui_theme::BOLD),
            text(&words.body).size(14),
            keys,
            buttons,
        ]
        .spacing(ui_theme::SPACING),
    )
    .id(CARD_ID)
    .padding(ui_theme::SPACING)
    .width(400)
    .style(ui_theme::card);
    let x = match step.dock {
        Dock::Left => iced::Left,
        Dock::Center => iced::alignment::Horizontal::Center,
        Dock::Right => iced::Right,
    };
    opaque(
        container(card)
            .width(Fill)
            .padding(24)
            .align_x(x)
            .center_y(Fill)
            .style(|_| container::Style {
                background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.25).into()),
                ..container::Style::default()
            }),
    )
}

/// `content` under an accent ring while `target` is the target of the open step.
pub fn ring<'a>(
    app: &App,
    target: Target,
    content: impl Into<Element<'a, Msg>>,
) -> Element<'a, Msg> {
    let layers = stack![content.into()];
    if tour::target(app) != Some(target) {
        return layers.into();
    }
    layers
        .push(
            container(space())
                .id(RING_ID)
                .width(Fill)
                .height(Fill)
                .style(|_| container::Style {
                    border: Border {
                        color: ui_theme::palette().accent,
                        width: 2.0,
                        radius: 8.0.into(),
                    },
                    ..container::Style::default()
                }),
        )
        .into()
}
