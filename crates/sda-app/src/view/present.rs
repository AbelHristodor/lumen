//! Present tab view. Left: search and results. Center: preview, slide
//! thumbnails, Go Live and the Original toggle. Right: theme quick picker
//! and history.

use crate::app::App;
use crate::msg::{Msg, PresentMsg, ProgramMsg, ThemesMsg};
use crate::shortcuts::Action;
use crate::state::hymnals::{self as hymnals_state, Accompaniment, accompaniment};
use crate::state::present::{self as st, MAX_THUMBS};
use crate::state::program;
use crate::state::tour::Target;
use crate::ui_theme::{self, SPACING};
use crate::view::hymnals;
use crate::view::program::{blank_tag, live_tag};
use crate::view::shell::shorten;
use crate::view::themes::theme_tile;
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{self, Icon};
use crate::widgets::scene_view::{key, scene_view};
use iced::widget::{
    Id, button, column, container, mouse_area, opaque, responsive, row, scrollable, space, stack,
    text, text_input, toggler, tooltip,
};
use iced::{Alignment, Element, Fill, Shrink, Size};
use sda_core::model::Hymn;

pub use crate::state::present::SEARCH_ID;

/// Container id of the thumbnail strip.
pub const THUMBS_ID: &str = "hymn-thumbs";

/// Container id of the add button of result row `pos`.
pub fn add_id(pos: usize) -> String {
    format!("hymn-add-{pos}")
}

/// Container id of the note icon of result row `pos`.
pub fn note_id(pos: usize) -> String {
    format!("hymn-note-{pos}")
}

const LEFT_WIDTH: f32 = 320.0;
const RIGHT_WIDTH: f32 = 280.0;
/// Every result row has this height so the list reads as a grid.
const ROW_H: f32 = 38.0;
/// Longest title in a result row before the ellipsis.
const TITLE_CHARS: usize = 28;
/// Longest library tag on a result row. A folder name can be any length.
const TAG_CHARS: usize = 14;
/// Longest title in a history row before the ellipsis. The row has about
/// 137 px for it at `RIGHT_WIDTH`.
const HISTORY_TITLE_CHARS: usize = 18;
const THUMB: (f32, f32) = (128.0, 72.0);
/// Inset between the tile border and the slide, so the border shows.
const THUMB_PAD: f32 = 3.0;
const THEME_THUMB: (f32, f32) = (96.0, 54.0);
/// Theme rows shown before the picker scrolls.
const THEME_ROWS: f32 = 6.0;
const THEME_ROWS_ASKING: f32 = 3.0;
const THEME_ROW_H: f32 = THEME_THUMB.1 + 12.0;
/// Scrollbar width plus margin, so the search box ends where rows end.
const SCROLL_GUTTER: f32 = 10.0;

pub fn show(app: &App) -> Element<'_, Msg> {
    let page = row![
        container(ring(app, Target::HymnSearch, search_panel(app))).width(LEFT_WIDTH),
        ring(app, Target::HymnPreview, center_panel(app)),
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
                edited(app, hymn).then_some(app.core.strings.edited_tip.as_str()),
                accompanied(app, hymn),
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

/// True when the index of the hymnal lists an accompaniment of the hymn.
fn accompanied(app: &App, hymn: &Hymn) -> bool {
    accompaniment(app, &hymn.library, &hymn.path) != Accompaniment::Absent
}

/// True when the hymn has a saved fix.
fn edited(app: &App, hymn: &Hymn) -> bool {
    app.core
        .searcher
        .as_ref()
        .is_some_and(|s| s.is_edited(&hymn.path))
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
    // The tooltip of the pencil, given when the hymn has a fix.
    edited_tip: Option<&'a str>,
    accompanied: bool,
) -> Element<'a, Msg> {
    let number = text(hymn.number.clone().unwrap_or_default())
        .size(15)
        .font(ui_theme::BOLD)
        .width(40)
        .wrapping(text::Wrapping::None);
    // The title takes what the number, the tag and the button leave and is cut there.
    let title = container(
        text(shorten(&hymn.title, TITLE_CHARS))
            .size(15)
            .wrapping(text::Wrapping::None),
    )
    .width(Fill)
    .clip(true);
    let mut line = row![number, title]
        .spacing(10)
        .height(Fill)
        .align_y(Alignment::Center);
    if let Some(tip) = edited_tip {
        let pencil = icon::icon(Icon::Pencil, 12.0).color(ui_theme::palette().muted);
        line = line.push(tooltip(
            pencil,
            container(text(tip).size(12))
                .padding(6)
                .style(ui_theme::card),
            tooltip::Position::Top,
        ));
    }
    if accompanied {
        let note = icon::icon(Icon::Music, 12.0).color(ui_theme::palette().muted);
        line = line.push(container(note).id(note_id(pos)));
    }
    if let Some(tag) = tag {
        line = line.push(
            container(
                text(shorten(tag, TAG_CHARS))
                    .size(10)
                    .font(ui_theme::BOLD)
                    .wrapping(text::Wrapping::None),
            )
            .padding([3, 6])
            .style(ui_theme::source_tag),
        );
    }
    let open = button(line)
        .height(ROW_H)
        .padding(iced::Padding::from([0, 4]).left(10))
        .width(Fill)
        .style(ui_theme::pick_row(false))
        .on_press(Msg::Select(pos));
    let add = button(container(icon::icon(Icon::ListPlus, 16.0)).center(Fill))
        .width(28)
        .height(28)
        .padding(0)
        .style(ui_theme::bare_button)
        .on_press(Msg::Program(ProgramMsg::AddPoint(program::hymn_point(
            hymn,
        ))));
    let k = crate::shortcuts::hint(Action::AddToProgram);
    let add = tooltip(
        add,
        container(text(format!("{add_label}  {k}")).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Left,
    );
    // The selection fill spans the add button too, so the row reads as one.
    container(
        row![open, container(add).id(add_id(pos))]
            .spacing(4)
            .height(ROW_H)
            .align_y(Alignment::Center),
    )
    .padding(iced::Padding::ZERO.right(4))
    .style(move |_| container::Style {
        background: selected.then(|| ui_theme::palette().selection.into()),
        border: iced::Border::default().rounded(ui_theme::RADIUS - 2.0),
        ..container::Style::default()
    })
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
                preview_head(app),
                container(preview(app, w, h)).width(Fill).center_x(Fill),
                thumbs(app),
                ring(app, Target::HymnActions, actions(app, avail.width)),
            ]
            .spacing(SPACING),
        )
        .width(Fill)
        .into()
    })
    .into()
}

/// The Preview label. While the selected hymn is live it adds the LIVE tag
/// and says that a click reaches the projector.
fn preview_head(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let mut head = row![ui_theme::section_label(&s.preview)]
        .spacing(10)
        .align_y(Alignment::Center);
    if st::selected_hymn(app).is_some_and(|(_, h)| edited(app, h)) {
        head = head.push(
            container(text(&s.edited_tag).size(10).font(ui_theme::BOLD))
                .padding([3, 6])
                .style(ui_theme::source_tag),
        );
    }
    if st::live_is_selected(app) {
        let live = &app.live.present;
        head = head.push(if live.blank {
            blank_tag(s)
        } else {
            live_tag(s)
        });
        let slide = s
            .program_live_slide_fmt
            .replacen("{}", &(live.index + 1).to_string(), 1)
            .replacen("{}", &live.slide_count().to_string(), 1);
        let muted = ui_theme::palette().muted;
        head = head.push(
            container(
                // The slide number comes first so a narrow window clips the hint.
                row![
                    text(slide)
                        .size(13)
                        .color(muted)
                        .wrapping(text::Wrapping::None),
                    text("·").size(13).color(muted),
                    text(&s.hymn_live_hint)
                        .size(13)
                        .color(muted)
                        .wrapping(text::Wrapping::None),
                ]
                .spacing(4),
            )
            .width(Fill)
            .clip(true),
        );
    }
    // A fixed height so nothing below shifts when the hymn goes live.
    container(head).height(22).center_y(22).into()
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
    let live = st::live_is_selected(app);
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
        let mut corner = row![number, space::horizontal()];
        if live && i == app.live.present.index {
            corner = corner.push(live_tag(&app.core.strings));
        }
        let tile = stack![
            inner,
            container(corner)
                .width(Fill)
                .height(Fill)
                .padding(2)
                .align_y(Alignment::Start),
        ];
        strip = strip.push(
            mouse_area(
                button(tile)
                    .width(THUMB.0 + 2.0 * THUMB_PAD)
                    .height(THUMB.1 + 2.0 * THUMB_PAD)
                    .padding(THUMB_PAD)
                    .style(ui_theme::tile(i == p.preview_slide, live))
                    .on_press(Msg::PreviewSlide(i)),
            )
            .on_right_press(Msg::EditHymn(i)),
        );
    }
    if count > MAX_THUMBS {
        strip = strip.push(
            text(format!("+{}", count - MAX_THUMBS))
                .size(13)
                .color(ui_theme::palette().muted),
        );
    }
    scrollable(
        container(strip)
            .id(THUMBS_ID)
            .padding(iced::Padding::ZERO.bottom(10)),
    )
    .direction(scrollable::Direction::Horizontal(
        scrollable::Scrollbar::new()
            .width(6)
            .margin(2)
            .scroller_width(6),
    ))
    .width(Fill)
    .into()
}

/// The Play accompaniment button of the hymn at `path` in `library`. It
/// sends `msg` to play, to download, to cancel a download and to try
/// again. While the file downloads it shows the percent. A failure shows
/// in the warning color with the reason in its tooltip. A hymn with no
/// accompaniment gets an off button that tells why in its tooltip.
pub(crate) fn accompaniment_button<'a>(
    app: &'a App,
    library: &str,
    path: &std::path::Path,
    msg: Msg,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let tip = |b: button::Button<'a, Msg>, why: &'a str| -> Element<'a, Msg> {
        tooltip(
            b,
            container(text(why).size(12))
                .padding(6)
                .max_width(280)
                .style(ui_theme::card),
            tooltip::Position::Top,
        )
        .into()
    };
    let make = |label: &str| {
        button(button_body(Some(Icon::Music), label, None))
            .height(36)
            .padding([0, 14])
            .style(ui_theme::outline_button)
    };
    if let Some(f) = hymnals_state::fetching(app, library, path) {
        let percent = (f.done * 100 / f.total.max(1)).min(100);
        let label = s
            .accompaniment_progress_fmt
            .replace("{}", &percent.to_string());
        return make(&label).on_press(msg).into();
    }
    if let Some(why) = hymnals_state::failure(app, library, path) {
        let b = make(&s.accompaniment_failed)
            .style(ui_theme::locate_button)
            .on_press(msg);
        return tip(b, why);
    }
    match accompaniment(app, library, path) {
        Accompaniment::Absent => tip(make(&s.play_accompaniment), &s.accompaniment_none),
        _ => make(&s.play_accompaniment).on_press(msg).into(),
    }
}

/// Below this panel width the Original toggle wraps with the buttons. It is
/// the panel at a page of 1128, where the widest button still fits beside it.
const ACTIONS_TOGGLE_W: f32 = 480.0;

/// The buttons wrap so none is cut on a narrow page. `w` is the panel width.
fn actions(app: &App, w: f32) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let p = &app.present;
    let selected = st::selected_hymn(app).map(|(_, h)| h);
    let go_live = button(button_body(
        Some(Icon::Play),
        &s.go_live,
        Some(Action::Present),
    ))
    .height(36)
    .padding([0, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(selected.map(|_| Msg::GoLiveAt(p.preview_slide)));
    let add = button(button_body(
        Some(Icon::ListPlus),
        &s.program_add_to,
        Some(Action::AddToProgram),
    ))
    .height(36)
    .padding([0, 14])
    .style(ui_theme::outline_button)
    .on_press_maybe(selected.map(|_| Msg::AddToProgram));
    let edit = button(button_body(Some(Icon::Pencil), &s.edit, None))
        .height(36)
        .padding([0, 14])
        .style(ui_theme::outline_button)
        .on_press_maybe(selected.map(|_| Msg::EditHymn(p.preview_slide)));
    let mut buttons = row![go_live, add, edit]
        .extend(selected.map(|h| {
            accompaniment_button(
                app,
                &h.library,
                &h.path,
                Msg::Present(PresentMsg::PlayAccompaniment),
            )
        }))
        .spacing(8)
        .align_y(Alignment::Center);
    if p.as_is_busy {
        buttons = buttons.push(
            container(text(&s.status_rendering).size(12))
                .padding([4, 10])
                .style(ui_theme::chip),
        );
    }
    let toggle = selected
        .filter(|h| st::as_is_available(app, h))
        .map(|hymn| {
            let on = st::as_is_on(app, hymn);
            let toggle = toggler(on)
                .label(s.original.as_str())
                .size(18)
                .text_size(14)
                .on_toggle(|b| Msg::Present(crate::msg::PresentMsg::AsIsToggle(b)));
            tooltip(
                toggle,
                container(text(&s.original_hint).size(12))
                    .padding(8)
                    .max_width(280)
                    .style(ui_theme::card),
                tooltip::Position::Top,
            )
            .into()
        });
    // A wrapping row puts a `Fill` child on a line of its own, so the toggle
    // keeps the right edge from outside the wrap.
    let actions: Element<'_, Msg> = match toggle {
        Some(t) if w >= ACTIONS_TOGGLE_W => row![buttons.width(Fill).wrap().vertical_spacing(4), t]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        t => buttons.extend(t).wrap().vertical_spacing(4).into(),
    };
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
                // While History asks, the theme list gives it room.
                .max_height(
                    if app.present.history_clear {
                        THEME_ROWS_ASKING
                    } else {
                        THEME_ROWS
                    } * (THEME_ROW_H + 2.0),
                ),
        ]
        .spacing(SPACING),
    )
    .width(Fill);

    let n = app.core.history.len();
    let count = if n == 1 {
        s.history_one_hymn.clone()
    } else {
        s.history_hymns_fmt.replace("{}", &n.to_string())
    };
    let history_card = history_card(
        &s.history,
        s,
        n,
        count,
        app.present.history_clear,
        [
            PresentMsg::HistoryClearAsk,
            PresentMsg::HistoryClearConfirm,
            PresentMsg::HistoryClearCancel,
        ]
        .map(Msg::Present),
        move || hymn_history(app),
    );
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

/// The History list of the Hymns tab, or its empty line.
fn hymn_history(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    if app.core.history.is_empty() {
        return container(
            text(&s.history_empty)
                .size(13)
                .color(ui_theme::palette().muted)
                .center(),
        )
        .center(Fill)
        .into();
    }
    let now = sda_core::history::unix_now();
    let mut rows = column![].spacing(2);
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
            text(shorten(&e.number.clone().unwrap_or_default(), 5))
                .size(13)
                .font(ui_theme::BOLD)
                .color(color)
                .width(34)
                .wrapping(text::Wrapping::None),
            container(
                text(shorten(&e.title, HISTORY_TITLE_CHARS))
                    .size(13)
                    .color(color)
                    .wrapping(text::Wrapping::None)
            )
            .width(Fill)
            .clip(true),
            text(st::relative_time(s, e.opened_at, now))
                .size(11)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .height(Fill)
        .align_y(Alignment::Center);
        rows = rows.push(
            button(line)
                .height(34)
                .padding(iced::Padding::from([0, 6]).left(8))
                .width(Fill)
                .style(ui_theme::pick_row(false))
                .on_press_maybe(
                    indexed.then(|| Msg::Present(PresentMsg::OpenHistory(e.path.clone()))),
                ),
        );
    }
    scrollable(container(rows).padding(iced::Padding::ZERO.right(SCROLL_GUTTER)))
        .height(Fill)
        .into()
}

/// A button body: an icon, the label and the key pill of `action`,
/// centered in the height of the button.
pub(crate) fn button_body<'a>(
    glyph: Option<Icon>,
    label: &str,
    action: Option<Action>,
) -> Element<'a, Msg> {
    container(labeled(glyph, label, 14.0, action))
        .center_y(Fill)
        .into()
}

/// Height the History card content needs to show its header over the
/// confirm block. Below it the block shows alone.
const HISTORY_ASK_H: f32 = 28.0 + 8.0 + 72.0;
/// Below this width the confirm buttons stack.
const HISTORY_NARROW_W: f32 = 320.0;

/// The History card on both tabs: the caption, the count and the trash
/// button over the list. While it asks, the confirm block sits between
/// them. `count` is the count label, `msgs` is ask, confirm, cancel.
pub(crate) fn history_card<'a>(
    caption: &'a str,
    s: &'a sda_core::i18n::Strings,
    n: usize,
    count: String,
    asking: bool,
    msgs: [Msg; 3],
    list: impl Fn() -> Element<'a, Msg> + 'a,
) -> Element<'a, Msg> {
    let content = responsive(move |size| {
        let [ask, confirm, cancel] = msgs.clone();
        // A narrow card stacks the two buttons so neither label is cut.
        let narrow = size.width < HISTORY_NARROW_W;
        let block = asking.then(|| confirm_block(s, &count, confirm, cancel, narrow));
        let need = HISTORY_ASK_H + if narrow { 38.0 } else { 0.0 };
        match block {
            // A short card keeps the question and its buttons whole.
            Some(b) if size.height < need => b,
            block => {
                let mut col = column![history_head(caption, s, n, &count, asking, ask)].spacing(8);
                if let Some(b) = block {
                    col = col.push(b);
                }
                col.push(list()).into()
            }
        }
    });
    card(content).width(Fill).height(Fill).into()
}

fn history_head<'a>(
    caption: &'a str,
    s: &'a sda_core::i18n::Strings,
    n: usize,
    count: &str,
    asking: bool,
    ask: Msg,
) -> Element<'a, Msg> {
    let muted = ui_theme::palette().muted;
    let mut head = row![ui_theme::section_label(caption).width(Fill)]
        .spacing(8)
        .align_y(Alignment::Center);
    if n > 0 {
        let trash = button(container(icon::icon(Icon::Trash, 15.0)).center(Fill))
            .width(28)
            .height(28)
            .padding(0)
            .style(ui_theme::bare_button)
            .on_press_maybe((!asking).then_some(ask));
        let trash = tooltip(
            trash,
            container(text(&s.history_clear).size(12))
                .padding(6)
                .style(ui_theme::card),
            tooltip::Position::Left,
        );
        head = head
            .push(
                text(count.to_string())
                    .size(12)
                    .color(muted)
                    .wrapping(text::Wrapping::None),
            )
            .push(container(trash).id(HISTORY_CLEAR_ID));
    }
    container(head).height(28).center_y(28).into()
}

/// The question before a history clear with Cancel and Clear history.
fn confirm_block<'a>(
    s: &'a sda_core::i18n::Strings,
    count: &str,
    confirm: Msg,
    cancel: Msg,
    narrow: bool,
) -> Element<'a, Msg> {
    // A stacked button fills the width and centers its label.
    let fit = |c: container::Container<'a, Msg>| {
        let c = c.center_y(Fill);
        if narrow { c.center_x(Fill) } else { c }
    };
    let keep = button(fit(container(labeled(
        None,
        &s.cancel,
        14.0,
        Some(Action::Clear),
    ))))
    .height(30)
    .padding([0, 12])
    .style(ui_theme::outline_button)
    .on_press(cancel);
    let clear = button(fit(container(
        row![
            icon::icon(Icon::Trash, 14.0),
            text(&s.history_clear)
                .size(13)
                .font(ui_theme::BOLD)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )))
    .height(30)
    .padding([0, 12])
    .style(ui_theme::danger_button)
    .on_press(confirm);
    let buttons: Element<'a, Msg> = if narrow {
        column![
            container(clear.width(Fill)).id(HISTORY_CONFIRM_ID),
            container(keep.width(Fill)).id(HISTORY_CANCEL_ID),
        ]
        .spacing(8)
        .into()
    } else {
        row![
            space::horizontal(),
            container(keep).id(HISTORY_CANCEL_ID),
            container(clear).id(HISTORY_CONFIRM_ID),
        ]
        .spacing(8)
        .into()
    };
    container(
        column![
            text(shorten(&s.history_clear_ask_fmt.replace("{}", count), 60))
                .size(13)
                .font(ui_theme::BOLD),
            buttons,
        ]
        .spacing(8),
    )
    .padding(8)
    .width(Fill)
    .clip(true)
    .style(ui_theme::confirm_block)
    .into()
}
