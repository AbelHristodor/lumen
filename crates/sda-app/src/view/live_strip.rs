//! The strip at the bottom of the operator window. Shows what is on the
//! projector and holds the slide and projector controls.

use crate::app::App;
use crate::displays;
use crate::msg::{Msg, VideosMsg};
use crate::shortcuts::Action;
use crate::state::videos::music_player;
use crate::ui_theme;
use crate::view::videos::short_name;
use crate::widgets::hint::{labeled, labeled_end};
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{button, column, container, pick_list, row, slider, space, text, tooltip};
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
/// The player keeps this room under the buttons, loaded or not.
const MUSIC_H: f32 = 34.0;
const MUSIC_W: f32 = 440.0;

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

    let info: Element<'_, Msg> = if loaded {
        let counter = format!(
            "{} / {}",
            live.present.index + 1,
            live.present.slide_count()
        );
        let mut col = column![text(live.present.title.as_str()).size(15)].spacing(2);
        if let Some(sub) = &live.present.subtitle {
            col = col.push(text(sub.as_str()).size(12).color(ui_theme::palette().muted));
        }
        col.push(text(counter).size(12).color(ui_theme::palette().muted))
            .width(Fill)
            .into()
    } else {
        text(&s.nothing_live)
            .size(13)
            .color(ui_theme::palette().muted)
            .width(Fill)
            .into()
    };

    fn ghost<'a>(body: Element<'a, Msg>, msg: Option<Msg>) -> button::Button<'a, Msg> {
        button(body)
            .padding([6, 12])
            .style(ui_theme::ghost_button)
            .on_press_maybe(msg)
    }
    let when = |m: Msg| loaded.then_some(m);
    // Prev has its arrow on the left, Next on the right, so the pair
    // reads as a mirror.
    let controls = row![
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
        ghost(
            labeled(Some(Icon::EyeOff), &s.blank, 13.0, Some(Action::Blank)),
            when(Msg::LiveBlank)
        ),
        ghost(
            labeled(Some(Icon::Square), &s.stop, 13.0, Some(Action::Stop)),
            when(Msg::LiveStop)
        ),
    ]
    .spacing(ui_theme::SPACING / 2.0);

    let selected = app.projector_display.and_then(|i| app.displays.get(i));
    let picker = pick_list(app.displays.as_slice(), selected, |d| {
        Msg::ProjectorDisplay(d.index)
    })
    .placeholder(s.display.as_str())
    .style(ui_theme::picker)
    .text_size(13)
    .padding([6, 10]);

    let toggle_label = if app.projector.is_some() {
        &s.projector_off
    } else {
        &s.projector_on
    };
    let enough =
        app.displays.len() >= 2 || (displays::single_display_allowed() && !app.displays.is_empty());
    let can_project = app.gpu_ok && (enough || app.projector.is_some());
    let toggle_icon = if app.projector.is_some() {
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

    container(
        row![
            thumb,
            info,
            column![controls, music(app)].spacing(4),
            picker,
            toggle
        ]
        .spacing(ui_theme::SPACING)
        .align_y(Alignment::Center),
    )
    .padding(ui_theme::SPACING)
    .width(Fill)
    .style(ui_theme::card)
    .into()
}

/// The music player under the live buttons. The room stays while no sound
/// is open, so the buttons never move.
fn music(app: &App) -> Element<'_, Msg> {
    let body: Element<'_, Msg> = match (app.videos.music.as_ref(), music_player(app)) {
        (Some(m), Some(p)) => {
            let pal = ui_theme::palette();
            let playing = p.state() == State::Playing;
            let dur = p.duration();
            // While dragging the bar shows the scrub value. The seek runs once on release.
            let shown = m.scrub.unwrap_or(p.position().as_secs_f32());
            let seek = slider(0.0..=dur.as_secs_f32().max(0.01), shown, |x| {
                Msg::Videos(VideosMsg::MusicScrub(x))
            })
            .on_release(Msg::Videos(VideosMsg::MusicSeek(shown)))
            .step(0.1_f32);
            let volume = slider(0.0..=1.0, app.videos.volume, |x| {
                Msg::Videos(VideosMsg::Volume(x))
            })
            .step(0.05_f32)
            .width(64);
            let glyph = if playing { Icon::Square } else { Icon::Play };
            let toggle = button(icon(glyph, 11.0).center())
                .width(24)
                .height(24)
                .padding(0)
                .style(|t, st| button::Style {
                    border: iced::Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..ui_theme::accent_button(t, st)
                })
                .on_press(Msg::Videos(VideosMsg::MusicToggle));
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
            let name = m.path.file_name().unwrap_or_default().to_string_lossy();
            let time = |d: Duration| {
                text(format_time(d))
                    .size(11)
                    .color(pal.muted)
                    .wrapping(text::Wrapping::None)
            };
            let mut line = row![
                container(toggle).id(MUSIC_TOGGLE_ID),
                mark,
                text(short_name(&name, 22))
                    .size(12)
                    .color(pal.text)
                    .wrapping(text::Wrapping::None),
                time(Duration::from_secs_f32(shown.max(0.0))),
                seek,
                time(dur),
                volume,
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if p.muted() {
                line = line.push(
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
            container(line)
                .id(MUSIC_ID)
                .padding([0, 6])
                .width(Fill)
                .height(Fill)
                .align_y(iced::Center)
                .style(|_| container::Style {
                    background: Some(ui_theme::palette().bg.into()),
                    border: iced::Border {
                        radius: ui_theme::RADIUS.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        }
        _ => space::horizontal().into(),
    };
    container(body).width(MUSIC_W).height(MUSIC_H).into()
}
