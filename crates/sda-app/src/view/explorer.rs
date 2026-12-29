//! The media explorer of the Program tab. Folders open on a click and a
//! file tile adds its file to the program.

use crate::app::App;
use crate::msg::{ExplorerMsg, Msg, ShareMsg};
use crate::state::explorer::{self, Body, Tile};
use crate::state::tour::Target;
use crate::ui_theme;
use crate::view::program::{file_icon, short_name, tip};
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{
    Column, button, column, container, hover, image, row, scrollable, stack, text, tooltip,
};
use iced::{Alignment, ContentFit, Element, Fill};
use sda_core::media;
use std::path::Path;

/// Container id of the explorer card.
pub const EXPLORER_ID: &str = "program-explorer";
/// Container ids of the two icon buttons. Their labels are only in tooltips.
pub const UP_ID: &str = "explorer-up";
pub const REFRESH_ID: &str = "explorer-refresh";
/// The scroll gutter, the gap between tiles and the size of the icon buttons.
const GUTTER: f32 = 10.0;
const GAP: f32 = 8.0;
const BTN: f32 = 28.0;
// ponytail: average glyph widths, the same guess the deck rows make.
const CHAR_W_12: f32 = 6.0;
const CHAR_W_13: f32 = 7.0;

fn x(m: ExplorerMsg) -> Msg {
    Msg::Explorer(m)
}

/// The explorer card for a right column `w` wide. It fills the height left.
pub fn show(app: &App, w: f32) -> Element<'_, Msg> {
    let inner = w - 2.0 * ui_theme::SPACING;
    let col = column![head(app), path_row(app, inner), body(app, inner)].spacing(8);
    let card = card(col).id(EXPLORER_ID).width(Fill).height(Fill);
    ring(app, Target::ProgramExplorer, card)
}

fn icon_btn<'a>(glyph: Icon, msg: Option<Msg>) -> button::Button<'a, Msg> {
    button(container(icon(glyph, 15.0)).center(Fill))
        .width(BTN)
        .height(BTN)
        .padding(0)
        .style(ui_theme::bare_button)
        .on_press_maybe(msg)
}

fn head(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let refresh = container(icon_btn(Icon::RotateCw, Some(x(ExplorerMsg::Refresh)))).id(REFRESH_ID);
    let receive = button(text(&s.share_button).size(12))
        .padding([4, 10])
        .style(ui_theme::ghost_button)
        .on_press(Msg::Share(ShareMsg::Open));
    row![
        container(ui_theme::section_label(&s.media_title)).width(Fill),
        container(receive).id(crate::view::share::BUTTON_ID),
        tip(refresh, &s.media_refresh, None),
    ]
    .spacing(4)
    .height(28)
    .align_y(Alignment::Center)
    .into()
}

fn path_row(app: &App, inner: f32) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let dir = &app.explorer.dir;
    let up_msg = dir.parent().map(|_| x(ExplorerMsg::Up));
    let up = tip(
        container(icon_btn(Icon::ArrowUp, up_msg)).id(UP_ID),
        &s.media_up,
        None,
    );
    let max = ((inner - BTN - GAP) / CHAR_W_13).max(4.0) as usize;
    let (parent, name) = explorer::path_label(dir, &app.explorer.home, &s.media_home, max);
    let mut label = row![].align_y(Alignment::Center);
    if !parent.is_empty() {
        label = label.push(
            text(format!("{parent} / "))
                .size(12)
                .color(pal.muted)
                .wrapping(text::Wrapping::None),
        );
    }
    label = label.push(
        text(name)
            .size(13)
            .font(ui_theme::BOLD)
            .wrapping(text::Wrapping::None),
    );
    let label = tooltip(
        container(label).width(Fill).clip(true),
        container(text(dir.display().to_string()).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    );
    row![up, label]
        .spacing(GAP)
        .height(32)
        .align_y(Alignment::Center)
        .into()
}

/// Text in the middle of the body.
fn note<'a>(content: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(content).padding([20, 0]).center_x(Fill).into()
}

fn body(app: &App, inner: f32) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let v = &app.explorer;
    let mut col: Column<'_, Msg> = column![].spacing(GAP).width(Fill);
    if let Some(g) = &v.gone {
        col = col.push(
            text(s.media_gone_fmt.replace("{}", g))
                .size(12)
                .color(pal.muted),
        );
    }
    let list_w = inner - GUTTER;
    col = match &v.body {
        Body::Opening => col.push(note(text(&s.videos_opening).size(13).color(pal.muted))),
        Body::Unreadable => col.push(note(
            column![
                icon(Icon::TriangleAlert, 22.0).color(pal.warning),
                text(&s.media_unreadable).size(13).center(),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )),
        Body::Listed(l) if l.folders.is_empty() && l.files.is_empty() => {
            let mut c = column![text(&s.media_empty).size(13).color(pal.muted).center()]
                .spacing(6)
                .align_x(Alignment::Center);
            if let Some(h) = explorer::hidden_line(s, l) {
                c = c.push(text(h).size(12).color(pal.muted).center());
            }
            col.push(
                container(c)
                    .padding(16)
                    .center_x(Fill)
                    .style(ui_theme::empty_card),
            )
        }
        Body::Listed(l) => {
            let (nf, nt) = explorer::shown(l);
            let mut folders = column![].spacing(2);
            for f in &l.folders[..nf] {
                folders = folders.push(folder_row(f, list_w));
            }
            let tile_w = (list_w - GAP) / 2.0;
            let mut grid = column![].spacing(GAP);
            for (n, pair) in l.files[..nt].chunks(2).enumerate() {
                let mut r = row![].spacing(GAP);
                for (j, f) in pair.iter().enumerate() {
                    r = r.push(file_tile(app, 2 * n + j, f, tile_w));
                }
                grid = grid.push(r);
            }
            col = col.push(folders).push(grid);
            if let Some(m) = explorer::more_line(s, l) {
                col = col.push(text(m).size(12).color(pal.muted));
            }
            col
        }
    };
    scrollable(container(col).padding(iced::Padding::ZERO.right(GUTTER)))
        .id(v.scroll.clone())
        .height(Fill)
        .into()
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folder_row<'a>(path: &Path, w: f32) -> Element<'a, Msg> {
    let muted = ui_theme::palette().muted;
    let room = w - 15.0 - 14.0 - 2.0 * GAP - 2.0 * GAP;
    let name = short_name(&name_of(path), (room / CHAR_W_13).max(4.0) as usize);
    button(
        row![
            icon(Icon::Folder, 15.0).color(muted),
            text(name)
                .size(13)
                .width(Fill)
                .wrapping(text::Wrapping::None),
            icon(Icon::ChevronRight, 14.0).color(muted),
        ]
        .spacing(GAP)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(32)
    .padding([0, GAP as u16])
    .style(ui_theme::pick_row(false))
    .on_press(x(ExplorerMsg::Open(path.to_path_buf())))
    .into()
}

/// A badge in a corner of the picture with its tooltip.
fn badge<'a>(glyph: Icon, color: iced::Color, id: String, label: &str) -> Element<'a, Msg> {
    tip(
        container(icon(glyph, 12.0).color(color))
            .padding(3)
            .style(ui_theme::tile_label)
            .id(id),
        label,
        None,
    )
}

fn file_tile<'a>(app: &'a App, i: usize, path: &Path, w: f32) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let kind = media::kind_of(path).map(file_icon).unwrap_or(Icon::Image);
    let name = name_of(path);
    let h = w * 9.0 / 16.0;
    let shown: Option<Element<'a, Msg>> = match app.explorer.pictures.get(path) {
        Some(Tile::Image(handle)) => Some(
            image(handle.clone())
                .width(Fill)
                .height(Fill)
                .content_fit(ContentFit::Cover)
                .into(),
        ),
        Some(Tile::Slide(slide)) if app.gpu_ok => explorer::slide_scene(app, path, slide)
            .map(|scene| scene_view(key(("explorer_tile", i)), scene)),
        _ => None,
    };
    let mut layers = match shown {
        Some(picture) => stack![
            picture,
            container(
                container(icon(kind, 11.0))
                    .padding(3)
                    .style(ui_theme::tile_label)
            )
            .padding(4)
            .align_bottom(Fill)
            .align_left(Fill),
        ],
        None => {
            let mut c = row![icon(kind, 20.0).color(pal.muted)]
                .spacing(4)
                .align_y(Alignment::Center);
            if matches!(app.explorer.pictures.get(path), Some(Tile::Failed)) {
                c = c.push(icon(Icon::TriangleAlert, 12.0).color(pal.warning));
            }
            stack![container(c).center(Fill)]
        }
    };
    let mut badges = row![].spacing(4);
    if explorer::in_program(app, path) {
        badges = badges.push(badge(
            Icon::Check,
            pal.success,
            format!("explorer-in-program-{name}"),
            &s.media_in_program,
        ));
    }
    if explorer::needs_converter(app, path) {
        badges = badges.push(badge(
            Icon::TriangleAlert,
            pal.warning,
            format!("explorer-needs-converter-{name}"),
            &s.program_needs_converter,
        ));
    }
    layers = layers.push(
        container(badges)
            .padding(4)
            .align_top(Fill)
            .align_right(Fill),
    );
    let picture = container(layers)
        .width(w)
        .height(h)
        .padding(2)
        .style(ui_theme::tile_frame(false));
    let label = text(short_name(&name, (w / CHAR_W_12).max(4.0) as usize))
        .size(12)
        .wrapping(text::Wrapping::None);
    // The hover layer covers the whole tile, so the name lights the frame too.
    let overlay = container(
        container(icon(Icon::ListPlus, 18.0))
            .padding(4)
            .style(ui_theme::tile_label),
    )
    .center(Fill)
    .width(w)
    .height(h)
    .style(ui_theme::tile_frame(true));
    let body = hover(column![picture, label].spacing(4).width(w), overlay);
    let tile = button(body)
        .padding(0)
        .style(ui_theme::bare_button)
        .on_press(x(ExplorerMsg::Add(path.to_path_buf())));
    container(tip(tile, &s.program_add_to, None))
        .width(w)
        .clip(true)
        .into()
}
