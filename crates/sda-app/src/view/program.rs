//! Program tab view. The deck on the left, the preview and its transport
//! on the right.

use crate::app::App;
use crate::msg::{Msg, ProgramMsg};
use crate::shortcuts::{self, Action};
use crate::state::present::{self, MAX_THUMBS};
use crate::state::program;
use crate::ui_theme;
use crate::widgets::card::card;
use crate::widgets::hint::{self, labeled};
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    button, column, container, image, mouse_area, opaque, row, scrollable, slider, space, stack,
    text, text_input,
};
use iced::{Alignment, Element, Fill};
use sda_core::deck::Item;
use sda_core::media::{Kind, format_time};
use sda_core::program::{Point, Screen};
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
/// Container id of the name and the screen switch a sound row shows in the preview.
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

/// The program menu over the left column. A click outside closes it.
fn menu_card<'a>(app: &'a App, m: &'a program::Menu) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let muted = ui_theme::palette().muted;
    let ghost = |label: &str, msg: ProgramMsg| {
        button(
            text(label.to_string())
                .size(13)
                .wrapping(text::Wrapping::None),
        )
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press(p(msg))
    };
    let body: Element<'a, Msg> = if m.confirm_delete {
        let open = &v.programs[v.open];
        let ask = s
            .program_delete_ask_fmt
            .replacen("{}", &open.name, 1)
            .replacen("{}", &open.points.len().to_string(), 1);
        let delete = button(text(&s.program_delete).size(13))
            .padding([6, 12])
            .style(ui_theme::accent_button)
            .on_press(p(ProgramMsg::DeleteConfirm));
        column![
            text(ask).size(13),
            row![
                space::horizontal(),
                ghost(&s.close, ProgramMsg::MenuToggle),
                delete
            ]
            .spacing(ui_theme::SPACING / 2.0),
        ]
        .spacing(ui_theme::SPACING)
        .into()
    } else {
        let mut rows = column![].spacing(2);
        for (at, i) in program::menu_rows(app).into_iter().enumerate() {
            let prog = &v.programs[i];
            let count = s
                .program_points_fmt
                .replace("{}", &prog.points.len().to_string());
            let count = text(count).size(11).color(muted);
            if let (Some(r), true) = (&m.rename, i == v.open) {
                let field = text_input(&s.program_rename, r)
                    .id(program::RENAME_ID)
                    .on_input(|t| p(ProgramMsg::RenameEdit(t)))
                    .on_submit(p(ProgramMsg::RenameDone))
                    .style(ui_theme::input)
                    .padding([6, 10])
                    .size(13);
                rows = rows.push(row![field, count].spacing(6).align_y(Alignment::Center));
                continue;
            }
            let mut name = text(prog.name.as_str())
                .size(13)
                .width(Fill)
                .wrapping(text::Wrapping::None);
            // The open program is marked in the accent color.
            if i == v.open {
                name = name.color(ui_theme::palette().accent).font(ui_theme::BOLD);
            }
            rows = rows.push(
                button(row![name, count].spacing(6).align_y(Alignment::Center))
                    .padding([6, 8])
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
        let new = button(labeled(
            None,
            &s.program_new,
            13.0,
            Some(Action::NewProgram),
        ))
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press(p(ProgramMsg::New));
        let rename = button(labeled(None, &s.program_rename, 13.0, Some(Action::Rename)))
            .padding([6, 12])
            .style(ui_theme::ghost_button)
            .on_press(p(ProgramMsg::RenameStart));
        column![
            filter,
            scrollable(rows).height(iced::Shrink).width(Fill),
            row![new, rename, ghost(&s.program_delete, ProgramMsg::DeleteAsk)]
                .spacing(ui_theme::SPACING / 2.0),
        ]
        .spacing(ui_theme::SPACING)
        .into()
    };
    mouse_area(
        container(opaque(card(body).width(DECK_W + 80.0).max_height(520)))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::Start)
            .align_y(Alignment::Start)
            .padding(iced::Padding::ZERO.left(ui_theme::SPACING).top(40)),
    )
    .on_press(p(ProgramMsg::MenuToggle))
    .into()
}

/// The slide numbers of a row: `3`, `4-9`, or nothing for no slides.
/// The digit keys jump to them while the row is live.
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

fn kind_icon(point: &Point) -> Icon {
    match point.kind() {
        Some(Kind::Image) => Icon::Monitor,
        // shortcut: no sound glyph in the icon font, subset one in if rows read unclear.
        Some(Kind::Video | Kind::Audio) => Icon::Play,
        Some(Kind::Pptx) | None => Icon::BookOpen,
    }
}

/// The deck: its head, then the rows or the empty hint, then the count.
fn deck(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let muted = ui_theme::palette().muted;
    let add = button(labeled(None, &s.media_add, 13.0, Some(Action::AddFiles)))
        .padding([6, 12])
        .style(ui_theme::accent_button)
        .on_press(Msg::Program(ProgramMsg::Add));
    let clear_label = if v.confirm_clear {
        &s.media_clear_confirm
    } else {
        &s.media_clear
    };
    let can_clear = !v.deck.is_empty();
    let clear = button(text(clear_label).size(13).wrapping(text::Wrapping::None))
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press_maybe(can_clear.then_some(Msg::Program(ProgramMsg::Clear)));
    let name = &v.programs.get(v.open).map_or("", |p| p.name.as_str());
    let menu = button(labeled(None, name, 15.0, Some(Action::ProgramMenu)))
        .padding([4, 8])
        .style(ui_theme::ghost_button)
        .on_press(Msg::Program(ProgramMsg::MenuToggle));
    let head = column![
        menu,
        row![add, space::horizontal(), clear]
            .spacing(ui_theme::SPACING / 2.0)
            .align_y(Alignment::Center),
    ]
    .spacing(ui_theme::SPACING / 2.0);
    let body: Element<'_, Msg> = if v.deck.is_empty() {
        container(text(&s.program_empty).size(13).color(muted).center())
            .center(Fill)
            .into()
    } else {
        let mut rows = column![].spacing(4);
        let live = program::live_item(app);
        let labels: Vec<String> = v
            .deck
            .items()
            .iter()
            .map(|item| slide_label(0..item.slides.len()))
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
    let body = match add_results(app) {
        Some(list) => stack![body, list].into(),
        None => body,
    };
    let mut col = column![head, add_field(app), body].spacing(ui_theme::SPACING);
    if v.skipped > 0 {
        let line = s.media_skipped_fmt.replace("{}", &v.skipped.to_string());
        col = col.push(text(line).size(12).color(muted));
    }
    let count = s
        .program_points_fmt
        .replace("{}", &v.deck.len().to_string());
    let mut foot = row![text(count).size(12).color(muted)]
        .spacing(ui_theme::SPACING / 2.0)
        .align_y(Alignment::Center);
    if let Some(toast) = program::removal_toast(app) {
        let undo = button(labeled(None, &s.program_undo, 12.0, Some(Action::Undo)))
            .padding([2, 8])
            .style(ui_theme::ghost_button)
            .on_press(Msg::Program(ProgramMsg::Undo));
        foot = foot.push(space::horizontal()).push(
            container(
                row![text(toast).size(12), undo]
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .padding([2, 8])
            .style(ui_theme::chip),
        );
    }
    col = col.push(foot);
    let style = if v.hover {
        ui_theme::card_hover
    } else {
        ui_theme::card
    };
    card(col).width(DECK_W).height(Fill).style(style).into()
}

/// The add box field with the key pill of the search shortcut.
fn add_field(app: &App) -> Element<'_, Msg> {
    let add = &app.program.add;
    let field = text_input(&app.core.strings.program_add_hint, &add.query)
        .id(ADD_ID)
        .on_input(|t| p(ProgramMsg::Query(t)))
        .on_submit(p(ProgramMsg::ResultPick(add.at)))
        .icon(crate::widgets::icon::input_icon(Icon::Search, 13.0))
        .style(ui_theme::input)
        .padding([6, 10])
        .size(13);
    row![field, hint::key(shortcuts::hint(Action::FocusSearch))]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

fn hit_icon(hit: &program::AddHit) -> Icon {
    match hit {
        program::AddHit::File(path) => match sda_core::media::kind_of(path) {
            Some(kind) => kind_icon(&Point::file(path.clone(), kind)),
            None => Icon::BookOpen,
        },
        program::AddHit::Bible(_) | program::AddHit::Hymn(_) => Icon::BookOpen,
    }
}

/// The add box results over the top of the rows. `None` while there are none.
fn add_results(app: &App) -> Option<Element<'_, Msg>> {
    let add = &app.program.add;
    if add.results.is_empty() {
        return None;
    }
    let mut list = column![].spacing(2);
    for (i, hit) in add.results.iter().enumerate() {
        let line = row![
            icon(hit_icon(hit), 14.0).color(ui_theme::palette().muted),
            text(program::hit_label(app, hit))
                .size(13)
                .width(Fill)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(ui_theme::SPACING / 2.0)
        .align_y(Alignment::Center);
        list = list.push(
            button(line)
                .padding([6, 8])
                .width(Fill)
                .style(ui_theme::list_row(i == add.at))
                .on_press(p(ProgramMsg::ResultPick(i))),
        );
    }
    Some(
        container(opaque(card(list).width(Fill)))
            .width(Fill)
            .align_y(Alignment::Start)
            .into(),
    )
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
    let v = &app.program;
    let muted = ui_theme::palette().muted;
    let danger = ui_theme::theme().palette().danger;
    let thumb: Element<'a, Msg> = match v.thumbs.get(&item.id) {
        // shortcut: the icon font has no warning glyph, subset one in if the mark reads unclear.
        _ if item.missing => text("!")
            .size(18)
            .font(ui_theme::BOLD)
            .color(danger)
            .center()
            .into(),
        Some(h) => image(h.clone()).width(64).height(36).into(),
        None => icon(kind_icon(&item.point), 16.0)
            .color(muted)
            .center()
            .into(),
    };
    let name_chars = ((TEXT_ROOM - num_w) / NAME_CHAR_W) as usize;
    let name = short_name(&program::title(app, item), name_chars);
    let plays = program::music_playing(app) && v.music.as_ref().and_then(|m| m.id) == Some(item.id);
    let is_live = live == Some(i) || plays;
    let mut name = text(name).size(13).wrapping(text::Wrapping::None);
    if !is_live && v.done.contains(&item.id) {
        name = name.color(muted);
    }
    let mut meta = column![name].spacing(2).width(Fill).clip(true);
    if item.missing {
        let why = match item.point {
            Point::File { .. } => &s.program_missing,
            Point::Hymn { .. } => &s.program_missing_hymn,
            Point::Bible { .. } => &s.program_missing_version,
        };
        meta = meta.push(
            text(why)
                .size(11)
                .color(danger)
                .wrapping(text::Wrapping::None),
        );
    } else if let Some(e) = item.error.as_ref().or(item.note.as_ref()) {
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
    } else if let Some(fact) = fact(app, item) {
        meta = meta.push(
            text(fact)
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
        .on_press(Msg::Program(ProgramMsg::Press(i)))
        .on_enter(Msg::Program(ProgramMsg::Enter(i)))
        .on_double_click(Msg::Program(ProgramMsg::GoLiveAt(i)))
        .interaction(cursor);
    let remove = iced::widget::tooltip(
        button(icon(Icon::X, 13.0))
            .padding(6)
            .style(ui_theme::ghost_button)
            .on_press(Msg::Program(ProgramMsg::Remove(i))),
        container(text(&s.remove).size(12))
            .padding(6)
            .style(ui_theme::card),
        iced::widget::tooltip::Position::Top,
    );
    let mut line = row![area].spacing(4).align_y(Alignment::Center);
    if item.missing {
        line = line.push(
            button(
                text(&s.program_locate)
                    .size(12)
                    .wrapping(text::Wrapping::None),
            )
            .padding([4, 8])
            .style(ui_theme::ghost_button)
            .on_press(Msg::Program(ProgramMsg::Locate(i))),
        );
    }
    line.push(remove).into()
}

/// The second line of a row: the word for an image, the length of a video
/// or a sound, the page count of a pptx.
fn fact(app: &App, item: &Item) -> Option<String> {
    match &item.point {
        Point::Hymn { .. } => {
            return (!item.slides.is_empty()).then(|| item.slides.len().to_string());
        }
        Point::Bible { version, .. } => {
            let abbr = app.bible.abbreviation(version);
            return Some(match item.slides.len() {
                0 => abbr,
                n => format!("{abbr} · {n}"),
            });
        }
        Point::File { .. } => {}
    }
    match item.kind()? {
        Kind::Image => Some(app.core.strings.theme_bg_image.clone()),
        Kind::Video | Kind::Audio => app.program.durations.get(&item.id).map(|d| format_time(*d)),
        Kind::Pptx => (!item.slides.is_empty()).then(|| item.slides.len().to_string()),
    }
}

/// The preview frame, the transport of a video and the Present button.
fn preview(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.program;
    let item = v.selected.and_then(|i| v.deck.items().get(i));
    let failed = item.and_then(|item| item.error.as_deref());
    // While results show, the preview follows the highlighted result.
    let hit = v.add.results.get(v.add.at);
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
    let mut col = column![ui_theme::section_label(&s.preview), frame].spacing(ui_theme::SPACING);
    let item = item.filter(|_| hit.is_none());
    if let Some(strip) = item.and_then(|i| hymn_thumbs(app, i).or_else(|| bible_thumbs(app, i))) {
        col = col.push(strip);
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
    let present = button(labeled(
        Some(Icon::Play),
        &s.bible_present_selected,
        13.0,
        Some(Action::Present),
    ))
    .padding([6, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(has_slides.then_some(Msg::Program(ProgramMsg::GoLive)));
    col = col.push(row![space::horizontal(), present]);
    card(col).width(Fill).height(Fill).into()
}

/// The frame of the selected row.
fn item_frame<'a>(
    app: &'a App,
    item: Option<&'a Item>,
    failed: Option<&'a str>,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    match (program::preview_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("video_preview"), scene),
        (Some(_), false) => text(&s.gpu_unavailable).size(13).center().into(),
        (None, _) if program::preview_waiting(app) => text(&s.videos_opening)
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
            None => match item.filter(|i| i.kind() == Some(Kind::Audio)) {
                Some(i) => sound_preview(app, i),
                None => space::horizontal().into(),
            },
        },
    }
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

/// The name and length of a sound point and what the projector shows meanwhile.
fn sound_preview<'a>(app: &'a App, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let muted = ui_theme::palette().muted;
    let screen = match item.point {
        Point::File { screen, .. } => screen,
        _ => Screen::default(),
    };
    let mut col = column![text(program::title(app, item)).size(15)]
        .spacing(ui_theme::SPACING / 2.0)
        .align_x(Alignment::Center);
    if let Some(d) = app.program.durations.get(&item.id) {
        col = col.push(text(format_time(*d)).size(12).color(muted));
    }
    let choices = [
        (s.screen_black.as_str(), Screen::Black),
        (s.screen_keep.as_str(), Screen::Keep),
        (s.screen_theme.as_str(), Screen::Theme),
    ];
    col = col
        .push(space::vertical().height(ui_theme::SPACING))
        .push(text(&s.program_screen).size(12).color(muted))
        .push(segmented_on_card(choices, screen, |c| {
            p(ProgramMsg::Screen(c))
        }));
    container(col).id(SOUND_PREVIEW_ID).into()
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

    #[test]
    fn slide_label_reads_one_slide_a_range_and_nothing() {
        use super::slide_label;
        assert_eq!(slide_label(2..3), "3");
        assert_eq!(slide_label(3..9), "4-9");
        assert_eq!(slide_label(4..4), "");
    }
}
