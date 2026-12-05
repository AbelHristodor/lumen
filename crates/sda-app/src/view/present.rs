//! Present tab view. Left: search and results. Center: preview, slide
//! thumbnails, Go Live and the Original toggle. Right: theme quick picker
//! and history.

use crate::app::App;
use crate::msg::{Msg, PresentMsg, ProgramMsg, ThemesMsg};
use crate::shortcuts::Action;
use crate::state::present::{self as st, MAX_THUMBS};
use crate::state::program;
use crate::ui_theme::{self, SPACING};
use crate::view::hymnals;
use crate::view::shell::shorten;
use crate::view::themes::theme_tile;
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{self, Icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{
    Id, button, column, container, opaque, responsive, row, scrollable, space, stack, text,
    text_input, toggler, tooltip,
};
use iced::{Alignment, Element, Fill, Shrink, Size};
use sda_core::model::Hymn;

pub use crate::state::present::SEARCH_ID;

/// Container id of the add button of result row `pos`.
pub fn add_id(pos: usize) -> String {
    format!("hymn-add-{pos}")
}

const LEFT_WIDTH: f32 = 320.0;
const RIGHT_WIDTH: f32 = 280.0;
/// Every result row has this height so the list reads as a grid.
const ROW_H: f32 = 36.0;
/// Longest title in a result row before the ellipsis.
const TITLE_CHARS: usize = 28;
/// Longest library tag on a result row. A folder name can be any length.
const TAG_CHARS: usize = 14;
/// Longest title in a history row before the ellipsis. The row has about
/// 190 px for it at `RIGHT_WIDTH`.
const HISTORY_TITLE_CHARS: usize = 26;
const THUMB: (f32, f32) = (128.0, 72.0);
/// Inset between the tile border and the slide, so the border shows.
const THUMB_PAD: f32 = 3.0;
const THEME_THUMB: (f32, f32) = (96.0, 54.0);
/// Theme rows shown before the picker scrolls.
const THEME_ROWS: f32 = 6.0;
const THEME_ROW_H: f32 = THEME_THUMB.1 + 12.0;
/// Scrollbar width plus margin, so the search box ends where rows end.
const SCROLL_GUTTER: f32 = 10.0;

pub fn show(app: &App) -> Element<'_, Msg> {
    let page = row![
        container(search_panel(app)).width(LEFT_WIDTH),
        center_panel(app),
        container(side_panel(app)).width(RIGHT_WIDTH),
    ]
    .spacing(SPACING)
    .padding([0, SPACING as u16])
    .height(Fill);
    if app.hymnals.open {
        stack![page, opaque(hymnals::modal(app))].into()
    } else {
        page.into()
    }
}

fn search_panel(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let p = &app.present;
    let bar = container(hymnals::bar(app)).padding(iced::Padding::ZERO.right(SCROLL_GUTTER));
    let search = container(
        text_input(&s.search_placeholder, &p.query)
            .id(Id::new(SEARCH_ID))
            .on_input(Msg::Search)
            .on_submit(Msg::GoLive)
            .icon(icon::input_icon(Icon::Search, 14.0))
            .style(ui_theme::input)
            .padding(10)
            .size(14),
    )
    .padding(iced::Padding::ZERO.right(SCROLL_GUTTER));
    let library_at = |pos| hymn_at(app, pos).map(|h| h.library.as_str());
    let first = library_at(0);
    let mixed = (1..p.hits.len()).any(|pos| library_at(pos) != first);
    let any_library = app.core.cfg.libraries.iter().any(|l| l.enabled);
    let empty_line = if any_library || !p.query.is_empty() {
        &s.no_results
    } else {
        &s.hymnals_none
    };

    let mut list = column![].spacing(2);
    if p.hits.is_empty() {
        list = list.push(
            container(
                text(empty_line.as_str())
                    .size(13)
                    .color(ui_theme::palette().muted),
            )
            .padding(SPACING)
            .width(Fill)
            .center_x(Fill),
        );
    }
    for pos in 0..p.hits.len() {
        if let Some(hymn) = hymn_at(app, pos) {
            let tag = mixed.then(|| {
                app.core
                    .cfg
                    .libraries
                    .iter()
                    .find(|l| l.name == hymn.library)
                    .and_then(|l| l.abbreviation.as_deref())
                    .unwrap_or(hymn.library.as_str())
            });
            list = list.push(hymn_row(
                hymn,
                p.selected == Some(pos),
                tag,
                pos,
                &app.core.strings.program_add_to,
            ));
        }
    }
    let results = scrollable(container(list).padding(iced::Padding::ZERO.right(SCROLL_GUTTER)))
        .id(p.scroll.clone())
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(6)
                .margin(2)
                .scroller_width(6),
        ))
        .height(Fill)
        .width(Fill);
    card(column![bar, search, results].spacing(SPACING).height(Fill))
        .height(Fill)
        .into()
}

fn hymn_at(app: &App, pos: usize) -> Option<&Hymn> {
    let idx = *app.present.hits.get(pos)?;
    app.core.searcher.as_ref()?.entry(idx)
}

fn hymn_row<'a>(
    hymn: &'a Hymn,
    selected: bool,
    tag: Option<&'a str>,
    pos: usize,
    add_label: &'a str,
) -> Element<'a, Msg> {
    let number = text(hymn.number.clone().unwrap_or_default())
        .size(14)
        .font(ui_theme::BOLD)
        .width(44);
    // The title takes what the number and the tag leave and is cut there.
    // A count of chars alone cannot do that, since letters differ in width.
    let title = container(
        text(shorten(&hymn.title, TITLE_CHARS))
            .size(14)
            .wrapping(text::Wrapping::None),
    )
    .width(Fill)
    .clip(true);
    let mut line = row![number, title]
        .spacing(4)
        .height(Fill)
        .align_y(Alignment::Center);
    if let Some(tag) = tag {
        line = line.push(
            text(shorten(tag, TAG_CHARS))
                .size(11)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
        );
    }
    let open = button(line)
        .height(ROW_H)
        .padding([0, 10])
        .width(Fill)
        .style(ui_theme::list_row(selected))
        .on_press(Msg::Select(pos));
    let add = button(icon::icon(Icon::Plus, 15.0))
        .height(ROW_H)
        .padding([0, 10])
        .style(ui_theme::quiet_button)
        .on_press(Msg::Program(ProgramMsg::AddPoint(program::hymn_point(
            hymn,
        ))));
    let add = iced::widget::tooltip(
        add,
        container(text(add_label).size(12))
            .padding(6)
            .style(ui_theme::card),
        iced::widget::tooltip::Position::Left,
    );
    row![open, container(add).id(add_id(pos))]
        .spacing(2)
        .align_y(Alignment::Center)
        .into()
}

/// Height the preview card needs besides the slide: heading, thumbnail
/// strip with its scrollbar, the action row, card padding, and the gaps.
const CHROME_H: f32 =
    16.0 + THUMB.1 + 2.0 * THUMB_PAD + 10.0 + 36.0 + 3.0 * SPACING + 2.0 * SPACING;

/// Largest 16 by 9 slide that leaves room for the rest of the card.
fn slide_size(avail: Size) -> (f32, f32) {
    let h = ((avail.width - 2.0 * SPACING) * 9.0 / 16.0)
        .min(avail.height - CHROME_H)
        .max(90.0);
    (h * 16.0 / 9.0, h)
}

/// The card ends after the action row. `responsive` only measures the
/// column so the slide can be capped by height on a short window.
fn center_panel(app: &App) -> Element<'_, Msg> {
    responsive(move |avail| {
        let (w, h) = slide_size(avail);
        card(
            column![
                ui_theme::section_label(&app.core.strings.preview),
                container(preview(app, w, h)).width(Fill).center_x(Fill),
                thumbs(app),
                actions(app),
            ]
            .spacing(SPACING),
        )
        .width(Fill)
        .into()
    })
    .into()
}

fn preview(app: &App, w: f32, h: f32) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let p = &app.present;
    let inner: Element<'_, Msg> = match st::selected_hymn(app).map(|(_, h)| h) {
        None => text(&s.nothing_selected)
            .size(14)
            .color(ui_theme::palette().muted)
            .into(),
        Some(_) if app.gpu_ok => {
            match st::slide_scene(app, p.preview_slide, (w as u32, h as u32)) {
                Some(scene) => scene_view(key("preview"), scene),
                None => space::horizontal().into(),
            }
        }
        Some(hymn) => {
            let body = hymn
                .slides
                .get(p.preview_slide)
                .map(|sl| sl.plain_text())
                .unwrap_or_default();
            container(text(body).size(14).center())
                .padding(SPACING)
                .into()
        }
    };
    container(inner)
        .width(w)
        .height(h)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(ui_theme::thumb_frame)
        .into()
}

fn thumbs(app: &App) -> Element<'_, Msg> {
    let p = &app.present;
    let hymn = st::selected_hymn(app).map(|(_, h)| h);
    let count = hymn.map_or(0, |h| h.slides.len());
    let mut strip = row![].spacing(SPACING / 2.0).align_y(Alignment::Center);
    for i in 0..count.min(MAX_THUMBS) {
        let inner: Element<'_, Msg> = if app.gpu_ok {
            match st::slide_scene(app, i, (THUMB.0 as u32, THUMB.1 as u32)) {
                Some(scene) => scene_view(key(("thumb", i)), scene),
                None => space::horizontal().into(),
            }
        } else {
            space::horizontal().into()
        };
        let label = hymn
            .and_then(|h| h.slides.get(i))
            .and_then(|s| s.label.as_deref());
        let chip = match label {
            Some(l) => format!("{} {l}", i + 1),
            None => (i + 1).to_string(),
        };
        let number = container(text(chip).size(10).wrapping(text::Wrapping::None))
            .padding([0, 4])
            .style(ui_theme::tile_label);
        let tile = stack![
            inner,
            container(number)
                .width(Fill)
                .height(Fill)
                .padding(2)
                .align_x(Alignment::Start)
                .align_y(Alignment::Start),
        ];
        strip = strip.push(
            button(tile)
                .width(THUMB.0 + 2.0 * THUMB_PAD)
                .height(THUMB.1 + 2.0 * THUMB_PAD)
                .padding(THUMB_PAD)
                .style(ui_theme::tile(i == p.preview_slide))
                .on_press(Msg::PreviewSlide(i)),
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

fn actions(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let p = &app.present;
    let selected = st::selected_hymn(app).map(|(_, h)| h);
    let go_live = button(labeled(
        Some(Icon::Play),
        &s.go_live,
        14.0,
        Some(Action::Present),
    ))
    .padding([9, 18])
    .style(ui_theme::accent_button)
    .on_press_maybe(selected.map(|_| Msg::GoLiveAt(p.preview_slide)));
    let add = button(labeled(
        None,
        &s.program_add_to,
        14.0,
        Some(Action::AddToProgram),
    ))
    .padding([9, 14])
    .style(ui_theme::ghost_button)
    .on_press_maybe(selected.map(|_| Msg::AddToProgram));
    let mut actions = row![go_live, add]
        .spacing(SPACING)
        .align_y(Alignment::Center);
    if p.as_is_busy {
        actions = actions.push(
            container(text(&s.status_rendering).size(12))
                .padding([4, 10])
                .style(ui_theme::chip),
        );
    }
    actions = actions.push(space::horizontal());
    if let Some(hymn) = selected.filter(|h| st::as_is_available(app, h)) {
        let on = st::as_is_on(app, hymn);
        let toggle = toggler(on)
            .label(s.original.as_str())
            .text_size(13)
            .on_toggle(|b| Msg::Present(crate::msg::PresentMsg::AsIsToggle(b)));
        actions = actions.push(tooltip(
            toggle,
            container(text(&s.original_hint).size(12))
                .padding(8)
                .max_width(280)
                .style(ui_theme::card),
            tooltip::Position::Top,
        ));
    }
    let mut col = column![actions].spacing(4);
    if let Some(err) = &p.as_is_error {
        let danger = ui_theme::theme().palette().danger;
        col = col.push(
            row![
                text(&s.render_failed).size(11).color(danger),
                text(err).size(11).color(danger),
            ]
            .spacing(6),
        );
    }
    col.into()
}

fn side_panel(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let active = app.core.active_theme.name.as_str();
    let now = app.themes.clock.elapsed().as_secs_f32();
    let mut themes = column![].spacing(2);
    for t in &app.core.themes {
        let frame: Element<'_, Msg> = if app.gpu_ok {
            theme_tile(app, t, st::theme_slide(app, t), THEME_THUMB, "theme", now)
        } else {
            container(space::horizontal())
                .width(THEME_THUMB.0)
                .height(THEME_THUMB.1)
                .style(ui_theme::thumb_frame)
                .into()
        };
        let mut line = row![
            frame,
            text(&t.name)
                .size(13)
                .width(Fill)
                .wrapping(text::Wrapping::None)
        ]
        .spacing(SPACING)
        .align_y(Alignment::Center);
        if t.name == active {
            line = line.push(
                container(text(&s.active_suffix).size(11))
                    .padding([2, 8])
                    .style(ui_theme::chip),
            );
        }
        themes = themes.push(
            button(line)
                .height(THEME_ROW_H)
                .padding([0, 6])
                .width(Fill)
                .style(ui_theme::outlined_row(false))
                .on_press(Msg::Themes(ThemesMsg::SetActive(t.name.clone()))),
        );
    }
    let theme_card = card(
        column![
            ui_theme::section_label(&s.theme_label),
            container(scrollable(themes).height(Shrink))
                .max_height(THEME_ROWS * (THEME_ROW_H + 2.0)),
        ]
        .spacing(SPACING),
    )
    .width(Fill);

    let mut rows = column![].spacing(2);
    if app.core.history.is_empty() {
        rows = rows.push(
            text(&s.history_empty)
                .size(13)
                .color(ui_theme::palette().muted),
        );
    }
    for e in &app.core.history {
        let indexed = app
            .core
            .searcher
            .as_ref()
            .is_some_and(|sr| sr.has_path(&e.path));
        let color = if indexed {
            ui_theme::palette().text
        } else {
            ui_theme::palette().muted
        };
        let line = row![
            text(e.number.clone().unwrap_or_default())
                .size(13)
                .font(ui_theme::BOLD)
                .color(color)
                .width(44),
            text(shorten(&e.title, HISTORY_TITLE_CHARS))
                .size(13)
                .color(color)
                .width(Fill)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(4)
        .height(Fill)
        .align_y(Alignment::Center);
        rows = rows.push(
            button(line)
                .height(ROW_H)
                .padding([0, 8])
                .width(Fill)
                .style(ui_theme::list_row(false))
                .on_press_maybe(
                    indexed.then(|| Msg::Present(PresentMsg::OpenHistory(e.path.clone()))),
                ),
        );
    }
    let head = history_head(
        ui_theme::section_label(&s.history).into(),
        s,
        app.core.history.is_empty(),
        app.present.history_clear,
        [
            PresentMsg::HistoryClearAsk,
            PresentMsg::HistoryClearConfirm,
            PresentMsg::HistoryClearCancel,
        ]
        .map(Msg::Present),
    );
    let history_card = card(column![head, scrollable(rows).height(Fill)].spacing(SPACING))
    .width(Fill)
    .height(Fill);
    column![theme_card, history_card]
        .spacing(SPACING)
        .height(Fill)
        .into()
}

/// Container id of the trash button of the History card.
pub const HISTORY_CLEAR_ID: &str = "history-clear";
/// Container id of the button that confirms the clear.
pub const HISTORY_CONFIRM_ID: &str = "history-clear-confirm";
/// Container id of the button that keeps the history.
pub const HISTORY_CANCEL_ID: &str = "history-clear-cancel";

/// The History card header with its trash button, and while it asks a
/// line with Cancel and Clear history. `msgs` is ask, confirm, cancel.
pub(crate) fn history_head<'a>(
    caption: Element<'a, Msg>,
    s: &'a sda_core::i18n::Strings,
    empty: bool,
    asking: bool,
    msgs: [Msg; 3],
) -> Element<'a, Msg> {
    let [ask, confirm, cancel] = msgs;
    let mut head = row![container(caption).width(Fill)].align_y(Alignment::Center);
    if !empty {
        let trash = button(icon::icon(Icon::Trash, 13.0))
            .padding(4)
            .style(ui_theme::ghost_button)
            .on_press_maybe((!asking).then_some(ask));
        head = head.push(container(trash).id(HISTORY_CLEAR_ID));
    }
    let mut col = column![head].spacing(8);
    if asking {
        let keep = button(text(&s.cancel).size(12))
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press(cancel);
        let clear = button(text(&s.history_clear).size(12))
            .padding([4, 10])
            .style(ui_theme::danger_button)
            .on_press(confirm);
        col = col.push(
            row![
                space::horizontal(),
                container(keep).id(HISTORY_CANCEL_ID),
                container(clear).id(HISTORY_CONFIRM_ID),
            ]
            .spacing(8),
        );
    }
    col.into()
}
