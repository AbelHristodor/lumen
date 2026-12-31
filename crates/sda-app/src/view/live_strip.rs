//! The strip at the bottom of the operator window. Shows what is on the
//! projector and holds the slide and projector controls.

use crate::app::App;
use crate::displays;
use crate::msg::{Msg, ProgramMsg};
use crate::shortcuts::Action;
use crate::state::program::{self, music_player};
use crate::state::projector::{self, Target};
use crate::state::tour::Target as Tour;
use crate::ui_theme;
use crate::view::program::short_name;
use crate::view::shell::shorten;
use crate::view::tour::ring;
use crate::widgets::hint::{labeled, labeled_end};
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{button, column, container, pick_list, row, rule, slider, space, text, tooltip};
use iced::{Alignment, Element, Fill};
use sda_core::media::format_time;
use sda_media::State;
use std::time::Duration;

/// Container id of the music player. Tests find it by this.
pub const MUSIC_ID: &str = "live-music";
/// Id of its play and pause button.
pub const MUSIC_TOGGLE_ID: &str = "live-music-toggle";
/// Id of the hint shown when no sound device opened.
pub const MUSIC_MUTED_ID: &str = "live-music-muted";
/// Id of the button that closes the player.
pub const MUSIC_CLOSE_ID: &str = "live-music-close";
/// The strip row is this tall in every state, so the buttons never move.
const ROW_H: f32 = 109.0;
const DECK_W: f32 = 420.0;
/// Longest live title and subtitle before the ellipsis. The info column
/// clips as well when the window is narrow.
const TITLE_CHARS: usize = 60;
const SUB_CHARS: usize = 40;

pub fn show(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let live = &app.live;
    let loaded = live.present.is_loaded();

    // The frame is always 160 by 90 so the strip keeps one height on every
    // tab, live or not.
    let frame: Element<'_, Msg> = if app.gpu_ok && loaded {
        scene_view(key("live_strip"), live.scene((160, 90), app.now))
    } else if loaded {
        text(live.present.title.as_str()).size(12).center().into()
    } else {
        space::horizontal().into()
    };
    let thumb = column![
        ui_theme::section_label(&s.live),
        container(frame)
            .width(160)
            .height(90)
            .align_x(iced::Center)
            .align_y(iced::Center)
            .style(ui_theme::thumb_frame),
    ]
    .spacing(4);

    let pal = ui_theme::palette();
    let one_line = |t: text::Text<'static>| t.wrapping(text::Wrapping::None);
    let top: Element<'_, Msg> = if loaded {
        let counter = format!(
            "{} / {}",
            live.present.index + 1,
            live.present.slide_count()
        );
        let mut sub = row![].spacing(0);
        if let Some(subtitle) = &live.present.subtitle {
            sub = sub
                .push(one_line(
                    text(shorten(subtitle, SUB_CHARS)).size(12).color(pal.muted),
                ))
                .push(one_line(text(" · ").size(12).color(pal.muted)));
        }
        sub = sub.push(one_line(text(counter).size(12).color(pal.muted)));
        if let Some(i) = program::live_item(app) {
            let place = s
                .program_place_fmt
                .replacen("{}", &(i + 1).to_string(), 1)
                .replacen("{}", &app.program.deck.len().to_string(), 1);
            sub = sub
                .push(one_line(text(" · ").size(12).color(pal.muted)))
                .push(one_line(text(place).size(12).color(pal.muted)));
        }
        column![
            container(one_line(
                text(shorten(&live.present.title, TITLE_CHARS)).size(15),
            ))
            .width(Fill)
            .clip(true),
            container(sub).width(Fill).clip(true),
        ]
        .spacing(2)
        .into()
    } else {
        container(text(&s.nothing_live).size(13).color(pal.muted))
            .max_width(400)
            .into()
    };
    let mut info = column![top, space::vertical()].width(Fill).height(Fill);
    if let Some(player) = music(app) {
        info = info.push(player);
    }

    // Each deck button is half a row wide with its label centered.
    fn ghost<'a>(body: Element<'a, Msg>, msg: Option<Msg>) -> button::Button<'a, Msg> {
        button(container(body).center_x(Fill))
            .width(Fill)
            .padding([6, 12])
            .style(ui_theme::ghost_button)
            .on_press_maybe(msg)
    }
    let when = |m: Msg| loaded.then_some(m);
    let gap = ui_theme::SPACING / 2.0;
    // Prev has its arrow on the left, Next on the right, so the pair
    // reads as a mirror.
    let nav = row![
        ghost(
            labeled(
                Some(Icon::ChevronLeft),
                &s.prev_slide,
                13.0,
                Some(Action::Prev)
            ),
            when(Msg::LivePrev)
        ),
        ghost(
            labeled_end(Icon::ChevronRight, &s.next_slide, 13.0, Some(Action::Next)),
            when(Msg::LiveNext)
        ),
        // Its own width, so Prev and Next share what is left.
        button(labeled(
            None,
            &s.program_next_point,
            13.0,
            Some(Action::NextPoint)
        ))
        .padding([6, 10])
        .style(ui_theme::ghost_button)
        .on_press(Msg::Program(ProgramMsg::NextPoint)),
    ]
    .spacing(gap);
    let screen = row![
        ghost(
            labeled(Some(Icon::EyeOff), &s.blank, 13.0, Some(Action::Blank)),
            when(Msg::LiveBlank)
        ),
        ghost(
            labeled(Some(Icon::Square), &s.stop, 13.0, Some(Action::Stop)),
            when(Msg::LiveStop)
        ),
    ]
    .spacing(gap);

    let picker = pick_list(
        projector::targets(app),
        projector::active_target(app),
        |t| match t {
            Target::Screen(i, _) => Msg::ProjectorDisplay(i),
            Target::Preset(i, _) => Msg::ProjectorPreset(i),
        },
    )
    .placeholder(s.display.as_str())
    .style(ui_theme::picker)
    .text_size(13)
    .padding([6, 10])
    .width(Fill);

    let toggle_label = if !app.projectors.is_empty() {
        &s.projector_off
    } else {
        &s.projector_on
    };
    let enough =
        app.displays.len() >= 2 || (displays::single_display_allowed() && !app.displays.is_empty());
    let can_project = app.gpu_ok && (enough || !app.projectors.is_empty());
    let toggle_icon = if !app.projectors.is_empty() {
        Icon::MonitorOff
    } else {
        Icon::Monitor
    };
    let toggle = button(labeled(
        Some(toggle_icon),
        toggle_label,
        13.0,
        Some(Action::Projector),
    ))
    .padding([6, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(can_project.then_some(Msg::ProjectorToggle));
    let hint = if !app.gpu_ok {
        Some(&s.gpu_unavailable)
    } else if !can_project {
        Some(&s.single_display_hint)
    } else {
        None
    };
    let toggle: Element<'_, Msg> = match hint {
        Some(h) => tooltip(
            toggle,
            container(text(h.as_str()).size(12))
                .padding(8)
                .max_width(280)
                .style(ui_theme::card),
            tooltip::Position::Top,
        )
        .into(),
        None => toggle.into(),
    };

    let deck = column![
        ring(app, Tour::LiveControls, column![nav, screen].spacing(8)),
        ring(app, Tour::Projector, row![picker, toggle].spacing(gap)),
    ]
    .width(DECK_W)
    .spacing(8);

    container(
        row![
            thumb,
            info,
            rule::vertical(1).style(ui_theme::hairline),
            container(deck).height(Fill).center_y(Fill),
        ]
        .spacing(ui_theme::SPACING)
        .height(ROW_H),
    )
    .padding(ui_theme::SPACING)
    .width(Fill)
    .style(ui_theme::card)
    .into()
}

/// The music player at the foot of the info column. None until a sound
/// is loaded and its player is open.
fn music(app: &App) -> Option<Element<'_, Msg>> {
    let (m, p) = (app.program.music.as_ref()?, music_player(app)?);
    let pal = ui_theme::palette();
    let playing = p.state() == State::Playing;
    let dur = p.duration();
    // While dragging the bar shows the scrub value. The seek runs once on release.
    let shown = m.scrub.unwrap_or(p.position().as_secs_f32());
    let seek = slider(0.0..=dur.as_secs_f32().max(0.01), shown, |x| {
        Msg::Program(ProgramMsg::MusicScrub(x))
    })
    .on_release(Msg::Program(ProgramMsg::MusicSeek(shown)))
    .step(0.1_f32);
    let volume = slider(0.0..=1.0, app.program.volume, |x| {
        Msg::Program(ProgramMsg::Volume(x))
    })
    .step(0.05_f32)
    .width(64);
    let glyph = if playing { Icon::Square } else { Icon::Play };
    let toggle = button(icon(glyph, 11.0).center())
        .width(28)
        .height(28)
        .padding(0)
        .style(|t, st| button::Style {
            border: iced::Border {
                radius: 14.0.into(),
                ..Default::default()
            },
            ..ui_theme::accent_button(t, st)
        })
        .on_press(Msg::Program(ProgramMsg::MusicToggle));
    // Three still bars. They never animate, only the color tells.
    let tint = if playing { pal.accent } else { pal.muted };
    let bar = |h: f32| {
        container(space::horizontal())
            .width(3)
            .height(h)
            .style(move |_| container::Style {
                background: Some(tint.into()),
                border: iced::Border {
                    radius: 1.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
    };
    let mark = row![bar(8.0), bar(12.0), bar(6.0)]
        .spacing(2)
        .align_y(Alignment::End);
    let name = match &m.name {
        Some(n) => n.as_str().into(),
        None => m.path.file_name().unwrap_or_default().to_string_lossy(),
    };
    let time = |d: Duration| {
        text(format_time(d))
            .size(11)
            .color(pal.muted)
            .wrapping(text::Wrapping::None)
    };
    let mut head = row![
        mark,
        container(
            text(short_name(&name, 16))
                .size(12)
                .color(pal.text)
                .wrapping(text::Wrapping::None)
        )
        .width(Fill)
        .clip(true),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if p.muted() {
        head = head.push(
            container(tooltip(
                icon(Icon::EyeOff, 13.0).color(pal.muted),
                container(text(&app.core.strings.videos_muted_hint).size(12))
                    .padding(6)
                    .style(ui_theme::card),
                tooltip::Position::Top,
            ))
            .id(MUSIC_MUTED_ID),
        );
    }
    head = head.push(volume);
    let bar_line = row![
        time(Duration::from_secs_f32(shown.max(0.0))),
        seek,
        time(dur),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let close = tooltip(
        button(icon(Icon::X, 13.0))
            .padding(6)
            .style(ui_theme::segment_button(false))
            .on_press(Msg::Program(ProgramMsg::MusicClose)),
        container(text(&app.core.strings.music_close).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Top,
    );
    let line = row![
        container(toggle).id(MUSIC_TOGGLE_ID),
        column![head, bar_line].spacing(4).width(Fill),
        container(rule::vertical(1).style(ui_theme::hairline)).height(28),
        container(close).id(MUSIC_CLOSE_ID),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    Some(
        container(line)
            .id(MUSIC_ID)
            .padding([8, 10])
            .width(Fill)
            .style(|_| container::Style {
                background: Some(ui_theme::palette().bg.into()),
                border: iced::Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into(),
    )
}
