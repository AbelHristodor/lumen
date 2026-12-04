//! The downloader and its history. Settings draws them in its Downloads
//! section.

use crate::app::App;
use crate::msg::{DownloadsMsg, Msg};
use crate::state::downloads::{self, Phase};
use crate::ui_theme;
use crate::view::program::short_name;
use crate::view::shell::shorten;
use crate::widgets::card::card;
use iced::widget::{
    Column, button, column, container, image, progress_bar, row, space, text, text_input,
};
use iced::{Alignment, Element, Fill, Shrink};

/// Longest download title and path before the ellipsis. The path is cut
/// in the middle so the file name stays.
const TITLE_CHARS: usize = 80;
const PATH_CHARS: usize = 90;

/// The Downloads section of Settings: its heading, the downloader, the history.
pub fn section(app: &App) -> Column<'_, Msg> {
    column![
        ui_theme::section_label(&app.core.strings.settings_downloads),
        downloader(app),
        history(app),
    ]
    .spacing(ui_theme::SPACING)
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
    let v = &app.downloads;
    let busy = matches!(v.phase, Phase::Probing | Phase::Downloading);

    let url_row = row![
        text_input(&s.downloader_url_placeholder, &v.url)
            .on_input(|u| Msg::Downloads(DownloadsMsg::Url(u)))
            .on_submit(Msg::Downloads(DownloadsMsg::Fetch))
            .style(ui_theme::input)
            .padding(10)
            .size(14)
            .width(Fill),
        button(text(&s.videos_fetch).size(13))
            .padding([10, 14])
            .style(ui_theme::ghost_button)
            .on_press_maybe(
                (!busy && !v.url.trim().is_empty()).then_some(Msg::Downloads(DownloadsMsg::Fetch))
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
                    .on_press(Msg::Downloads(DownloadsMsg::Quality(q.format_id.clone()))),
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

    let dir = downloads::dir(app).to_string_lossy().into_owned();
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
            (!busy).then_some(Msg::Downloads(DownloadsMsg::ChooseFolder))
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
                        Some(Msg::Downloads(DownloadsMsg::Reveal(path.clone())))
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
                    (v.probe.is_some() && !busy).then_some(Msg::Downloads(DownloadsMsg::Download))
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
        let add = rec.path.exists().then(|| {
            ghost(
                &s.program_add_to,
                Some(Msg::Downloads(DownloadsMsg::AddToProgram(rec.path.clone()))),
            )
        });
        rows = rows.push(
            row![
                column![
                    text(shorten(&rec.title, TITLE_CHARS))
                        .size(13)
                        .wrapping(text::Wrapping::None),
                    text(format!(
                        "{}  ·  {}",
                        ymd(rec.at),
                        short_name(&rec.path.to_string_lossy(), PATH_CHARS)
                    ))
                    .size(11)
                    .color(ui_theme::palette().muted)
                    .wrapping(text::Wrapping::None),
                ]
                .spacing(2)
                .width(Fill)
                .clip(true),
                add,
                ghost(
                    &s.videos_reveal,
                    Some(Msg::Downloads(DownloadsMsg::Reveal(rec.path.clone())))
                ),
            ]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
        );
    }
    card(column![ui_theme::section_label(&s.videos_history), rows,].spacing(ui_theme::SPACING))
        .width(Fill)
        // The Settings body already scrolls, so the history grows with its rows.
        .height(Shrink)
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
}
