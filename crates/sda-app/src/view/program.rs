//! Program tab view. The list of points on the left, the preview of the
//! selected point or of the highlighted search result on the right.

use crate::app::App;
use crate::msg::{Msg, ProgramMsg, SettingsMsg};
use crate::shortcuts::{self, Action};
use crate::state::present::{self, MAX_THUMBS};
use crate::state::program::{self, AddHit, Group};
use crate::state::tour::Target;
use crate::ui_theme;
use crate::view::shell::shorten;
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::hint;
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{
    Row, button, column, container, hover, image, mouse_area, opaque, responsive, row, rule,
    scrollable, slider, space, stack, text, text_input, tooltip,
};
use iced::{Alignment, ContentFit, Element, Fill, Length};
use sda_core::deck::Item;
use sda_core::i18n::Strings;
use sda_core::media::{self, Kind, format_time};
use sda_core::program::{Look, Point, Screen};
use sda_media::State;

/// The LIVE tag on a page tile.
pub const THUMB_LIVE_ID: &str = "program-thumb-live";
/// Width of the left column.
const DECK_W: f32 = 380.0;
/// Width of the header, the menu and the results: the column without its padding.
const HEAD_W: f32 = DECK_W - 2.0 * ui_theme::SPACING;
/// Height of every control in the header and of the text fields.
const CTRL_H: f32 = 36.0;
/// Every row has this height, so a drag over rows never jumps.
const ROW_H: f32 = 48.0;
/// The square that holds the kind icon or the thumbnail of a row.
const TILE: f32 = 32.0;
/// The point number column.
const NUM_W: f32 = 22.0;
/// Room in a row for the title: the header width, the scroll gutter, the
/// row padding, the number, the tile and the gaps.
const ROW_TEXT_W: f32 = HEAD_W - 10.0 - 16.0 - NUM_W - TILE - 3.0 * 10.0;
/// What the LIVE tag and the Locate button take from the title.
const LIVE_TAG_W: f32 = 56.0;
const LOCATE_W: f32 = 84.0;
// ponytail: average glyph widths, not measured ones. The rows also clip,
// so a wide name is cut by the row at worst. Measure with cosmic-text if
// names look cut early.
const CHAR_W_14: f32 = 7.6;
const CHAR_W_12: f32 = 6.0;
/// Longest program name in the switcher before the ellipsis.
const SWITCHER_CHARS: usize = 14;
/// Longest program name in a menu row or a confirm block.
const NAME_CHARS: usize = 28;
/// Longest result title and second line before the ellipsis.
const RESULT_CHARS: usize = 28;
const RESULT_DETAIL_CHARS: usize = 36;
/// Longest removed title in the toast. The toast has a fixed size.
const TOAST_CHARS: usize = 11;
const TOAST_W: f32 = 272.0;
/// Height of the area under the stage: thumbnails, transport or the sound switch.
const UNDER_H: f32 = 84.0;
/// Width of the right column: two tiles, a gap, the scroll gutter and the card padding.
const RIGHT_W: f32 = 300.0;
const RIGHT_W_NARROW: f32 = 240.0;
/// The page width from which the right column is wide and the Live pane fits.
const WIDE_FROM: f32 = 1128.0;
/// The explorer never gets shorter than this. The Live pane hides first.
const EXPLORER_MIN_H: f32 = 180.0;
/// The head, the spacing and the card padding of the Live pane.
const LIVE_CHROME_H: f32 = 56.0;

/// The sizes of the right column for one page size.
pub struct Columns {
    /// Width of the right column.
    pub right: f32,
    /// The Live pane fits.
    pub live: bool,
    /// Height of the picture of the Live pane. 0 when `live` is false.
    pub picture_h: f32,
}

pub fn columns(avail: iced::Size) -> Columns {
    let wide = avail.width >= WIDE_FROM;
    let right = if wide { RIGHT_W } else { RIGHT_W_NARROW };
    let picture_h = ((right - 24.0) * 9.0 / 16.0).min(0.45 * avail.height);
    let left = avail.height - picture_h - LIVE_CHROME_H - ui_theme::SPACING;
    let live = wide && left >= EXPLORER_MIN_H;
    Columns {
        right,
        live,
        picture_h: if live { picture_h } else { 0.0 },
    }
}

/// Container id of the Add files button. Its label is only in the tooltip.
pub const ADD_FILES_ID: &str = "program-add-files";
/// Container id of the Clear button.
pub const CLEAR_ID: &str = "program-clear";
/// Container id of the LIVE tag on the live row.
pub const LIVE_TAG_ID: &str = "program-live-tag";
/// Container id of the screen switch a sound point shows under its preview.
pub const SOUND_PREVIEW_ID: &str = "media-sound-preview";
/// Container id of the Blank chip of the Live pane.
pub const LIVE_BLANK_ID: &str = "program-live-blank";
/// Container id of the right column.
pub const RIGHT_COLUMN_ID: &str = "program-right";
/// Container id of the Live pane.
pub const LIVE_PANE_ID: &str = "program-live-pane";
/// Container id of the title and counter the Live pane shows with no GPU.
pub const LIVE_TEXT_ID: &str = "program-live-text";
/// Container id of the Preview card.
pub const PREVIEW_ID: &str = "program-preview";
/// Container id of the area under the stage of the Preview.
pub const UNDER_STAGE_ID: &str = "program-under-stage";
/// Text input id of the add box.
pub const ADD_ID: &str = "program-add";

pub fn show(app: &App) -> Element<'_, Msg> {
    let v = &app.program;
    let page: Element<'_, Msg> = responsive(move |size| {
        let c = columns(size);
        let narrow = size.width < WIDE_FROM;
        row![
            ring(app, Target::ProgramList, deck(app)),
            ring(app, Target::ProgramPreview, preview(app, narrow)),
            right_column(app, &c),
        ]
        .spacing(ui_theme::SPACING)
        .padding([0, ui_theme::SPACING as u16])
        .height(Fill)
        .into()
    })
    .into();
    let mut layers = stack![page];
    if let Some(r) = results_card(app) {
        layers = layers.push(outside(CTRL_H + 8.0, HEAD_W, ProgramMsg::ResultsClose));
        layers = layers.push(at_header(r, CTRL_H * 2.0 + 8.0 + 6.0));
    }
    if let Some(m) = v.menu.as_ref().filter(|m| m.rename.is_none()) {
        layers = layers.push(
            mouse_area(at_header(opaque(menu_card(app, m)), 44.0))
                .on_press(p(ProgramMsg::MenuToggle)),
        );
    }
    if v.menu.as_ref().is_some_and(|m| m.rename.is_some()) {
        let w = HEAD_W - 2.0 * CTRL_H - 16.0;
        layers = layers.push(outside(0.0, w, ProgramMsg::RenameDone));
    }
    if v.confirm_clear {
        layers = layers.push(clear_dialog(app));
    }
    layers.into()
}

/// The right column: the Live pane when it fits, then the explorer.
fn right_column<'a>(app: &'a App, c: &Columns) -> Element<'a, Msg> {
    let mut col = column![].spacing(ui_theme::SPACING);
    if c.live {
        col = col.push(live_pane(app, c));
    }
    container(col.push(crate::view::explorer::show(app, c.right)))
        .id(RIGHT_COLUMN_ID)
        .width(c.right)
        .height(Fill)
        .into()
}

/// A picture of what the projector shows. It takes no input.
fn live_pane<'a>(app: &'a App, c: &Columns) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let picture = live_picture(
        app,
        c.right - 2.0 * ui_theme::SPACING,
        c.picture_h,
        "program_live",
    );
    card(column![container(live_tag(s)).height(22).center_y(22), picture].spacing(10))
        .id(LIVE_PANE_ID)
        .width(Fill)
        .style(ui_theme::live_card)
        .into()
}

/// The live picture `w` by `h` drawn under the scene key `key`, with every
/// state of the projector.
pub(crate) fn live_picture<'a>(
    app: &'a App,
    w: f32,
    h: f32,
    key_name: &'static str,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    let live = &app.live;
    let note = |t: &str, color| -> Element<'a, Msg> {
        text(t.to_string()).size(13).color(color).center().into()
    };
    let chip = |glyph, label: &str| {
        container(
            row![icon(glyph, 12.0), text(label.to_string()).size(12)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([2, 6])
        .style(ui_theme::tile_label)
    };
    let loaded = live.present.is_loaded();
    let frame: Element<'a, Msg> = if !loaded {
        note(&s.live_pane_empty, pal.muted)
    } else if live.present.blank {
        chip(Icon::EyeOff, &s.blank).id(LIVE_BLANK_ID).into()
    } else if live.video_failed() {
        note(&s.live_video_failed, pal.danger)
    } else if live.on_video() && live.player.is_none() {
        note(&s.videos_opening, pal.muted)
    } else if app.gpu_ok {
        // Twice the drawn size so text stays sharp on a dense screen.
        let size = ((2.0 * w) as u32, (2.0 * h) as u32);
        scene_view(key(key_name), live.scene(size, app.now))
    } else {
        let counter = format!(
            "{} / {}",
            live.present.index + 1,
            live.present.slide_count()
        );
        container(
            column![
                text(live.present.title.as_str()).size(12).center(),
                text(counter).size(12).color(pal.muted),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .id(LIVE_TEXT_ID)
        .into()
    };
    let mut picture = stack![container(frame).center(Fill)];
    if loaded && app.projectors.is_empty() {
        picture = picture.push(
            container(chip(Icon::MonitorOff, &s.projector_off_tag))
                .padding(6)
                .width(Fill)
                .height(Fill),
        );
    }
    container(picture)
        .width(w)
        .height(h)
        .style(ui_theme::thumb_frame)
        .into()
}

/// `r` as a wrapping row when `wrap` is set. A wrapping row puts each
/// `Fill` child on a line of its own, so only a narrow page wraps.
fn wrap_if<'a>(r: Row<'a, Msg>, wrap: bool) -> Element<'a, Msg> {
    if wrap {
        r.wrap().vertical_spacing(4).into()
    } else {
        r.into()
    }
}

/// A click layer that sends `msg` on a click anywhere but a hole of width
/// `w` and height `CTRL_H` on the header, `top` below its top.
fn outside<'a>(top: f32, w: f32, msg: ProgramMsg) -> Element<'a, Msg> {
    let hit =
        |w: Length, h: Length| mouse_area(space().width(w).height(h)).on_press(p(msg.clone()));
    let band = Length::Fixed(CTRL_H);
    column![
        hit(Fill, Length::Fixed(ui_theme::SPACING + top)),
        row![
            hit(Length::Fixed(2.0 * ui_theme::SPACING), band),
            space().width(w).height(band),
            hit(Fill, band),
        ],
        hit(Fill, Fill),
    ]
    .into()
}

fn p(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

/// `card` placed over the list with its left and right edges on the
/// header, `top` below the top of the header.
fn at_header<'a>(card: impl Into<Element<'a, Msg>>, top: f32) -> Element<'a, Msg> {
    container(container(card).width(HEAD_W))
        .width(Fill)
        .height(Fill)
        .align_x(Alignment::Start)
        .align_y(Alignment::Start)
        .padding(
            iced::Padding::ZERO
                .left(2.0 * ui_theme::SPACING)
                .top(ui_theme::SPACING + top),
        )
        .into()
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

/// `1 page` or `12 pages`. Nothing for no pages.
fn pages_label(s: &Strings, n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some(s.program_one_page.clone()),
        n => Some(s.program_pages_fmt.replace("{}", &n.to_string())),
    }
}

/// A key pill for `action`. Nothing when the action has no key.
fn pill<'a>(action: Action) -> Option<Element<'a, Msg>> {
    let k = shortcuts::hint(action);
    (!k.is_empty()).then(|| hint::key(k))
}

/// One line of text cut at `max` characters and never wrapped.
fn line<'a>(t: &str, max: usize, size: f32) -> iced::widget::Text<'a> {
    text(shorten(t, max))
        .size(size)
        .wrapping(text::Wrapping::None)
}

/// `body` with a tooltip that reads the name, two spaces, then the key.
pub(crate) fn tip<'a>(
    body: impl Into<Element<'a, Msg>>,
    label: &str,
    action: Option<Action>,
) -> Element<'a, Msg> {
    let k = action.map(shortcuts::hint).unwrap_or_default();
    let label = if k.is_empty() {
        label.to_string()
    } else {
        format!("{label}  {k}")
    };
    tooltip(
        body,
        container(text(label).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    )
    .into()
}

/// A button body: `icon_` then `label` then the pill of `action`, centered
/// in the height of the button.
fn body<'a>(
    icon_: Option<(Icon, f32)>,
    label: &str,
    size: f32,
    bold: bool,
    action: Option<Action>,
) -> Element<'a, Msg> {
    let mut r: Row<'a, Msg> = row![].spacing(8).align_y(Alignment::Center);
    if let Some((i, s)) = icon_ {
        r = r.push(icon(i, s));
    }
    let mut t = text(label.to_string())
        .size(size)
        .wrapping(text::Wrapping::None);
    if bold {
        t = t.font(ui_theme::BOLD);
    }
    r = r.push(t);
    if let Some(k) = action.and_then(pill) {
        r = r.push(k);
    }
    container(r).center_y(Fill).into()
}

/// A square icon button with the outlined style.
fn icon_button<'a>(glyph: Icon, size: f32, msg: Option<Msg>) -> button::Button<'a, Msg> {
    button(container(icon(glyph, size)).center(Fill))
        .width(CTRL_H)
        .height(CTRL_H)
        .padding(0)
        .style(ui_theme::outline_button)
        .on_press_maybe(msg)
}

/// A confirm card body: the warning icon, a title, then the name cut to
/// fill and a muted fact after it.
fn ask_block<'a>(title: &str, name: &str, fact: String) -> Element<'a, Msg> {
    let pal = ui_theme::palette();
    row![
        icon(Icon::TriangleAlert, 18.0).color(pal.danger),
        column![
            text(title.to_string())
                .size(14)
                .font(ui_theme::BOLD)
                .wrapping(text::Wrapping::None),
            row![
                container(line(name, NAME_CHARS, 13.0).font(ui_theme::BOLD))
                    .width(Length::Shrink)
                    .max_width(HEAD_W - 120.0)
                    .clip(true),
                text(format!("· {fact}"))
                    .size(13)
                    .color(pal.muted)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(6),
        ]
        .spacing(4)
        .width(Fill),
    ]
    .spacing(10)
    .into()
}

/// Cancel with its Esc pill and a danger button, both 32 high, at the right.
fn ask_buttons<'a>(
    s: &Strings,
    cancel: ProgramMsg,
    go: (Icon, &str, ProgramMsg),
) -> Element<'a, Msg> {
    let (glyph, label, msg) = go;
    let keep = button(body(None, &s.cancel, 13.0, false, Some(Action::Clear)))
        .height(32)
        .padding([0, 12])
        .style(ui_theme::outline_button)
        .on_press(p(cancel));
    let mut go_body = row![body(Some((glyph, 14.0)), label, 13.0, true, None)]
        .spacing(8)
        .align_y(Alignment::Center);
    // Only the Clear dialog takes Enter.
    if matches!(msg, ProgramMsg::Clear) {
        go_body = go_body.push(hint::key("↵"));
    }
    let go = button(go_body)
        .height(32)
        .padding([0, 12])
        .style(ui_theme::danger_button)
        .on_press(p(msg));
    row![space::horizontal(), keep, go].spacing(8).into()
}

/// The dialog that asks before the list is cleared, over a scrim. A click
/// on the scrim or Cancel keeps the list.
fn clear_dialog(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let name = v.programs.get(v.open).map_or("", |p| p.name.as_str());
    let dialog = container(
        column![
            ask_block(&s.program_clear_title, name, points_label(s, v.deck.len())),
            ask_buttons(
                s,
                ProgramMsg::CancelDrag,
                (Icon::ListX, &s.program_clear_list, ProgramMsg::Clear),
            ),
        ]
        .spacing(16),
    )
    .width(400)
    .padding(16)
    .style(ui_theme::popover);
    mouse_area(
        container(opaque(dialog))
            .center(Fill)
            .style(ui_theme::scrim),
    )
    .on_press(p(ProgramMsg::CancelDrag))
    .into()
}

/// The program menu: the filter, the programs, then New, Rename and Delete.
/// While it asks before a delete it holds the confirm block instead.
fn menu_card<'a>(app: &'a App, m: &'a program::Menu) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let content: Element<'a, Msg> = if m.confirm_delete {
        let open = &v.programs[v.open];
        container(
            column![
                ask_block(
                    &s.program_delete_title,
                    &open.name,
                    points_label(s, open.points.len())
                ),
                ask_buttons(
                    s,
                    ProgramMsg::MenuToggle,
                    (Icon::Trash, &s.program_delete, ProgramMsg::DeleteConfirm),
                ),
            ]
            .spacing(10),
        )
        .padding(8)
        .into()
    } else {
        let mut rows = column![].spacing(0);
        let shown = program::menu_rows(app);
        if shown.is_empty() {
            rows = rows.push(
                container(text(&s.program_no_match).size(13).color(pal.muted)).padding([10, 8]),
            );
        }
        for (at, i) in shown.into_iter().enumerate() {
            let prog = &v.programs[i];
            let open = i == v.open;
            let mark: Element<'a, Msg> = if open {
                icon(Icon::Check, 15.0).color(pal.accent).width(16).into()
            } else {
                space::horizontal().width(16).into()
            };
            let mut name = line(&prog.name, NAME_CHARS, 14.0);
            if open {
                name = name.font(ui_theme::BOLD);
            }
            rows = rows.push(
                button(
                    container(
                        row![
                            mark,
                            container(name).width(Fill).clip(true),
                            text(points_label(s, prog.points.len()))
                                .size(12)
                                .color(pal.muted)
                                .wrapping(text::Wrapping::None),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .center_y(Fill),
                )
                .height(38)
                .padding([0, 8])
                .width(Fill)
                .style(ui_theme::pick_row(at == m.at))
                .on_press(p(ProgramMsg::Switch(i))),
            );
        }
        let filter = text_input(&s.program_find, &m.filter)
            .id(program::MENU_FILTER_ID)
            .on_input(|t| p(ProgramMsg::MenuFilter(t)))
            .on_submit(p(ProgramMsg::GoLive))
            .icon(crate::widgets::icon::input_icon(Icon::Search, 15.0))
            .style(ui_theme::field_input)
            .padding([8.5, 10.0])
            .size(14);
        let action = |glyph: Icon, label: &str, key: Option<Action>, danger: bool, msg| {
            let color = if danger { pal.danger } else { pal.text };
            let mut r = row![
                icon(glyph, 15.0).color(color).width(16),
                text(label.to_string())
                    .size(14)
                    .color(color)
                    .width(Fill)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if let Some(k) = key.and_then(pill) {
                r = r.push(k);
            }
            button(container(r).center_y(Fill))
                .height(38)
                .padding([0, 8])
                .width(Fill)
                .style(ui_theme::pick_row(false))
                .on_press(p(msg))
        };
        column![
            filter,
            container(scrollable(rows).height(iced::Shrink).width(Fill)).padding([4, 0]),
            container(rule::horizontal(1).style(ui_theme::divider)).padding([5, 0]),
            action(
                Icon::Plus,
                &s.program_new,
                Some(Action::NewProgram),
                false,
                ProgramMsg::New,
            ),
            action(
                Icon::Pencil,
                &s.program_rename,
                Some(Action::Rename),
                false,
                ProgramMsg::RenameStart,
            ),
            action(
                Icon::Trash,
                &s.program_delete,
                None,
                true,
                ProgramMsg::DeleteAsk,
            ),
        ]
        .into()
    };
    container(content)
        .padding(6)
        .width(Fill)
        .max_height(520)
        .style(ui_theme::popover)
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

pub(crate) fn file_icon(kind: Kind) -> Icon {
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
        Point::Text { .. } => Icon::Type,
    }
}

/// Why a missing row cannot go live.
fn missing_why<'a>(s: &'a Strings, point: &Point) -> &'a str {
    match point {
        Point::File { .. } => &s.program_missing,
        Point::Hymn { .. } => &s.program_missing_hymn,
        Point::Bible { .. } => &s.program_missing_version,
        // A text point is never missing.
        Point::Text { .. } => "",
    }
}

/// The left column: the header, the rows or the empty card, the footer.
fn deck(app: &App) -> Element<'_, Msg> {
    let v = &app.program;
    let body: Element<'_, Msg> = if v.deck.is_empty() {
        empty_card(app)
    } else {
        let live = program::live_item(app);
        let mut rows = column![].spacing(0);
        for (i, item) in v.deck.items().iter().enumerate() {
            rows = rows.push(deck_row(app, i, item, live));
        }
        scrollable(container(rows).padding(iced::Padding::ZERO.right(10)))
            .height(Fill)
            .into()
    };
    let col = column![header(app), body, footer(app)].spacing(10);
    let style = if v.hover {
        ui_theme::card_hover
    } else {
        ui_theme::card
    };
    card(col).width(DECK_W).height(Fill).style(style).into()
}

/// Line 1: the switcher, Add files and Clear. Line 2: the add box.
fn header(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let renaming = v.menu.as_ref().and_then(|m| m.rename.as_ref());
    let first: Element<'_, Msg> = match renaming {
        Some(r) => rename_field(app, r),
        None => switcher(app),
    };
    let add = tip(
        icon_button(Icon::Plus, 18.0, Some(p(ProgramMsg::Add))),
        &s.media_add,
        Some(Action::AddFiles),
    );
    let clear = tip(
        icon_button(
            Icon::ListX,
            17.0,
            (!v.deck.is_empty()).then_some(p(ProgramMsg::Clear)),
        ),
        &s.program_clear_list,
        Some(Action::ClearProgram),
    );
    column![
        row![
            first,
            container(add).id(ADD_FILES_ID),
            container(clear).id(CLEAR_ID),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        ring(app, Target::ProgramAdd, add_field(app)),
    ]
    .spacing(8)
    .width(HEAD_W)
    .into()
}

/// A button drawn like a pick list: the open program, its count, the key and a chevron.
fn switcher(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let open = v.programs.get(v.open);
    let name = open.map_or("", |p| p.name.as_str());
    let mut r = row![
        icon(Icon::List, 15.0).color(pal.muted),
        container(line(name, SWITCHER_CHARS, 14.0).font(ui_theme::BOLD))
            .width(Fill)
            .clip(true),
        text(points_label(s, v.deck.len()))
            .size(12)
            .color(pal.muted)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    if let Some(k) = pill(Action::ProgramMenu) {
        r = r.push(k);
    }
    r = r.push(icon(Icon::ChevronDown, 15.0).color(pal.muted));
    button(container(r).center_y(Fill))
        .height(CTRL_H)
        .padding([0, 10])
        .width(Fill)
        .style(ui_theme::select_button)
        .on_press(p(ProgramMsg::MenuToggle))
        .into()
}

/// The switcher while it renames the open program.
fn rename_field<'a>(app: &'a App, name: &'a str) -> Element<'a, Msg> {
    let pal = ui_theme::palette();
    let field = text_input(&app.core.strings.program_name_hint, name)
        .id(program::RENAME_ID)
        .on_input(|t| p(ProgramMsg::RenameEdit(t)))
        .on_submit(p(ProgramMsg::RenameDone))
        .style(ui_theme::bare_input)
        .padding(0)
        .size(14);
    container(
        row![
            icon(Icon::Pencil, 15.0).color(pal.muted),
            field,
            hint::key("↵"),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .height(CTRL_H)
    .padding([0, 10])
    .width(Fill)
    .center_y(CTRL_H)
    .style(ui_theme::focus_box)
    .into()
}

/// The add box with the key pill of the search shortcut inside its right end.
fn add_field(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let add = &app.program.add;
    let hint_text = if add.replace.is_some() {
        &s.program_locate_hint
    } else {
        &s.program_add_hint
    };
    let field = text_input(hint_text, &add.query)
        .id(ADD_ID)
        .on_input(|t| p(ProgramMsg::Query(t)))
        .on_submit(p(ProgramMsg::ResultPick(add.at)))
        .icon(crate::widgets::icon::input_icon(Icon::Search, 16.0))
        .style(ui_theme::field_input)
        .padding(iced::Padding::from([8.5, 10.0]).right(48))
        .size(14);
    let mut layers = stack![crate::widgets::cmd_key::cmd_key("l", field)];
    if let Some(k) = pill(Action::FocusSearch) {
        layers = layers.push(
            container(k)
                .align_right(Fill)
                .center_y(Fill)
                .padding(iced::Padding::ZERO.right(10)),
        );
    }
    layers.into()
}

/// The empty list, also the place to drop files.
fn empty_card(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    container(
        column![
            text(&s.program_empty_title).size(14).font(ui_theme::BOLD),
            text(&s.program_empty)
                .size(14)
                .color(ui_theme::palette().muted)
                .center(),
        ]
        .spacing(6)
        .align_x(Alignment::Center),
    )
    .padding(20)
    .center(Fill)
    .style(ui_theme::empty_card)
    .into()
}

/// The count at the left and the removal toast at the right.
fn footer(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let muted = ui_theme::palette().muted;
    let mut left = row![
        text(points_label(s, v.deck.len()))
            .size(13)
            .color(muted)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(8);
    if v.skipped > 0 {
        left = left.push(
            line(
                &s.media_skipped_fmt.replace("{}", &v.skipped.to_string()),
                30,
                13.0,
            )
            .color(muted),
        );
    }
    let mut r = row![container(left).width(Fill).clip(true)]
        .spacing(8)
        .align_y(Alignment::Center);
    if let Some(t) = program::removal_toast(app) {
        r = r.push(toast(s, t));
    }
    column![
        rule::horizontal(1).style(ui_theme::divider),
        container(r).height(40).padding(iced::Padding::ZERO.top(8)),
    ]
    .into()
}

/// The fixed size removal toast with Undo. Only the title is cut.
fn toast<'a>(s: &'a Strings, title: &'a str) -> Element<'a, Msg> {
    let mut undo = row![
        text(&s.program_undo)
            .size(13)
            .font(ui_theme::BOLD)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if let Some(k) = pill(Action::Undo) {
        undo = undo.push(k);
    }
    let undo = button(container(undo).center_y(Fill))
        .height(26)
        .padding(iced::Padding::from([0, 6]).left(8))
        .style(ui_theme::undo_button)
        .on_press(p(ProgramMsg::Undo));
    container(
        row![
            text(&s.program_removed)
                .size(13)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
            container(line(title, TOAST_CHARS, 13.0))
                .width(Fill)
                .clip(true),
            undo,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(TOAST_W)
    .height(34)
    .padding(iced::Padding::from([0, 6]).left(10))
    .center_y(34)
    .style(ui_theme::toast)
    .into()
}

fn group_caption(s: &Strings, g: Group) -> &str {
    match g {
        Group::Reference => &s.group_reference,
        Group::Hymns => &s.tab_hymns,
        Group::VerseText => &s.group_verses,
        Group::Files => &s.group_files,
        Group::New => "",
    }
}

fn hit_icon(hit: &AddHit) -> Icon {
    match hit {
        AddHit::File(path) => sda_core::media::kind_of(path).map_or(Icon::BookOpen, file_icon),
        AddHit::Reference(_) | AddHit::Verse(..) => Icon::BookOpen,
        AddHit::Hymn(_) => Icon::Music,
        AddHit::NewText => Icon::Type,
    }
}

/// The header of a result group: its caption, and on the Hymns group the
/// hymnal choice with its key.
fn group_head<'a>(app: &'a App, g: Group) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let mut r = row![ui_theme::section_label(group_caption(s, g)).width(Fill)]
        .spacing(8)
        .align_y(Alignment::Center);
    let hymnals = program::add_hymnals(app);
    if g == Group::Hymns && hymnals.len() > 1 {
        let mut pick = row![].spacing(2);
        for (name, label, active) in hymnals {
            pick = pick.push(
                button(container(line(&label, 8, 12.0).font(ui_theme::BOLD)).center_y(Fill))
                    .height(26)
                    .padding([0, 9])
                    .style(ui_theme::hymnal_segment(active))
                    .on_press(p(ProgramMsg::AddHymnal(name))),
            );
        }
        r = r.push(container(pick).padding(2).style(ui_theme::hymnal_track));
        if let Some(k) = pill(Action::NextHymnal) {
            r = r.push(k);
        }
    }
    column![
        container(r).height(36).padding([0, 4]).center_y(36),
        rule::horizontal(1).style(ui_theme::divider),
    ]
    .into()
}

/// One result: the kind tile, the title over its second line, the source tag.
fn result_row<'a>(app: &'a App, hit: &'a AddHit, active: bool, msg: Msg) -> Element<'a, Msg> {
    let pal = ui_theme::palette();
    let tile = container(icon(hit_icon(hit), 15.0).color(pal.muted))
        .width(28)
        .height(28)
        .center_x(28)
        .center_y(28)
        .style(ui_theme::icon_tile);
    let lines = column![
        line(&program::hit_label(app, hit), RESULT_CHARS, 14.0),
        line(&program::hit_detail(app, hit), RESULT_DETAIL_CHARS, 12.0).color(pal.muted),
    ]
    .spacing(2);
    let mut r = row![tile, container(lines).width(Fill).clip(true)]
        .spacing(10)
        .align_y(Alignment::Center);
    if let Some(tag) = program::hit_tag(app, hit) {
        r = r.push(
            container(line(&tag, 10, 10.0).font(ui_theme::BOLD))
                .padding([3, 6])
                .style(ui_theme::source_tag),
        );
    }
    button(container(r).center_y(Fill))
        .height(48)
        .padding([0, 8])
        .width(Fill)
        .style(ui_theme::pick_row(active))
        .on_press(msg)
        .into()
}

/// The key hints at the foot of the results.
fn results_foot(s: &Strings) -> Element<'_, Msg> {
    let muted = ui_theme::palette().muted;
    let word = |t: &str| text(t.to_string()).size(12).color(muted);
    row![
        row![hint::key("↑"), hint::key("↓"), word(&s.results_move)]
            .spacing(4)
            .align_y(Alignment::Center),
        row![hint::key("↵"), word(&s.results_add)]
            .spacing(4)
            .align_y(Alignment::Center),
        row![hint::key("Esc"), word(&s.close)]
            .spacing(4)
            .align_y(Alignment::Center),
    ]
    .spacing(14)
    .align_y(Alignment::Center)
    .into()
}

/// The results card under the add box, or the no match line. `None` while
/// the results are closed.
fn results_card(app: &App) -> Option<Element<'_, Msg>> {
    let s = &app.core.strings;
    let add = &app.program.add;
    let query = add.query.trim();
    if !program::results_shown(app) {
        if !(add.open && add.results.is_empty() && !query.is_empty()) {
            return None;
        }
        let none = s.results_none_fmt.replace("{}", &shorten(query, 24));
        let new = Msg::Editor(crate::msg::EditorMsg::NewText(query.to_string()));
        return Some(opaque(
            container(column![
                container(line(&none, 48, 13.0).color(ui_theme::palette().muted))
                    .padding([14, 8])
                    .width(Fill)
                    .clip(true),
                rule::horizontal(1).style(ui_theme::divider),
                result_row(app, &AddHit::NewText, false, new),
            ])
            .padding([4, 6])
            .width(Fill)
            .style(ui_theme::popover),
        ));
    }
    let mut list = column![].spacing(0);
    let mut last = None;
    for (i, hit) in add.results.iter().enumerate() {
        let g = program::hit_group(hit);
        if last != Some(g) {
            list = list.push(match g {
                Group::New => rule::horizontal(1).style(ui_theme::divider).into(),
                _ => group_head(app, g),
            });
            last = Some(g);
        }
        let pick = p(ProgramMsg::ResultPick(i));
        list = list.push(result_row(app, hit, i == add.at, pick));
    }
    Some(opaque(
        container(
            column![
                scrollable(list).height(iced::Shrink).width(Fill),
                rule::horizontal(1).style(ui_theme::divider),
                container(results_foot(s))
                    .height(34)
                    .padding([0, 6])
                    .center_y(34),
            ]
            .spacing(4),
        )
        .padding(iced::Padding::from([4, 6]).bottom(0))
        .width(Fill)
        .max_height(560)
        .style(ui_theme::popover),
    ))
}

/// The library abbreviation for a hymn point, else its name.
fn hymnal_abbr(app: &App, library: &str) -> String {
    app.core
        .cfg
        .libraries
        .iter()
        .find(|l| l.name == library)
        .and_then(|l| l.abbreviation.clone())
        .unwrap_or_else(|| library.to_string())
}

/// One point row: number, kind tile, title over its second line, then the
/// LIVE tag or the Locate button.
fn deck_row<'a>(app: &'a App, i: usize, item: &'a Item, live: Option<usize>) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
    let plays = program::music_playing(app) && v.music.as_ref().and_then(|m| m.id) == Some(item.id);
    let is_live = live == Some(i) || plays;
    let done = !is_live && v.done.contains(&item.id);
    // A done row shows at half strength. Iced has no opacity for a whole
    // row, so each color takes the alpha.
    let fade = |c: iced::Color| {
        if done {
            iced::Color { a: c.a * 0.5, ..c }
        } else {
            c
        }
    };
    let tile: Element<'a, Msg> = match v.thumbs.get(&item.id) {
        _ if item.missing => icon(Icon::TriangleAlert, 16.0).color(pal.warning).into(),
        Some(h) => image(h.clone())
            .width(TILE)
            .height(TILE)
            .content_fit(ContentFit::Cover)
            .border_radius(6.0)
            .opacity(if done { 0.5_f32 } else { 1.0 })
            .into(),
        None => icon(kind_icon(&item.point), 16.0)
            .color(fade(pal.muted))
            .into(),
    };
    let tile = container(tile)
        .width(TILE)
        .height(TILE)
        .center_x(TILE)
        .center_y(TILE)
        .style(ui_theme::icon_tile);
    let needs = program::waits_on_converter(app, item);
    let trailing = if is_live {
        LIVE_TAG_W
    } else if item.missing {
        LOCATE_W
    } else {
        0.0
    };
    let room = ROW_TEXT_W - trailing;
    let title = text(short_name(
        &program::title(app, item),
        (room / CHAR_W_14).max(4.0) as usize,
    ))
    .size(14)
    .color(fade(pal.text))
    .wrapping(text::Wrapping::None);
    let (sub, sub_color) = if item.missing {
        (missing_why(s, &item.point).to_string(), pal.warning)
    } else if needs {
        (s.program_needs_converter.clone(), pal.warning)
    } else if let (Point::Text { .. }, Some(n)) = (&item.point, &item.note) {
        (n.clone(), pal.warning)
    } else if let Some(e) = item.error.as_ref().or(item.note.as_ref()) {
        (e.clone(), pal.danger)
    } else {
        (second_line(app, item), pal.muted)
    };
    let meta = column![
        title,
        line(&sub, (room / CHAR_W_12).max(4.0) as usize, 12.0).color(fade(sub_color)),
    ]
    .spacing(2)
    .width(Fill)
    .clip(true);
    let number = text((i + 1).to_string())
        .size(13)
        .font(ui_theme::BOLD)
        .color(fade(pal.muted))
        .width(NUM_W)
        .align_x(iced::alignment::Horizontal::Right)
        .wrapping(text::Wrapping::None);
    let mut r = row![number, tile, meta]
        .spacing(10)
        .align_y(Alignment::Center);
    if is_live {
        r = r.push(container(live_tag(s)).id(LIVE_TAG_ID));
    }
    if item.missing {
        r = r.push(locate_button(s, i));
    }
    let dragged = v.drag.as_ref().is_some_and(|d| d.id == item.id);
    let selected = v.selected == Some(i) || dragged;
    let body = container(r)
        .padding(iced::Padding::from([0, 10]).left(6))
        .width(Fill)
        .height(ROW_H)
        .align_y(iced::Center)
        .style(ui_theme::program_row(selected, is_live));
    let body: Element<'a, Msg> = if selected || is_live {
        body.into()
    } else {
        hover(
            body,
            container(space::horizontal())
                .width(Fill)
                .height(ROW_H)
                .style(ui_theme::row_hover),
        )
    };
    let cursor = if v.drag.is_some() {
        iced::mouse::Interaction::Grabbing
    } else {
        iced::mouse::Interaction::Grab
    };
    let mut area = mouse_area(body)
        .on_press(p(ProgramMsg::Press(i)))
        .on_enter(p(ProgramMsg::Enter(i)))
        .on_double_click(p(ProgramMsg::GoLiveAt(i)))
        .interaction(cursor);
    if let Point::Text { .. } = item.point {
        area = area.on_right_press(p(ProgramMsg::EditPoint(i)));
    }
    area.into()
}

/// A text point whose picture is not on this computer. It goes live on
/// the live theme and Locate under the preview picks a new picture. The
/// row keeps its room for the whole warning.
fn picture_gone(app: &App, item: &Item) -> bool {
    app.program.issues.get(&item.id) == Some(&program::LookIssue::PictureGone)
}

/// The LIVE tag: accent fill, on_accent text.
pub(crate) fn live_tag<'a>(s: &Strings) -> Element<'a, Msg> {
    container(
        text(s.live.to_uppercase())
            .size(10)
            .font(ui_theme::BOLD)
            .wrapping(text::Wrapping::None),
    )
    .padding([3, 6])
    .style(ui_theme::live_tag)
    .into()
}

/// The BLANK tag that takes the place of the LIVE tag while the output is blank.
pub(crate) fn blank_tag<'a>(s: &Strings) -> Element<'a, Msg> {
    container(
        text(s.blank.to_uppercase())
            .size(10)
            .font(ui_theme::BOLD)
            .wrapping(text::Wrapping::None),
    )
    .padding([3, 6])
    .style(ui_theme::source_tag)
    .into()
}

/// The Locate button of a missing point.
fn locate_button<'a>(s: &Strings, i: usize) -> Element<'a, Msg> {
    button(
        container(
            text(s.program_locate.clone())
                .size(13)
                .font(ui_theme::BOLD)
                .wrapping(text::Wrapping::None),
        )
        .center_y(Fill),
    )
    .height(28)
    .padding([0, 10])
    .style(ui_theme::locate_button)
    .on_press(p(ProgramMsg::Locate(i)))
    .into()
}

/// The second line of a row: the kind, then one or two facts such as the
/// hymnal, the Bible version, the slide count or the length.
fn second_line(app: &App, item: &Item) -> String {
    let s = &app.core.strings;
    let slides = slides_label(s, item.slides.len());
    let length = app.program.durations.get(&item.id).map(|d| format_time(*d));
    let facts = match &item.point {
        Point::Hymn { library, .. } => vec![Some(hymnal_abbr(app, library)), slides],
        Point::Bible { version, .. } => vec![Some(app.bible.abbreviation(version)), slides],
        Point::File { kind, .. } => match kind {
            Kind::Image => vec![],
            Kind::Video | Kind::Audio => vec![length],
            Kind::Pptx if program::converting(app, item) => vec![Some(s.status_rendering.clone())],
            // Before the check ends the kind word stands alone.
            Kind::Pptx
                if item.slides.is_empty() && item.path().is_some_and(media::needs_converter) =>
            {
                vec![]
            }
            Kind::Pptx => vec![pages_label(s, item.slides.len())],
        },
        Point::Text { look, .. } => vec![Some(match look {
            Look::LiveTheme => s.bg_live_theme.clone(),
            Look::Theme { name } => name.clone(),
            Look::Picture { .. } => s.bg_picture.clone(),
        })],
    };
    std::iter::once(program::kind_word(s, &item.point))
        .chain(facts.into_iter().flatten())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The preview card: the header, the stage, the area under it, the actions.
fn preview(app: &App, narrow: bool) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let pal = ui_theme::palette();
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
    let stage = container(frame)
        .width(Fill)
        .height(Fill)
        .align_x(iced::Center)
        .align_y(iced::Center)
        .style(ui_theme::thumb_frame);
    let text_row = v
        .selected
        .filter(|_| hit.is_none() && matches!(item.map(|i| &i.point), Some(Point::Text { .. })));
    let stage: Element<'_, Msg> = match text_row {
        Some(i) => mouse_area(stage)
            .on_right_press(p(ProgramMsg::EditPoint(i)))
            .into(),
        None => stage.into(),
    };
    let item = item.filter(|_| hit.is_none());
    let live = program::live_item(app);
    let is_live = v.selected.is_some() && v.selected == live && item.is_some();

    let mut head = row![ui_theme::section_label(&s.preview)]
        .spacing(10)
        .align_y(Alignment::Center);
    let meta = if hit.is_some() {
        head = head.push(
            container(
                text(s.search_result.to_uppercase())
                    .size(10)
                    .font(ui_theme::BOLD)
                    .wrapping(text::Wrapping::None),
            )
            .padding([3, 6])
            .style(ui_theme::search_tag),
        );
        match v.selected {
            Some(i) => s.add_after_fmt.replace("{}", &(i + 1).to_string()),
            None => s.add_at_end.clone(),
        }
    } else if let (Some(i), Some(_)) = (v.selected, item) {
        if is_live {
            head = head.push(live_tag(s));
        }
        let mut m = s
            .program_point_fmt
            .replacen("{}", &(i + 1).to_string(), 1)
            .replacen("{}", &v.deck.len().to_string(), 1);
        if is_live {
            let slide = s
                .program_live_slide_fmt
                .replacen("{}", &(app.live.present.index + 1).to_string(), 1)
                .replacen("{}", &app.live.present.slide_count().to_string(), 1);
            m = format!("{m} · {slide}");
        }
        m
    } else {
        String::new()
    };
    head = head.push(
        container(line(&meta, 60, 13.0).color(pal.muted))
            .width(Fill)
            .clip(true),
    );

    let mut col = column![container(head).height(22).center_y(22), stage].spacing(10);
    if let Some(under) = under_stage(app, item, failed, hit.is_some(), is_live, narrow) {
        col = col.push(
            container(under)
                .id(UNDER_STAGE_ID)
                .height(UNDER_H)
                .width(Fill)
                .center_y(UNDER_H),
        );
    }
    col = col.push(actions(app, item, hit.is_some(), narrow));
    card(col).id(PREVIEW_ID).width(Fill).height(Fill).into()
}

/// The area under the stage: the thumbnails, the video transport or the
/// sound switch. `None` when the point has none of them.
fn under_stage<'a>(
    app: &'a App,
    item: Option<&'a Item>,
    failed: Option<&'a str>,
    searching: bool,
    is_live: bool,
    narrow: bool,
) -> Option<Element<'a, Msg>> {
    let v = &app.program;
    if searching {
        return None;
    }
    let live_slide = is_live
        .then(|| program::live_item(app).and_then(|i| program::live_page(app, i)))
        .flatten();
    if let Some(strip) = item
        .and_then(|i| hymn_thumbs(app, i, live_slide).or_else(|| bible_thumbs(app, i, live_slide)))
    {
        return Some(strip);
    }
    if let Some(i) = item.filter(|i| i.kind() == Some(Kind::Audio) && failed.is_none()) {
        return Some(screen_switch(app, i));
    }
    let mut col = column![].spacing(6);
    let mut any = false;
    if let Some(e) = &v.error {
        col = col.push(line(e, 80, 12.0).color(ui_theme::palette().danger));
        any = true;
    }
    if let Some(pl) = &v.player {
        col = col.push(transport(app, pl, narrow));
        any = true;
    }
    any.then(|| col.into())
}

/// The action row: Go Live, Remove and Locate, or Add to program for a
/// search result.
fn actions<'a>(
    app: &'a App,
    item: Option<&'a Item>,
    searching: bool,
    narrow: bool,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    if searching {
        let add = button(body(
            Some((Icon::Plus, 14.0)),
            &s.program_add_to,
            14.0,
            false,
            None,
        ))
        .height(CTRL_H)
        .padding([0, 14])
        .style(ui_theme::accent_button)
        .on_press(p(ProgramMsg::ResultPick(v.add.at)));
        return row![add, hint::key("↵")]
            .spacing(8)
            .align_y(Alignment::Center)
            .into();
    }
    let missing = item.is_some_and(|i| i.missing);
    let has_slides = (v.deck.items().iter().any(|i| !i.slides.is_empty())
        || v.selected.is_some_and(|i| program::ready(&v.deck, i)))
        && !missing;
    let go_live = button(body(
        Some((Icon::Play, 14.0)),
        &s.go_live,
        14.0,
        false,
        Some(Action::Present),
    ))
    .height(CTRL_H)
    .padding([0, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(has_slides.then_some(p(ProgramMsg::GoLive)));
    let remove = button(body(None, &s.remove, 14.0, false, Some(Action::Remove)))
        .height(CTRL_H)
        .padding([0, 14])
        .style(ui_theme::outline_button)
        .on_press_maybe(item.map(|_| p(ProgramMsg::RemoveSelected)));
    let mut r = row![go_live, remove].spacing(8).align_y(Alignment::Center);
    if let (Some(Point::Text { .. }), Some(i)) = (item.map(|i| &i.point), v.selected) {
        let edit = button(body(Some((Icon::Pencil, 14.0)), &s.edit, 14.0, false, None))
            .height(CTRL_H)
            .padding([0, 14])
            .style(ui_theme::outline_button)
            .on_press(p(ProgramMsg::EditPoint(i)));
        r = r.push(edit);
    }
    if let Some(Point::Hymn { path, library, .. }) = item.map(|i| &i.point) {
        r = r.push(crate::view::present::accompaniment_button(
            app,
            library,
            path,
            p(ProgramMsg::PlayAccompaniment),
        ));
    }
    if !narrow {
        r = r.push(space::horizontal());
    }
    let locate = missing || item.is_some_and(|i| picture_gone(app, i));
    if let (true, Some(i)) = (locate, v.selected) {
        r = r.push(locate_button(s, i));
    }
    wrap_if(r, narrow)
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
    let mut seg = row![].spacing(2);
    for (label, value) in choices {
        seg = seg.push(
            button(
                container(
                    text(label.to_string())
                        .size(13)
                        .wrapping(text::Wrapping::None),
                )
                .center_y(Fill),
            )
            .height(30)
            .padding([0, 12])
            .style(ui_theme::segment_button(value == screen))
            .on_press(p(ProgramMsg::Screen(value))),
        );
    }
    container(
        row![
            text(&s.program_screen)
                .size(12)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
            container(seg)
                .padding(2)
                .style(ui_theme::segment_track_on_card),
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
            (_, Some(i)) if program::waits_on_converter(app, i) => converter_frame(app, i),
            (Some(e), _) => text(e).size(13).color(pal.danger).center().into(),
            (None, Some(i)) if i.missing => missing_frame(app, i),
            // A sound has no picture, so its name fills the frame.
            (None, Some(i)) if i.kind() == Some(Kind::Audio) => sound_preview(app, i),
            _ => space::horizontal().into(),
        },
    }
}

/// The frame of a missing point: the warning, the name and why.
fn missing_frame<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    container(
        column![
            icon(Icon::TriangleAlert, 28.0).color(pal.warning),
            line(&program::title(app, item), 60, 15.0).color(iced::Color::WHITE),
            text(missing_why(s, &item.point))
                .size(13)
                .color(pal.warning)
                .center(),
        ]
        .spacing(ui_theme::SPACING / 2.0)
        .align_x(Alignment::Center),
    )
    .padding(ui_theme::SPACING)
    .into()
}

/// The frame of a point that waits on a converter: the file, why and what to do.
fn converter_frame<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let pal = ui_theme::palette();
    container(
        column![
            icon(Icon::Presentation, 28.0).color(pal.warning),
            line(&program::title(app, item), 60, 15.0).color(iced::Color::WHITE),
            text(&s.program_needs_long).size(13).center(),
            text(&s.program_install_hint)
                .size(13)
                .color(pal.muted)
                .center(),
            button(body(None, &s.detect_again, 14.0, false, None))
                .height(CTRL_H)
                .padding([0, 14])
                .style(ui_theme::outline_button)
                .on_press(Msg::Settings(SettingsMsg::DetectConverter)),
        ]
        .spacing(ui_theme::SPACING / 2.0)
        .align_x(Alignment::Center),
    )
    .padding(ui_theme::SPACING)
    .into()
}

/// The frame of the highlighted add box result: its first slide, else its
/// kind icon and its name.
fn hit_preview<'a>(app: &'a App, hit: &'a AddHit) -> Element<'a, Msg> {
    match (program::hit_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("program_add_preview"), scene),
        (Some(_), false) => text(&app.core.strings.gpu_unavailable)
            .size(13)
            .center()
            .into(),
        (None, _) => column![
            icon(hit_icon(hit), 24.0).color(ui_theme::palette().muted),
            line(&program::hit_label(app, hit), 60, 15.0).color(iced::Color::WHITE),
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
        line(&program::title(app, item), 60, 16.0).color(iced::Color::WHITE),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_x(Alignment::Center);
    if let Some(d) = app.program.durations.get(&item.id) {
        col = col.push(text(format_time(*d)).size(13).color(muted));
    }
    container(col).padding(ui_theme::SPACING).into()
}

const THUMB: (f32, f32) = (128.0, 72.0);
/// The tile border, so the slide sits inside it.
const THUMB_PAD: f32 = 2.0;

/// The slide strip of a hymn point, as on the Hymns tab.
fn hymn_thumbs<'a>(app: &'a App, item: &'a Item, live: Option<usize>) -> Option<Element<'a, Msg>> {
    let Point::Hymn { path, .. } = &item.point else {
        return None;
    };
    let hymn = app.core.searcher.as_ref()?.hymn_at(path)?;
    if hymn.slides.len() < 2 {
        return None;
    }
    Some(thumb_strip(app, hymn.slides.len(), live, |i, size| {
        present::hymn_scene(app, hymn, i, size)
    }))
}

/// The slide strip of a Bible point.
fn bible_thumbs<'a>(app: &'a App, item: &'a Item, live: Option<usize>) -> Option<Element<'a, Msg>> {
    if !matches!(item.point, Point::Bible { .. }) || item.slides.len() < 2 {
        return None;
    }
    Some(thumb_strip(app, item.slides.len(), live, |i, size| {
        program::bible_page_scene(app, item, i, size)
    }))
}

/// A row of `count` page tiles. A click previews that page and on the
/// live point also moves the projector. The tile of the live slide
/// carries the LIVE tag.
fn thumb_strip<'a>(
    app: &'a App,
    count: usize,
    live: Option<usize>,
    scene: impl Fn(usize, (u32, u32)) -> Option<std::sync::Arc<sda_render::Scene>>,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let mut strip = row![].spacing(8).align_y(Alignment::Center);
    for i in 0..count.min(MAX_THUMBS) {
        let inner: Element<'a, Msg> = match app
            .gpu_ok
            .then(|| scene(i, (THUMB.0 as u32, THUMB.1 as u32)))
            .flatten()
        {
            Some(scene) => scene_view(key(("program_thumb", i)), scene),
            None => space::horizontal().into(),
        };
        let number = container(text((i + 1).to_string()).size(11).font(ui_theme::BOLD))
            .padding([0, 4])
            .style(ui_theme::tile_label);
        let mut corner = row![number, space::horizontal()];
        if live == Some(i) {
            corner = corner.push(container(live_tag(s)).id(THUMB_LIVE_ID));
        }
        let tile = stack![inner, container(corner).width(Fill).height(Fill).padding(3)];
        strip = strip.push(
            button(tile)
                .width(THUMB.0 + 2.0 * THUMB_PAD)
                .height(THUMB.1 + 2.0 * THUMB_PAD)
                .padding(THUMB_PAD)
                .style(ui_theme::tile(
                    i == app.program.preview_page,
                    live.is_some(),
                ))
                .on_press(p(ProgramMsg::PreviewPage(i))),
        );
    }
    if count > MAX_THUMBS {
        strip = strip.push(
            text(format!("+{}", count - MAX_THUMBS))
                .size(13)
                .color(ui_theme::palette().muted),
        );
    }
    scrollable(container(strip).padding(iced::Padding::ZERO.bottom(8)))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(4)
                .margin(1)
                .scroller_width(4),
        ))
        .width(Fill)
        .into()
}

/// Play, the time, the seek bar, the step keys and the volume.
fn transport<'a>(app: &'a App, pl: &'a sda_media::Player, narrow: bool) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let muted = ui_theme::palette().muted;
    let dur = pl.duration();
    let playing = pl.state() == State::Playing;
    // While dragging the slider shows the scrub value. The seek runs once on release.
    let shown = app.program.scrub.unwrap_or(pl.position().as_secs_f32());
    let seek = slider(0.0..=dur.as_secs_f32().max(0.01), shown, |x| {
        p(ProgramMsg::Scrub(x))
    })
    .on_release(p(ProgramMsg::Seek(shown)))
    .step(0.1_f32);
    let shown_time = std::time::Duration::from_secs_f32(shown.max(0.0));
    let time = text(format!(
        "{} / {}",
        format_time(shown_time),
        format_time(dur)
    ))
    .size(13)
    .color(muted)
    .wrapping(text::Wrapping::None);
    let (glyph, label) = if playing {
        (Icon::Square, s.pause.as_str())
    } else {
        (Icon::Play, s.play.as_str())
    };
    let toggle = tip(
        button(container(icon(glyph, 15.0)).center(Fill))
            .width(34)
            .height(34)
            .padding(0)
            .style(ui_theme::outline_button)
            .on_press(p(ProgramMsg::Toggle)),
        label,
        None,
    );
    let mut keys = row![].spacing(4).align_y(Alignment::Center);
    for a in [Action::PreviewPrev, Action::PreviewNext] {
        if let Some(k) = pill(a) {
            keys = keys.push(k);
        }
    }
    keys = keys.push(text("10 s").size(12).color(muted));
    let volume = slider(0.0..=1.0, app.program.volume, |x| p(ProgramMsg::Volume(x)))
        .step(0.05_f32)
        .width(72);
    let mut r = row![
        toggle,
        time,
        seek,
        keys,
        icon(Icon::Volume, 14.0).color(muted),
        volume
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    if pl.muted() {
        r = r.push(tooltip(
            icon(Icon::EyeOff, 13.0).color(muted),
            container(text(&s.videos_muted_hint).size(12))
                .padding(6)
                .style(ui_theme::card),
            tooltip::Position::Top,
        ));
    }
    if pl.state() == State::Ended {
        r = r.push(text(&s.videos_ended).size(12).color(muted));
    }
    wrap_if(r, narrow)
}

#[cfg(test)]
mod tests {
    use super::columns;

    #[test]
    fn the_right_column_is_narrower_below_1128_and_drops_the_live_pane() {
        let c = columns(iced::Size::new(1280.0, 600.0));
        assert_eq!((c.right, c.live), (300.0, true));
        let c = columns(iced::Size::new(1128.0, 600.0));
        assert_eq!((c.right, c.live), (300.0, true));
        let c = columns(iced::Size::new(1127.0, 600.0));
        assert_eq!((c.right, c.live, c.picture_h), (240.0, false, 0.0));
        let c = columns(iced::Size::new(960.0, 500.0));
        assert_eq!((c.right, c.live), (240.0, false));
    }

    #[test]
    fn the_live_pane_gives_way_when_the_explorer_would_be_too_short() {
        let c = columns(iced::Size::new(1280.0, 430.0));
        assert!(c.live);
        assert_eq!(c.picture_h, 155.25);
        assert!(!columns(iced::Size::new(1280.0, 400.0)).live);
        assert!(!columns(iced::Size::new(1280.0, 300.0)).live);
    }

    #[test]
    fn the_picture_never_takes_more_than_45_percent_of_the_height() {
        let c = columns(iced::Size::new(1280.0, 330.0));
        assert!(c.picture_h <= 0.45 * 330.0 + 0.01);
    }

    #[test]
    fn the_smallest_window_gets_the_narrow_column_and_no_live_pane() {
        // 424 is the page height of a 960 by 640 window, per the UX spec.
        let c = columns(iced::Size::new(960.0, 424.0));
        assert_eq!((c.right, c.live, c.picture_h), (240.0, false, 0.0));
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
}
