//! Program tab view. The list of points on the left, the preview of the
//! selected point and its actions on the right.

use crate::app::App;
use crate::msg::{Msg, ProgramMsg};
use crate::shortcuts::{self, Action};
use crate::state::present::{self, MAX_THUMBS};
use crate::state::program;
use crate::ui_theme;
use crate::view::shell::shorten;
use crate::widgets::card::card;
use crate::widgets::hint::{self, labeled};
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    button, column, container, image, mouse_area, opaque, row, rule, scrollable, slider, space,
    stack, text, text_input,
};
use iced::{Alignment, ContentFit, Element, Fill};
use sda_core::deck::Item;
use sda_core::i18n::Strings;
use sda_core::media::{Kind, format_time};
use sda_core::program::{Point, Screen};
use sda_media::State;

/// Width of the left column.
const DECK_W: f32 = 380.0;
/// Every row has this height, so a drag over rows never jumps.
const ROW_H: f32 = 48.0;
/// The square that holds the kind icon or the thumbnail of a row.
const TILE: f32 = 32.0;
/// The point number column, wide enough for three digits at size 12.
const NUM_W: f32 = 22.0;
/// Room for the title of a plain row: the column without its padding, the
/// scroll bar gap, the row padding, the number, the tile, the remove
/// button and the gaps between them.
const TEXT_ROOM: f32 = DECK_W - 24.0 - 10.0 - 12.0 - NUM_W - TILE - 26.0 - 3.0 * 8.0;
/// What the Locate button takes from the title of a missing row.
const LOCATE_W: f32 = 84.0;
// ponytail: an average glyph width, not a measured one. Wide names are
// still clipped by the row. Measure with cosmic-text if names look cut.
const NAME_CHAR_W: f32 = 7.2;
/// Width of one letter at the size of the live tag.
const TAG_CHAR_W: f32 = 7.0;
/// Height of the header controls and the add box, so they line up.
const CTRL_H: f32 = 34.0;
/// Longest program name the header and the menu show before the ellipsis.
const NAME_CHARS: usize = 32;
/// Longest removal toast text before the ellipsis. Undo always keeps its room.
const TOAST_CHARS: usize = 34;
/// Longest second line or result label before the ellipsis.
const LINE_CHARS: usize = 44;
/// Container id of the Add files button. Its label is only in the tooltip.
pub const ADD_FILES_ID: &str = "program-add-files";
/// Container id of the Clear button.
pub const CLEAR_ID: &str = "program-clear";
/// Container id of the screen switch a sound point shows under its preview.
pub const SOUND_PREVIEW_ID: &str = "media-sound-preview";
/// Text input id of the add box.
pub const ADD_ID: &str = "program-add";

pub fn show(app: &App) -> Element<'_, Msg> {
    let page: Element<'_, Msg> = row![deck(app), preview(app)]
        .spacing(ui_theme::SPACING)
        .padding([0, ui_theme::SPACING as u16])
        .height(Fill)
        .into();
    match &app.program.menu {
        Some(m) => stack![page, opaque(menu_card(app, m))].into(),
        None => page,
    }
}

fn p(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

/// `1 point` or `7 points`.
pub fn points_label(s: &Strings, n: usize) -> String {
    if n == 1 {
        s.program_one_point.clone()
    } else {
        s.program_points_fmt.replace("{}", &n.to_string())
    }
}

/// `1 slide` or `5 slides`. Nothing for no slides.
fn slides_label(s: &Strings, n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some(s.program_one_slide.clone()),
        n => Some(s.program_slides_fmt.replace("{}", &n.to_string())),
    }
}

/// One line of the program menu below the list: an icon slot, the label
/// and the key pill. Reads like the rows above it.
fn menu_action<'a>(
    glyph: Option<Icon>,
    label: &str,
    action: Option<Action>,
    danger: bool,
    msg: ProgramMsg,
) -> Element<'a, Msg> {
    let pal = ui_theme::palette();
    let color = if danger { pal.danger } else { pal.text };
    let mark: Element<'a, Msg> = match glyph {
        Some(g) => icon(g, 13.0).color(color).width(16).into(),
        None => space::horizontal().width(16).into(),
    };
    let mut line = row![
        mark,
        text(label.to_string())
            .size(13)
            .color(color)
            .width(Fill)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if let Some(k) = action.map(shortcuts::hint).filter(|k| !k.is_empty()) {
        line = line.push(hint::key(k));
    }
    button(line)
        .padding([7, 8])
        .width(Fill)
        .style(ui_theme::list_row(false))
        .on_press(p(msg))
        .into()
}

/// The program menu under the header. A click outside closes it.
fn menu_card<'a>(app: &'a App, m: &'a program::Menu) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let body: Element<'a, Msg> = if m.confirm_delete {
        let open = &v.programs[v.open];
        let ask = s
            .program_delete_ask_fmt
            .replacen("{}", &shorten(&open.name, NAME_CHARS), 1)
            .replacen("{}", &points_label(s, open.points.len()), 1);
        let cancel = button(text(&s.cancel).size(13))
            .padding([6, 12])
            .style(ui_theme::ghost_button)
            .on_press(p(ProgramMsg::MenuToggle));
        let delete = button(text(&s.program_delete).size(13).font(ui_theme::BOLD))
            .padding([6, 12])
            .style(ui_theme::danger_button)
            .on_press(p(ProgramMsg::DeleteConfirm));
        column![
            row![
                icon(Icon::TriangleAlert, 16.0).color(pal.danger),
                text(ask).size(13).width(Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![space::horizontal(), cancel, delete].spacing(ui_theme::SPACING / 2.0),
        ]
        .spacing(ui_theme::SPACING)
        .into()
    } else {
        let mut rows = column![].spacing(2);
        for (at, i) in program::menu_rows(app).into_iter().enumerate() {
            let prog = &v.programs[i];
            let open = i == v.open;
            let count = text(points_label(s, prog.points.len()))
                .size(11)
                .color(pal.muted)
                .wrapping(text::Wrapping::None);
            // A check marks the open program. The others keep its room so the names line up.
            let mark: Element<'a, Msg> = if open {
                icon(Icon::Check, 13.0).color(pal.accent).width(16).into()
            } else {
                space::horizontal().width(16).into()
            };
            if let (Some(r), true) = (&m.rename, open) {
                let field = text_input(&s.program_rename, r)
                    .id(program::RENAME_ID)
                    .on_input(|t| p(ProgramMsg::RenameEdit(t)))
                    .on_submit(p(ProgramMsg::RenameDone))
                    .style(ui_theme::input)
                    .padding([6, 10])
                    .size(13);
                rows = rows.push(
                    row![mark, field, count]
                        .spacing(8)
                        .padding([2, 8])
                        .align_y(Alignment::Center),
                );
                continue;
            }
            let mut name = text(shorten(&prog.name, NAME_CHARS))
                .size(13)
                .wrapping(text::Wrapping::None);
            if open {
                name = name.font(ui_theme::BOLD);
            }
            rows = rows.push(
                button(
                    row![mark, container(name).width(Fill).clip(true), count]
                        .spacing(8)
                        .align_y(Alignment::Center),
                )
                .padding([7, 8])
                .width(Fill)
                .style(ui_theme::list_row(at == m.at))
                .on_press(p(ProgramMsg::Switch(i))),
            );
        }
        let filter = text_input(&s.sc_search, &m.filter)
            .id(program::MENU_FILTER_ID)
            .on_input(|t| p(ProgramMsg::MenuFilter(t)))
            .on_submit(p(ProgramMsg::GoLive))
            .icon(crate::widgets::icon::input_icon(Icon::Search, 13.0))
            .style(ui_theme::input)
            .padding([6, 10])
            .size(13);
        column![
            filter,
            scrollable(rows).height(iced::Shrink).width(Fill),
            rule::horizontal(1).style(ui_theme::hairline),
            column![
                menu_action(
                    Some(Icon::Plus),
                    &s.program_new,
                    Some(Action::NewProgram),
                    false,
                    ProgramMsg::New,
                ),
                menu_action(
                    None,
                    &s.program_rename,
                    Some(Action::Rename),
                    false,
                    ProgramMsg::RenameStart,
                ),
                menu_action(
                    Some(Icon::Trash),
                    &s.program_delete,
                    None,
                    true,
                    ProgramMsg::DeleteAsk,
                ),
            ]
            .spacing(2),
        ]
        .spacing(ui_theme::SPACING / 2.0 + 2.0)
        .into()
    };
    mouse_area(
        container(opaque(
            container(body)
                .padding(ui_theme::SPACING / 2.0 + 2.0)
                .width(DECK_W)
                .max_height(520)
                .style(ui_theme::popover),
        ))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::Start)
        // Just under the header button of the list.
        .padding(
            iced::Padding::ZERO
                .left(ui_theme::SPACING)
                .top(CTRL_H + 16.0),
        ),
    )
    .on_press(p(ProgramMsg::MenuToggle))
    .into()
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

fn file_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Image => Icon::Image,
        Kind::Video => Icon::Film,
        Kind::Audio => Icon::Volume,
        Kind::Pptx => Icon::Presentation,
    }
}

fn kind_icon(point: &Point) -> Icon {
    match point {
        Point::Hymn { .. } => Icon::Music,
        Point::Bible { .. } => Icon::BookOpen,
        Point::File { kind, .. } => file_icon(*kind),
    }
}

/// Why a missing row cannot go live.
fn missing_why<'a>(s: &'a Strings, point: &Point) -> &'a str {
    match point {
        Point::File { .. } => &s.program_missing,
        Point::Hymn { .. } => &s.program_missing_hymn,
        Point::Bible { .. } => &s.program_missing_version,
    }
}

/// The list column: the header, the add box, the rows or the empty hint,
/// then the footer.
fn deck(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let name = v.programs.get(v.open).map_or("", |p| p.name.as_str());
    let switcher = button(
        container(
            row![
                container(
                    text(shorten(name, NAME_CHARS))
                        .size(14)
                        .font(ui_theme::BOLD)
                        .wrapping(text::Wrapping::None)
                )
                .width(Fill)
                .clip(true),
                icon(Icon::ChevronDown, 14.0).color(pal.muted),
                hint::key(shortcuts::hint(Action::ProgramMenu)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .center_y(Fill),
    )
    .height(CTRL_H)
    .padding([0, 10])
    .width(Fill)
    .style(ui_theme::select_button)
    .on_press(p(ProgramMsg::MenuToggle));
    let add = tip(
        icon_button(Icon::Plus, Some(p(ProgramMsg::Add))),
        &s.media_add,
        Some(Action::AddFiles),
    );
    let can_clear = !v.deck.is_empty();
    let clear: Element<'_, Msg> = if v.confirm_clear {
        // The second press clears, so the button says what it will do.
        button(
            container(
                row![
                    icon(Icon::Trash, 13.0),
                    text(&s.media_clear_confirm)
                        .size(12)
                        .font(ui_theme::BOLD)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .center_y(Fill),
        )
        .height(CTRL_H)
        .padding([0, 10])
        .style(ui_theme::danger_button)
        .on_press(p(ProgramMsg::Clear))
        .into()
    } else {
        tip(
            icon_button(Icon::Trash, can_clear.then_some(p(ProgramMsg::Clear))),
            &s.media_clear,
            None,
        )
    };
    let head = row![
        switcher,
        container(add).id(ADD_FILES_ID),
        container(clear).id(CLEAR_ID),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_y(Alignment::Center);
    let body: Element<'_, Msg> = if v.deck.is_empty() {
        // The empty list is the place to drop files.
        container(
            column![
                icon(Icon::Plus, 22.0).color(pal.muted),
                text(&s.program_empty).size(13).color(pal.muted).center(),
            ]
            .spacing(ui_theme::SPACING / 2.0)
            .align_x(Alignment::Center)
            .max_width(260),
        )
        .center(Fill)
        .style(|_| container::Style {
            border: iced::Border {
                color: ui_theme::palette().surface_hi,
                width: 1.5,
                radius: ui_theme::RADIUS.into(),
            },
            ..container::Style::default()
        })
        .into()
    } else {
        let live = program::live_item(app);
        let mut rows = column![].spacing(2);
        for (i, item) in v.deck.items().iter().enumerate() {
            rows = rows.push(deck_row(app, i, item, live));
        }
        scrollable(container(rows).padding(iced::Padding::ZERO.right(10)))
            .height(Fill)
            .into()
    };
    let mut body = stack![body];
    // The removal toast floats over the foot of the list, so no row moves.
    if let Some(toast) = program::removal_toast(app) {
        let undo = button(labeled(None, &s.program_undo, 12.0, Some(Action::Undo)))
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press(p(ProgramMsg::Undo));
        let chip = container(
            row![
                container(
                    text(shorten(toast, TOAST_CHARS))
                        .size(12)
                        .wrapping(text::Wrapping::None)
                )
                .width(Fill)
                .clip(true),
                undo,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(iced::Padding::from([4, 4]).left(12))
        .width(Fill)
        .style(ui_theme::popover);
        body = body.push(
            container(chip)
                .height(Fill)
                .align_y(Alignment::End)
                .padding(iced::Padding::ZERO.right(10).bottom(4)),
        );
    }
    if let Some(list) = add_results(app) {
        body = body.push(list);
    }
    let mut col = column![head, add_field(app), body].spacing(ui_theme::SPACING);
    if v.skipped > 0 {
        let line = s.media_skipped_fmt.replace("{}", &v.skipped.to_string());
        col = col.push(text(line).size(12).color(pal.muted));
    }
    col = col.push(
        text(points_label(s, v.deck.len()))
            .size(12)
            .color(pal.muted)
            .wrapping(text::Wrapping::None),
    );
    let style = if v.hover {
        ui_theme::card_hover
    } else {
        ui_theme::card
    };
    card(col).width(DECK_W).height(Fill).style(style).into()
}

/// The add box field. The key pill of the search shortcut sits inside its
/// right end, so the field shares both edges with the header row.
fn add_field(app: &App) -> Element<'_, Msg> {
    let add = &app.program.add;
    let field = text_input(&app.core.strings.program_add_hint, &add.query)
        .id(ADD_ID)
        .on_input(|t| p(ProgramMsg::Query(t)))
        .on_submit(p(ProgramMsg::ResultPick(add.at)))
        .icon(crate::widgets::icon::input_icon(Icon::Search, 13.0))
        .style(ui_theme::input)
        .padding(iced::Padding::from([8.5, 10.0]).right(44))
        .size(13);
    stack![
        crate::widgets::cmd_key::cmd_key("l", field),
        container(hint::key(shortcuts::hint(Action::FocusSearch)))
            .align_right(Fill)
            .center_y(Fill)
            .padding(iced::Padding::ZERO.right(10)),
    ]
    .into()
}

/// A square icon button as tall as the fields beside it.
fn icon_button<'a>(glyph: Icon, msg: Option<Msg>) -> button::Button<'a, Msg> {
    button(container(icon(glyph, 15.0)).center(Fill))
        .width(CTRL_H)
        .height(CTRL_H)
        .padding(0)
        .style(ui_theme::ghost_button)
        .on_press_maybe(msg)
}

/// `body` with a tooltip that names it and shows its key.
fn tip<'a>(
    body: impl Into<Element<'a, Msg>>,
    label: &str,
    action: Option<Action>,
) -> Element<'a, Msg> {
    iced::widget::tooltip(
        body,
        container(labeled(None, label, 12.0, action))
            .padding(6)
            .style(ui_theme::card),
        iced::widget::tooltip::Position::Bottom,
    )
    .into()
}

fn hit_icon(hit: &program::AddHit) -> Icon {
    match hit {
        program::AddHit::File(path) => {
            sda_core::media::kind_of(path).map_or(Icon::BookOpen, file_icon)
        }
        program::AddHit::Reference(_) | program::AddHit::Verse(..) => Icon::BookOpen,
        program::AddHit::Hymn(_) => Icon::Music,
    }
}

/// The add box results over the top of the rows. `None` while there are none.
fn add_results(app: &App) -> Option<Element<'_, Msg>> {
    let add = &app.program.add;
    if !program::results_shown(app) {
        return None;
    }
    let muted = ui_theme::palette().muted;
    let mut list = column![].spacing(2);
    let hymnals = program::add_hymnals(app);
    let has_hymns = add
        .results
        .iter()
        .any(|h| program::hit_group(h) == program::Group::Hymns);
    if has_hymns && hymnals.len() > 1 {
        let mut pick = row![].spacing(4);
        for (name, label, active) in hymnals {
            pick = pick.push(
                button(text(label).size(11))
                    .padding([3, 8])
                    .style(ui_theme::segment_button(active))
                    .on_press(p(ProgramMsg::AddHymnal(name))),
            );
        }
        list = list.push(
            row![
                space::horizontal(),
                pick,
                hint::key(shortcuts::hint(Action::NextHymnal))
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    for (i, hit) in add.results.iter().enumerate() {
        let tag = program::hit_tag(app, hit).unwrap_or_default();
        let lines = column![
            text(shorten(&program::hit_label(app, hit), LINE_CHARS))
                .size(13)
                .wrapping(text::Wrapping::None),
            text(shorten(&program::hit_detail(app, hit), LINE_CHARS))
                .size(11)
                .color(muted)
                .wrapping(text::Wrapping::None),
        ];
        let line = row![
            icon(hit_icon(hit), 14.0).color(muted).width(18),
            container(lines).width(Fill).clip(true),
            text(tag)
                .size(11)
                .color(muted)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        list = list.push(
            button(line)
                .padding([7, 8])
                .width(Fill)
                .style(ui_theme::list_row(i == add.at))
                .on_press(p(ProgramMsg::ResultPick(i))),
        );
    }
    Some(
        container(opaque(
            container(list)
                .padding(6)
                .width(Fill)
                .style(ui_theme::popover),
        ))
        .width(Fill)
        .align_y(Alignment::Start)
        .into(),
    )
}

/// One point row: number, kind tile, title over its second line, then the
/// LIVE tag or the Locate button, then the remove button.
fn deck_row<'a>(app: &'a App, i: usize, item: &'a Item, live: Option<usize>) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let plays = program::music_playing(app) && v.music.as_ref().and_then(|m| m.id) == Some(item.id);
    let is_live = live == Some(i) || plays;
    let done = !is_live && v.done.contains(&item.id);
    let tile: Element<'a, Msg> = match v.thumbs.get(&item.id) {
        _ if item.missing => icon(Icon::TriangleAlert, 15.0).color(pal.danger).into(),
        Some(h) => image(h.clone())
            .width(TILE)
            .height(TILE)
            .content_fit(ContentFit::Cover)
            .border_radius(6.0)
            .opacity(if done { 0.5_f32 } else { 1.0 })
            .into(),
        None => icon(kind_icon(&item.point), 15.0)
            .color(if is_live { pal.accent } else { pal.muted })
            .into(),
    };
    let tile = container(tile)
        .width(TILE)
        .height(TILE)
        .center_x(TILE)
        .center_y(TILE)
        .style(ui_theme::icon_tile);
    let tag_w = if is_live {
        s.live.chars().count() as f32 * TAG_CHAR_W + 20.0
    } else {
        0.0
    };
    let locate_w = if item.missing { LOCATE_W } else { 0.0 };
    let chars = ((TEXT_ROOM - tag_w - locate_w) / NAME_CHAR_W).max(4.0) as usize;
    let mut title = text(short_name(&program::title(app, item), chars))
        .size(13)
        .wrapping(text::Wrapping::None);
    if done {
        title = title.color(pal.muted);
    }
    let (sub, sub_color) = if item.missing {
        (missing_why(s, &item.point).to_string(), pal.danger)
    } else if let Some(e) = item.error.as_ref().or(item.note.as_ref()) {
        (e.clone(), pal.danger)
    } else {
        (second_line(app, item), pal.muted)
    };
    let meta = column![
        title,
        text(shorten(&sub, LINE_CHARS))
            .size(11)
            .color(sub_color)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(2)
    .width(Fill)
    .clip(true);
    let number = text((i + 1).to_string())
        .size(12)
        .color(pal.muted)
        .width(NUM_W)
        .align_x(iced::alignment::Horizontal::Right)
        .wrapping(text::Wrapping::None);
    let mut line = row![number, tile, meta]
        .spacing(8)
        .align_y(Alignment::Center);
    if is_live {
        line = line.push(
            container(
                text(&s.live)
                    .size(11)
                    .font(ui_theme::BOLD)
                    .wrapping(text::Wrapping::None),
            )
            .padding([2, 6])
            .style(ui_theme::live_tag),
        );
    }
    if item.missing {
        line = line.push(
            button(
                text(&s.program_locate)
                    .size(12)
                    .wrapping(text::Wrapping::None),
            )
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press(p(ProgramMsg::Locate(i))),
        );
    }
    let remove = iced::widget::tooltip(
        button(icon(Icon::X, 13.0))
            .padding(6)
            .style(ui_theme::quiet_button)
            .on_press(p(ProgramMsg::Remove(i))),
        container(text(&s.remove).size(12))
            .padding(6)
            .style(ui_theme::card),
        iced::widget::tooltip::Position::Top,
    );
    line = line.push(remove);
    let dragged = v.drag.as_ref().is_some_and(|d| d.id == item.id);
    let body = container(line)
        .padding(iced::Padding::ZERO.left(4).right(4))
        .width(Fill)
        .height(ROW_H)
        .align_y(iced::Center)
        .style(ui_theme::program_row(
            v.selected == Some(i) || dragged,
            is_live,
        ));
    let cursor = if v.drag.is_some() {
        iced::mouse::Interaction::Grabbing
    } else {
        iced::mouse::Interaction::Grab
    };
    mouse_area(body)
        .on_press(p(ProgramMsg::Press(i)))
        .on_enter(p(ProgramMsg::Enter(i)))
        .on_double_click(p(ProgramMsg::GoLiveAt(i)))
        .interaction(cursor)
        .into()
}

/// The second line of a row: the kind, then one or two facts such as the
/// Bible version, the slide count or the length.
fn second_line(app: &App, item: &Item) -> String {
    let s = &app.core.strings;
    let slides = slides_label(s, item.slides.len());
    let length = app.program.durations.get(&item.id).map(|d| format_time(*d));
    let facts = match &item.point {
        Point::Hymn { .. } => vec![slides],
        Point::Bible { version, .. } => vec![Some(app.bible.abbreviation(version)), slides],
        Point::File { kind, .. } => match kind {
            Kind::Image => vec![],
            Kind::Video | Kind::Audio => vec![length],
            Kind::Pptx => vec![slides],
        },
    };
    std::iter::once(program::kind_word(s, &item.point))
        .chain(facts.into_iter().flatten())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The preview frame, the slide strip or the screen switch, the transport
/// of a video, then Remove and Go Live.
fn preview(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let item = v.selected.and_then(|i| v.deck.items().get(i));
    let failed = item.and_then(|item| item.error.as_deref());
    // While results show, the preview follows the highlighted result.
    let hit = v
        .add
        .results
        .get(v.add.at)
        .filter(|_| program::results_shown(app));
    let frame: Element<'_, Msg> = match hit {
        Some(hit) => hit_preview(app, hit),
        None => item_frame(app, item, failed),
    };
    let frame = container(frame)
        .width(Fill)
        .height(Fill)
        .align_x(iced::Center)
        .align_y(iced::Center)
        .style(ui_theme::thumb_frame);
    let item = item.filter(|_| hit.is_none());
    let mut heading = s.preview.clone();
    if let (Some(i), Some(_)) = (v.selected, item) {
        let place = s
            .program_place_fmt
            .replacen("{}", &(i + 1).to_string(), 1)
            .replacen("{}", &v.deck.len().to_string(), 1);
        heading = format!("{heading} · {place}");
    }
    let mut col = column![ui_theme::section_label(&heading), frame].spacing(ui_theme::SPACING);
    if let Some(strip) = item.and_then(|i| hymn_thumbs(app, i).or_else(|| bible_thumbs(app, i))) {
        col = col.push(strip);
    }
    if let Some(i) = item.filter(|i| i.kind() == Some(Kind::Audio) && failed.is_none()) {
        col = col.push(screen_switch(app, i));
    }
    if let (Some(e), None) = (&v.error, hit) {
        let danger = ui_theme::theme().palette().danger;
        col = col.push(text(e.as_str()).size(12).color(danger));
    }
    if let (Some(p), None) = (&v.player, hit) {
        col = col.push(transport(app, p));
    }
    let selected_missing = v
        .selected
        .and_then(|i| v.deck.items().get(i))
        .is_some_and(|i| i.missing);
    let has_slides = (v.deck.items().iter().any(|i| !i.slides.is_empty())
        || v.selected.is_some_and(|i| program::ready(&v.deck, i)))
        && !selected_missing;
    let remove = button(labeled(None, &s.remove, 13.0, Some(Action::Remove)))
        .padding([9, 14])
        .style(ui_theme::ghost_button)
        .on_press_maybe(item.map(|_| p(ProgramMsg::RemoveSelected)));
    let go_live = button(labeled(
        Some(Icon::Play),
        &s.go_live,
        14.0,
        Some(Action::Present),
    ))
    .padding([9, 18])
    .style(ui_theme::accent_button)
    .on_press_maybe(has_slides.then_some(p(ProgramMsg::GoLive)));
    col = col.push(
        row![remove, space::horizontal(), go_live]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
    );
    card(col).width(Fill).height(Fill).into()
}

/// What the projector shows while the sound point plays. Saved with it.
fn screen_switch<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let screen = match item.point {
        Point::File { screen, .. } => screen,
        _ => Screen::default(),
    };
    let choices = [
        (s.screen_black.as_str(), Screen::Black),
        (s.screen_keep.as_str(), Screen::Keep),
        (s.screen_theme.as_str(), Screen::Theme),
    ];
    container(
        row![
            text(&s.program_screen)
                .size(12)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
            segmented_on_card(choices, screen, |c| p(ProgramMsg::Screen(c))),
        ]
        .spacing(ui_theme::SPACING)
        .align_y(Alignment::Center),
    )
    .id(SOUND_PREVIEW_ID)
    .into()
}

/// The frame of the selected row.
fn item_frame<'a>(
    app: &'a App,
    item: Option<&'a Item>,
    failed: Option<&'a str>,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    match (program::preview_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("video_preview"), scene),
        (Some(_), false) => text(&s.gpu_unavailable).size(13).center().into(),
        (None, _) if program::preview_waiting(app) => text(&s.videos_opening)
            .size(13)
            .color(pal.muted)
            .center()
            .into(),
        (None, _) => match (failed, item) {
            (Some(e), _) => text(e).size(13).color(pal.danger).center().into(),
            (None, Some(i)) if i.missing => missing_frame(app, i),
            // A sound has no picture, so its name fills the frame.
            (None, Some(i)) if i.kind() == Some(Kind::Audio) => sound_preview(app, i),
            _ => space::horizontal().into(),
        },
    }
}

/// The frame of a missing point: why it cannot go live and the way to fix it.
fn missing_frame<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let mut col = column![
        icon(Icon::TriangleAlert, 28.0).color(pal.danger),
        text(program::title(app, item)).size(15).center(),
        text(missing_why(s, &item.point))
            .size(13)
            .color(pal.danger)
            .center(),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_x(Alignment::Center);
    if let Some(i) = app.program.selected {
        col = col.push(space::vertical().height(4)).push(
            button(text(&s.program_locate).size(13))
                .padding([6, 14])
                .style(ui_theme::ghost_button)
                .on_press(p(ProgramMsg::Locate(i))),
        );
    }
    container(col).padding(ui_theme::SPACING).into()
}

/// The frame of the highlighted add box result: its first slide, else its
/// kind icon and its name.
fn hit_preview<'a>(app: &'a App, hit: &'a program::AddHit) -> Element<'a, Msg> {
    match (program::hit_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("program_add_preview"), scene),
        (Some(_), false) => text(&app.core.strings.gpu_unavailable)
            .size(13)
            .center()
            .into(),
        (None, _) => column![
            icon(hit_icon(hit), 24.0).color(ui_theme::palette().muted),
            text(program::hit_label(app, hit)).size(15),
        ]
        .spacing(ui_theme::SPACING / 2.0)
        .align_x(Alignment::Center)
        .into(),
    }
}

/// The name and length of a sound point.
fn sound_preview<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let muted = ui_theme::palette().muted;
    let mut col = column![
        icon(Icon::Volume, 36.0).color(muted),
        text(program::title(app, item)).size(16).center(),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_x(Alignment::Center);
    if let Some(d) = app.program.durations.get(&item.id) {
        col = col.push(text(format_time(*d)).size(13).color(muted));
    }
    container(col).padding(ui_theme::SPACING).into()
}

const THUMB: (f32, f32) = (128.0, 72.0);
const THUMB_PAD: f32 = 3.0;

/// The slide strip of a hymn point, as on the Hymns tab.
fn hymn_thumbs<'a>(app: &'a App, item: &'a Item) -> Option<Element<'a, Msg>> {
    let Point::Hymn { path, .. } = &item.point else {
        return None;
    };
    let hymn = app.core.searcher.as_ref()?.hymn_at(path)?;
    Some(thumb_strip(app, hymn.slides.len(), |i, size| {
        present::hymn_scene(app, hymn, i, size)
    }))
}

/// The slide strip of a Bible point.
fn bible_thumbs<'a>(app: &'a App, item: &'a Item) -> Option<Element<'a, Msg>> {
    if !matches!(item.point, Point::Bible { .. }) || item.slides.is_empty() {
        return None;
    }
    Some(thumb_strip(app, item.slides.len(), |i, size| {
        program::bible_page_scene(app, item, i, size)
    }))
}

/// A row of `count` page tiles. A click previews that page.
fn thumb_strip<'a>(
    app: &'a App,
    count: usize,
    scene: impl Fn(usize, (u32, u32)) -> Option<std::sync::Arc<sda_render::Scene>>,
) -> Element<'a, Msg> {
    let mut strip = row![]
        .spacing(ui_theme::SPACING / 2.0)
        .align_y(Alignment::Center);
    for i in 0..count.min(MAX_THUMBS) {
        let inner: Element<'a, Msg> = match app
            .gpu_ok
            .then(|| scene(i, (THUMB.0 as u32, THUMB.1 as u32)))
            .flatten()
        {
            Some(scene) => scene_view(key(("program_thumb", i)), scene),
            None => space::horizontal().into(),
        };
        let number = container(text((i + 1).to_string()).size(10))
            .padding([0, 4])
            .style(ui_theme::tile_label);
        let tile = stack![inner, container(number).width(Fill).height(Fill).padding(2),];
        strip = strip.push(
            button(tile)
                .width(THUMB.0 + 2.0 * THUMB_PAD)
                .height(THUMB.1 + 2.0 * THUMB_PAD)
                .padding(THUMB_PAD)
                .style(ui_theme::tile(i == app.program.preview_page))
                .on_press(Msg::Program(ProgramMsg::PreviewPage(i))),
        );
    }
    if count > MAX_THUMBS {
        strip = strip.push(
            text(format!("+{}", count - MAX_THUMBS))
                .size(13)
                .color(ui_theme::palette().muted),
        );
    }
    scrollable(container(strip).padding(iced::Padding::ZERO.bottom(10)))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(6)
                .margin(2)
                .scroller_width(6),
        ))
        .width(Fill)
        .into()
}

fn transport<'a>(app: &'a App, p: &'a sda_media::Player) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pos = p.position();
    let dur = p.duration();
    let playing = p.state() == State::Playing;
    // While dragging the slider shows the scrub value. The seek runs once on release.
    let shown = app.program.scrub.unwrap_or(pos.as_secs_f32());
    let seek = slider(0.0..=dur.as_secs_f32().max(0.01), shown, |x| {
        Msg::Program(ProgramMsg::Scrub(x))
    })
    .on_release(Msg::Program(ProgramMsg::Seek(shown)))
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
        Msg::Program(ProgramMsg::Step(-10)),
    );
    let fwd = tbtn(
        icon(Icon::SkipForward, 14.0).into(),
        Msg::Program(ProgramMsg::Step(10)),
    );
    let (play_icon, play_label) = if playing {
        (Icon::Square, s.pause.as_str())
    } else {
        (Icon::Play, s.play.as_str())
    };
    let toggle = tbtn(
        labeled(Some(play_icon), play_label, 13.0, None),
        Msg::Program(ProgramMsg::Toggle),
    );
    let volume = slider(0.0..=1.0, app.program.volume, |x| {
        Msg::Program(ProgramMsg::Volume(x))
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

#[cfg(test)]
mod tests {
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
}
