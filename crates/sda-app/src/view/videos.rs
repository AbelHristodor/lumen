//! Media tab view. Owned by the Media tab task. The deck on the left, the
//! preview and its transport in the middle, the downloader and its history
//! on the right.

use crate::app::App;
use crate::msg::{Msg, VideosMsg};
use crate::shortcuts::Action;
use crate::state::videos::{self, Phase};
use crate::ui_theme;
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{
    button, column, container, image, mouse_area, progress_bar, row, scrollable, slider, space,
    text, text_input,
};
use iced::{Alignment, Element, Fill, Shrink};
use sda_core::deck::Item;
use sda_core::media::{Kind, format_time};
use sda_media::State;

const DECK_W: f32 = 300.0;
/// Every deck row has this height, so a drag over rows never jumps.
const ROW_H: f32 = 52.0;
/// Width one character of a slide number takes at size 12.
const NUM_CHAR_W: f32 = 7.5;
/// Width left in a row for the number and the name: the deck card without
/// its padding, the scroll bar gap, the remove button, the row padding,
/// the thumbnail and the gaps between them.
const TEXT_ROOM: f32 = DECK_W - 24.0 - 10.0 - 4.0 - 26.0 - 12.0 - 64.0 - 12.0;
// ponytail: an average glyph width, not a measured one. Wide names are
// still clipped by the row. Measure with cosmic-text if names look cut.
const NAME_CHAR_W: f32 = 7.2;
const SIDE_W: f32 = 340.0;
/// Container id of the name a sound row shows in the preview.
pub const SOUND_PREVIEW_ID: &str = "media-sound-preview";

pub fn show(app: &App) -> Element<'_, Msg> {
    let side = column![downloader(app), history(app)]
        .spacing(ui_theme::SPACING)
        .width(SIDE_W)
        .height(Fill);
    row![deck(app), preview(app), side]
        .spacing(ui_theme::SPACING)
        .padding([0, ui_theme::SPACING as u16])
        .height(Fill)
        .into()
}

/// The slide numbers of a row: `3`, `4-9`, or nothing for no slides.
pub fn slide_label(range: std::ops::Range<usize>) -> String {
    match range.len() {
        0 => String::new(),
        1 => (range.start + 1).to_string(),
        _ => format!("{}-{}", range.start + 1, range.end),
    }
}

/// `name` cut to `max` characters with an ellipsis in the middle. A short
/// extension stays, so the file type is still readable.
pub fn short_name(name: &str, max: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max {
        return name.to_string();
    }
    let ext = chars
        .iter()
        .rposition(|c| *c == '.')
        .map(|dot| chars.len() - dot);
    let tail = ext
        .filter(|n| (2..=6).contains(n) && *n < chars.len())
        .unwrap_or(0);
    let head = max.saturating_sub(tail + 1).max(1);
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}…{end}")
}

fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Image => Icon::Monitor,
        // shortcut: no sound glyph in the icon font, subset one in if rows read unclear.
        Kind::Video | Kind::Audio => Icon::Play,
        Kind::Pptx => Icon::BookOpen,
    }
}

/// The deck: its head, then the rows, or the drop hint when it is empty.
fn deck(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let muted = ui_theme::palette().muted;
    let add = button(labeled(None, &s.media_add, 13.0, Some(Action::AddFiles)))
        .padding([6, 12])
        .style(ui_theme::accent_button)
        .on_press(Msg::Videos(VideosMsg::Add));
    let clear_label = if v.confirm_clear {
        &s.media_clear_confirm
    } else {
        &s.media_clear
    };
    let can_clear = !v.deck.is_empty() && !videos::deck_live(app);
    let clear = button(text(clear_label).size(13).wrapping(text::Wrapping::None))
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press_maybe(can_clear.then_some(Msg::Videos(VideosMsg::Clear)));
    let head = column![
        ui_theme::section_label(&s.tab_videos),
        row![add, space::horizontal(), clear]
            .spacing(ui_theme::SPACING / 2.0)
            .align_y(Alignment::Center),
    ]
    .spacing(ui_theme::SPACING / 2.0);
    let body: Element<'_, Msg> = if v.deck.is_empty() {
        container(text(&s.media_drop_hint).size(13).color(muted).center())
            .center(Fill)
            .into()
    } else {
        let mut rows = column![].spacing(4);
        let live = videos::live_item(app);
        let mut start = 0;
        let labels: Vec<String> = v
            .deck
            .items()
            .iter()
            .map(|item| {
                let range = start..start + item.slides.len();
                start = range.end;
                slide_label(range)
            })
            .collect();
        // The number column is as wide as the longest number, so the
        // thumbnails line up and sit close to it.
        let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(1);
        let num_w = longest.max(1) as f32 * NUM_CHAR_W;
        for (i, (item, label)) in v.deck.items().iter().zip(labels).enumerate() {
            rows = rows.push(deck_row(app, i, item, live, label, num_w));
        }
        scrollable(container(rows).padding(iced::Padding::ZERO.right(10)))
            .height(Fill)
            .into()
    };
    let mut col = column![head, body].spacing(ui_theme::SPACING);
    if v.skipped > 0 {
        let line = s.media_skipped_fmt.replace("{}", &v.skipped.to_string());
        col = col.push(text(line).size(12).color(muted));
    }
    let style = if v.hover {
        ui_theme::card_hover
    } else {
        ui_theme::card
    };
    card(col).width(DECK_W).height(Fill).style(style).into()
}

/// One deck row: slide number, thumbnail, name, then the remove button.
fn deck_row<'a>(
    app: &'a App,
    i: usize,
    item: &'a Item,
    live: Option<usize>,
    label: String,
    num_w: f32,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let muted = ui_theme::palette().muted;
    let thumb: Element<'a, Msg> = match v.thumbs.get(&item.id) {
        Some(h) => image(h.clone()).width(64).height(36).into(),
        None => icon(kind_icon(item.kind), 16.0)
            .color(muted)
            .center()
            .into(),
    };
    let name_chars = ((TEXT_ROOM - num_w) / NAME_CHAR_W) as usize;
    let name = short_name(&item.name(), name_chars);
    let mut meta = column![text(name).size(13).wrapping(text::Wrapping::None)]
        .spacing(2)
        .width(Fill)
        .clip(true);
    let is_live = live == Some(i);
    if let Some(e) = item.error.as_ref().or(item.note.as_ref()) {
        let danger = ui_theme::theme().palette().danger;
        meta = meta.push(
            text(e.as_str())
                .size(11)
                .color(danger)
                .wrapping(text::Wrapping::None),
        );
    } else if is_live {
        meta = meta.push(
            text(&s.live)
                .size(11)
                .color(ui_theme::palette().accent)
                .wrapping(text::Wrapping::None),
        );
    } else if let Some(d) = v.durations.get(&item.id) {
        meta = meta.push(
            text(format_time(*d))
                .size(11)
                .color(muted)
                .wrapping(text::Wrapping::None),
        );
    }
    let line = row![
        text(label)
            .size(12)
            .color(muted)
            .wrapping(text::Wrapping::None)
            .width(num_w),
        container(thumb)
            .width(64)
            .height(36)
            .align_x(iced::Center)
            .align_y(iced::Center)
            .style(ui_theme::thumb_frame),
        meta,
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_y(Alignment::Center);
    let dragged = v.drag.as_ref().is_some_and(|d| d.id == item.id);
    let body = container(line)
        .padding(6)
        .width(Fill)
        .height(ROW_H)
        .align_y(iced::Center)
        .style(ui_theme::verse_row(v.selected == Some(i) || dragged));
    let cursor = if v.drag.is_some() {
        iced::mouse::Interaction::Grabbing
    } else {
        iced::mouse::Interaction::Grab
    };
    let area = mouse_area(body)
        .on_press(Msg::Videos(VideosMsg::Press(i)))
        .on_enter(Msg::Videos(VideosMsg::Enter(i)))
        .on_double_click(Msg::Videos(VideosMsg::PresentFrom(i)))
        .interaction(cursor);
    let remove = iced::widget::tooltip(
        button(icon(Icon::X, 13.0))
            .padding(6)
            .style(ui_theme::ghost_button)
            .on_press_maybe((!is_live).then_some(Msg::Videos(VideosMsg::Remove(i)))),
        container(text(&s.remove).size(12))
            .padding(6)
            .style(ui_theme::card),
        iced::widget::tooltip::Position::Top,
    );
    row![area, remove]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// The preview frame, the transport of a video and the Present button.
fn preview(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let item = v.selected.and_then(|i| v.deck.items().get(i));
    let failed = item.and_then(|item| item.error.as_deref());
    let frame: Element<'_, Msg> = match (videos::preview_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("video_preview"), scene),
        (Some(_), false) => text(&s.gpu_unavailable).size(13).center().into(),
        (None, _) if videos::preview_waiting(app) => text(&s.videos_opening)
            .size(13)
            .color(ui_theme::palette().muted)
            .center()
            .into(),
        (None, _) => match failed {
            Some(e) => text(e)
                .size(13)
                .color(ui_theme::theme().palette().danger)
                .center()
                .into(),
            // A sound has no picture, so its name fills the frame.
            None => match item.filter(|i| i.kind == Kind::Audio) {
                Some(i) => container(text(i.name()).size(15).center())
                    .id(SOUND_PREVIEW_ID)
                    .into(),
                None => space::horizontal().into(),
            },
        },
    };
    let frame = container(frame)
        .width(Fill)
        .height(Fill)
        .align_x(iced::Center)
        .align_y(iced::Center)
        .style(ui_theme::thumb_frame);
    let mut col = column![ui_theme::section_label(&s.preview), frame].spacing(ui_theme::SPACING);
    if let Some(e) = &v.error {
        let danger = ui_theme::theme().palette().danger;
        col = col.push(text(e.as_str()).size(12).color(danger));
    }
    if let Some(p) = &v.player {
        col = col.push(transport(app, p));
    }
    let has_slides = v.deck.items().iter().any(|i| !i.slides.is_empty());
    let present = button(labeled(
        Some(Icon::Play),
        &s.bible_present_selected,
        13.0,
        Some(Action::Present),
    ))
    .padding([6, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(has_slides.then_some(Msg::Videos(VideosMsg::Present)));
    col = col.push(row![space::horizontal(), present]);
    card(col).width(Fill).height(Fill).into()
}

fn transport<'a>(app: &'a App, p: &'a sda_media::Player) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pos = p.position();
    let dur = p.duration();
    let playing = p.state() == State::Playing;
    // While dragging the slider shows the scrub value. The seek runs once on release.
    let shown = app.videos.scrub.unwrap_or(pos.as_secs_f32());
    let seek = slider(0.0..=dur.as_secs_f32().max(0.01), shown, |x| {
        Msg::Videos(VideosMsg::Scrub(x))
    })
    .on_release(Msg::Videos(VideosMsg::Seek(shown)))
    .step(0.1_f32);
    let shown_time = std::time::Duration::from_secs_f32(shown.max(0.0));
    let time = text(format!(
        "{} / {}",
        format_time(shown_time),
        format_time(dur)
    ))
    .size(12)
    .color(ui_theme::palette().muted)
    .wrapping(text::Wrapping::None);
    let tbtn = |body: Element<'a, Msg>, msg: Msg| {
        button(body)
            .padding([6, 10])
            .style(ui_theme::ghost_button)
            .on_press(msg)
    };
    let back = tbtn(
        icon(Icon::SkipBack, 14.0).into(),
        Msg::Videos(VideosMsg::Step(-10)),
    );
    let fwd = tbtn(
        icon(Icon::SkipForward, 14.0).into(),
        Msg::Videos(VideosMsg::Step(10)),
    );
    let (play_icon, play_label) = if playing {
        (Icon::Square, s.pause.as_str())
    } else {
        (Icon::Play, s.play.as_str())
    };
    let toggle = tbtn(
        labeled(Some(play_icon), play_label, 13.0, None),
        Msg::Videos(VideosMsg::Toggle),
    );
    let volume = slider(0.0..=1.0, app.videos.volume, |x| {
        Msg::Videos(VideosMsg::Volume(x))
    })
    .step(0.05_f32)
    .width(100);
    let mut vol_row = row![
        text(&s.volume).size(12).color(ui_theme::palette().muted),
        volume
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if p.muted() {
        vol_row = vol_row.push(iced::widget::tooltip(
            icon(Icon::EyeOff, 13.0).color(ui_theme::palette().muted),
            container(text(&s.videos_muted_hint).size(12))
                .padding(6)
                .style(ui_theme::card),
            iced::widget::tooltip::Position::Top,
        ));
    }
    let state_hint: Element<'a, Msg> = if p.state() == State::Ended {
        text(&s.videos_ended)
            .size(12)
            .color(ui_theme::palette().muted)
            .into()
    } else {
        space::horizontal().into()
    };
    column![
        row![time, seek]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
        row![back, toggle, fwd, state_hint, vol_row]
            .spacing(ui_theme::SPACING / 2.0)
            .align_y(Alignment::Center),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .into()
}

fn ghost<'a>(label: &'a str, msg: Option<Msg>) -> Element<'a, Msg> {
    button(text(label).size(13))
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press_maybe(msg)
        .into()
}

fn downloader(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let busy = matches!(v.phase, Phase::Probing | Phase::Downloading);

    let url_row = row![
        text_input(&s.downloader_url_placeholder, &v.url)
            .on_input(|u| Msg::Videos(VideosMsg::Url(u)))
            .on_submit(Msg::Videos(VideosMsg::Fetch))
            .style(ui_theme::input)
            .padding(10)
            .size(14)
            .width(Fill),
        button(text(&s.videos_fetch).size(13))
            .padding([10, 14])
            .style(ui_theme::ghost_button)
            .on_press_maybe(
                (!busy && !v.url.trim().is_empty()).then_some(Msg::Videos(VideosMsg::Fetch))
            ),
    ]
    .spacing(ui_theme::SPACING);

    let mut col = column![
        ui_theme::section_label(&s.videos_download),
        text(&s.downloader_subtitle)
            .size(13)
            .color(ui_theme::palette().muted),
        url_row,
    ]
    .spacing(ui_theme::SPACING);

    if let Some(p) = &v.probe {
        let mut head = row![].spacing(ui_theme::SPACING).align_y(Alignment::Center);
        if let Some(h) = &v.thumbnail {
            head = head.push(image(h.clone()).width(160));
        }
        col = col.push(head.push(text(&p.title).size(15)));
        let mut qualities = row![].spacing(ui_theme::SPACING / 2.0);
        for q in &p.qualities {
            let active = v.format_id.as_deref() == Some(q.format_id.as_str());
            qualities = qualities.push(
                button(text(&q.label).size(13))
                    .padding([6, 12])
                    .style(ui_theme::segment_button(active))
                    .on_press(Msg::Videos(VideosMsg::Quality(q.format_id.clone()))),
            );
        }
        // A video can offer eight qualities and the panel fits about four,
        // so they wrap. The label takes the padding of a button to sit on
        // the first line.
        col = col.push(
            row![
                container(
                    text(&s.videos_quality)
                        .size(13)
                        .color(ui_theme::palette().muted)
                )
                .padding([6, 0]),
                qualities.wrap().vertical_spacing(ui_theme::SPACING / 2.0),
            ]
            .spacing(ui_theme::SPACING / 2.0),
        );
    }

    let dir = videos::dir(app).to_string_lossy().into_owned();
    let folder_row = row![
        text(&s.videos_folder)
            .size(13)
            .color(ui_theme::palette().muted),
        text_input("", &dir)
            .style(ui_theme::input)
            .padding([6, 10])
            .size(13)
            .width(Fill),
        ghost(
            &s.choose,
            (!busy).then_some(Msg::Videos(VideosMsg::ChooseFolder))
        ),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    col = col.push(folder_row);

    match &v.phase {
        Phase::Downloading => {
            let detail = if v.message.is_empty() {
                format!("{:.0}%  {}  {}", v.percent, v.speed, v.eta)
            } else {
                v.message.clone()
            };
            col = col
                .push(progress_bar(0.0..=100.0, v.percent).girth(6))
                .push(text(detail).size(13).color(ui_theme::palette().muted));
        }
        Phase::Done(path) => {
            col = col.push(
                row![
                    text(&v.message).size(13),
                    space::horizontal(),
                    ghost(
                        &s.videos_reveal,
                        Some(Msg::Videos(VideosMsg::Reveal(path.clone())))
                    ),
                ]
                .spacing(ui_theme::SPACING)
                .align_y(Alignment::Center),
            );
        }
        Phase::Failed => col = col.push(text(&v.message).size(13)),
        Phase::Probing => {
            col = col.push(text(&s.probing).size(13).color(ui_theme::palette().muted))
        }
        Phase::Idle | Phase::Ready => {}
    }

    col = col.push(
        row![
            space::horizontal(),
            button(text(&s.videos_download).size(13))
                .padding([6, 14])
                .style(ui_theme::accent_button)
                .on_press_maybe(
                    (v.probe.is_some() && !busy).then_some(Msg::Videos(VideosMsg::Download))
                ),
        ]
        .align_y(Alignment::Center),
    );
    card(col).width(Fill).height(Shrink).into()
}

fn history(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let mut rows = column![].spacing(ui_theme::SPACING / 2.0);
    if app.core.downloads.is_empty() {
        rows = rows.push(
            text(&s.downloads_empty)
                .size(13)
                .color(ui_theme::palette().muted),
        );
    }
    for rec in &app.core.downloads {
        rows = rows.push(
            row![
                column![
                    text(&rec.title).size(13),
                    text(format!(
                        "{}  ·  {}",
                        ymd(rec.at),
                        rec.path.to_string_lossy()
                    ))
                    .size(11)
                    .color(ui_theme::palette().muted),
                ]
                .spacing(2)
                .width(Fill),
                ghost(
                    &s.videos_reveal,
                    Some(Msg::Videos(VideosMsg::Reveal(rec.path.clone())))
                ),
            ]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
        );
    }
    card(
        column![
            ui_theme::section_label(&s.videos_history),
            scrollable(container(rows).padding(iced::Padding::ZERO.right(10))).height(Fill),
        ]
        .spacing(ui_theme::SPACING),
    )
    .width(Fill)
    .height(Fill)
    .into()
}

/// `YYYY-MM-DD` in UTC for a unix time. Civil from days, Howard Hinnant.
pub fn ymd(unix: i64) -> String {
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::ymd;

    #[test]
    fn ymd_matches_known_dates() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(951_782_400), "2000-02-29");
        assert_eq!(ymd(1_760_745_600), "2025-10-18");
    }

    #[test]
    fn short_name_cuts_the_middle_and_keeps_the_extension() {
        use super::short_name;
        assert_eq!(short_name("PanoramaV2.jpg", 19), "PanoramaV2.jpg");
        let cut = short_name("Panorama-Architecture.jpg", 19);
        assert_eq!(cut, "Panorama-Archi….jpg");
        assert_eq!(cut.chars().count(), 19);
        assert_eq!(short_name("averyveryverylongname", 10), "averyvery…");
        assert_eq!(short_name("Învățătură-și-har.pptx", 12), "Învăță….pptx");
        // A dot far from the end is not an extension.
        assert_eq!(short_name("v1.final-cut-of-the-film", 8), "v1.fina…");
        assert_eq!(short_name("abcdef", 0), "a…");
    }

    #[test]
    fn slide_label_reads_one_slide_a_range_and_nothing() {
        use super::slide_label;
        assert_eq!(slide_label(2..3), "3");
        assert_eq!(slide_label(3..9), "4-9");
        assert_eq!(slide_label(4..4), "");
    }
}
