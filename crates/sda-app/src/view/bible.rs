//! Bible tab view. Owned by the Bible tab task.

use crate::app::App;
use crate::msg::{BibleMsg, Msg};
use crate::shortcuts::Action;
use crate::state::bible::BibleState;
use crate::state::tour::Target;
use crate::ui_theme;
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{self, Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    Column, Row, button, center, column, container, mouse_area, opaque, pick_list, row, scrollable,
    space, stack, text, text_input, tooltip,
};
use iced::{Alignment, Element, Fill};
use sda_core::bible::{
    Coverage, MAX_VERSIONS, Reference, SEPARATOR_SYMBOLS, VersionInfo, book_name, format_reference,
    has_book,
};
use sda_core::i18n::{Language, Strings};
use sda_core::resolve::SlideContent;
use std::fmt;

/// Id of the one search bar. Tests type into it.
pub const INPUT_ID: &str = "bible-input";
/// Id of the filter in the Bibles dialog.
pub const FILTER_ID: &str = "bible-filter";
/// Id around the picker that adds a version. A pick list shows no text to
/// tests. They look for this id.
pub const ADD_VERSION_ID: &str = "bible-add-version";
/// Id around the separator picker.
pub const SEPARATOR_ID: &str = "bible-separator";

/// Id around the LIVE tag of the Preview while it follows the projector.
pub const PREVIEW_LIVE_ID: &str = "bible-preview-live";
/// Id around the previous chevron of the Preview pager.
pub const PREVIEW_PREV_ID: &str = "bible-preview-prev";
/// Id around the next chevron of the Preview pager.
pub const PREVIEW_NEXT_ID: &str = "bible-preview-next";

const CHAPTER_COLUMNS: usize = 6;
/// Widest the verse column grows. Longer lines are hard to read.
const VERSE_COLUMN_MAX_W: f32 = 760.0;

/// One installed version in the picker. Shows the upper case abbreviation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionChoice {
    pub code: String,
    pub label: String,
}

impl fmt::Display for VersionChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// One separator in its picker. `None` is a new line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeparatorChoice {
    pub value: Option<String>,
    pub label: String,
}

impl fmt::Display for SeparatorChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn b(m: BibleMsg) -> Msg {
    Msg::Bible(m)
}

pub fn show(app: &App) -> Element<'_, Msg> {
    let st = &app.bible;
    let body: Element<'_, Msg> = if st.bible.is_some() {
        row![
            books_pane(app),
            ring(app, Target::BibleVerses, verses_pane(app)),
            side_pane(app),
        ]
        .spacing(ui_theme::SPACING)
        .height(Fill)
        .into()
    } else {
        empty_state(app)
    };
    let mut page = column![top_row(app)];
    // The empty state shows the error itself. With a Bible on screen a
    // failed extra load shows here.
    if let (Some(e), Some(_)) = (&st.error, &st.bible) {
        page = page.push(text(e.as_str()).size(12).color(ui_theme::palette().muted));
    }
    let page = page
        .push(body)
        .spacing(ui_theme::SPACING)
        .padding([0, ui_theme::SPACING as u16])
        .width(Fill)
        .height(Fill);
    let page: Element<'_, Msg> = page.into();
    if st.manage_open {
        stack![page, opaque(manage_modal(app))].into()
    } else {
        page
    }
}

fn top_row(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let choices: Vec<VersionChoice> = st
        .installed
        .iter()
        .map(|code| VersionChoice {
            code: code.clone(),
            label: st.abbreviation(code),
        })
        .collect();
    let selected = st
        .version
        .as_deref()
        .and_then(|v| choices.iter().find(|c| c.code == v).cloned());
    // A pick list cannot be disabled, so while a version loads the picker
    // only offers the current choice and a pick of it is a no op.
    let extra = &app.core.cfg.bible_extra;
    let addable: Vec<VersionChoice> = choices
        .iter()
        .filter(|c| st.version.as_ref() != Some(&c.code) && !extra.contains(&c.code))
        .cloned()
        .collect();
    let choices = if st.busy.is_some() {
        selected.iter().cloned().collect()
    } else {
        choices
    };
    let picker = pick_list(choices, selected, |c| b(BibleMsg::Version(c.code)))
        .placeholder(s.bible_version.as_str())
        .style(ui_theme::picker)
        .text_size(13)
        .padding([7, 10]);
    let hint = if st.text_mode {
        &s.bible_search_hint
    } else {
        &s.bible_input_hint
    };
    let input = text_input(hint, &st.input)
        .id(INPUT_ID)
        .on_input(|t| b(BibleMsg::Input(t)))
        .on_submit(b(BibleMsg::Submit))
        .icon(icon::input_icon(Icon::Search, 14.0))
        .style(ui_theme::input)
        .padding([6, 10])
        .size(14)
        .width(Fill);
    let mode = segmented_on_card(
        [
            (s.bible_mode_reference.as_str(), false),
            (s.bible_mode_text.as_str(), true),
        ],
        st.text_mode,
        |on| b(BibleMsg::TextMode(on)),
    );
    // A cog alone. The tooltip names it.
    let manage = tooltip(
        button(icon(Icon::Settings, 16.0))
            .padding([7, 9])
            .style(ui_theme::ghost_button)
            .on_press(b(BibleMsg::ManageOpen)),
        container(text(&s.bible_manage).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    );
    let mut versions = row![picker].spacing(6).align_y(Alignment::Center);
    for code in extra {
        versions = versions.push(extra_chip(st.abbreviation(code), code));
    }
    if extra.len() < MAX_VERSIONS - 1 && !addable.is_empty() {
        versions = versions.push(
            container(
                pick_list(addable, None::<VersionChoice>, |c| {
                    b(BibleMsg::AddVersion(c.code))
                })
                .placeholder(s.bible_add_version.as_str())
                .style(ui_theme::picker)
                .text_size(13)
                .padding([7, 10]),
            )
            .id(ADD_VERSION_ID),
        );
    }
    if !extra.is_empty() {
        versions = versions.push(separator_picker(app));
    }
    row![
        ring(app, Target::BibleVersions, versions),
        ring(app, Target::BibleInput, input),
        mode,
        ring(app, Target::BibleVersions, manage),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center)
    .into()
}

/// An extra version with a button that removes it.
fn extra_chip<'a>(abbr: String, code: &str) -> Element<'a, Msg> {
    container(
        row![
            text(abbr).size(12),
            button(icon(Icon::X, 11.0))
                .padding(2)
                .style(ui_theme::ghost_button)
                .on_press(b(BibleMsg::RemoveVersion(code.to_string()))),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(iced::Padding::from([2, 4]).left(8))
    .style(ui_theme::chip)
    .into()
}

/// The separator options and the one in `current`.
pub fn separator_choices(
    s: &Strings,
    current: &Option<String>,
) -> (Vec<SeparatorChoice>, Option<SeparatorChoice>) {
    let options: Vec<SeparatorChoice> = std::iter::once(SeparatorChoice {
        value: None,
        label: s.bible_separator_line.clone(),
    })
    .chain(SEPARATOR_SYMBOLS.iter().map(|sym| SeparatorChoice {
        value: Some(sym.to_string()),
        label: sym.to_string(),
    }))
    .collect();
    let picked = options.iter().find(|o| o.value == *current).cloned();
    (options, picked)
}

fn separator_picker(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let (options, current) = separator_choices(s, &app.core.cfg.bible_separator);
    let picker = tooltip(
        pick_list(options, current, |c| b(BibleMsg::Separator(c.value)))
            .style(ui_theme::picker)
            .text_size(13)
            .padding([7, 10]),
        container(text(&s.bible_separator).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    );
    container(picker).id(SEPARATOR_ID).into()
}

fn empty_state(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let line = match (&st.error, &st.busy) {
        (Some(e), _) => e.clone(),
        (None, Some(_)) => s.status_loading.clone(),
        (None, None) => s.bible_empty.clone(),
    };
    let open = button(text(&s.bible_manage).size(13))
        .padding([6, 14])
        .style(ui_theme::accent_button)
        .on_press(b(BibleMsg::ManageOpen));
    card(center(
        column![text(line).size(15).color(ui_theme::palette().muted), open]
            .spacing(ui_theme::SPACING)
            .align_x(Alignment::Center),
    ))
    .width(Fill)
    .height(Fill)
    .into()
}

fn heading(label: &str) -> Element<'_, Msg> {
    ui_theme::section_label(label).into()
}

/// Room for the scrollbar so rows and the grid never sit under it.
const SCROLL_GUTTER: f32 = 10.0;
/// Room under the last row so it is never cut by the card edge.
const SCROLL_TAIL: f32 = ui_theme::SPACING;

pub(crate) fn thin_scrollbar() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(6)
            .margin(2)
            .scroller_width(6),
    )
}

pub(crate) fn gutter<'a>(content: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(content)
        .padding(iced::Padding::ZERO.right(SCROLL_GUTTER).bottom(SCROLL_TAIL))
        .into()
}

fn books_pane(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let lang = app.bible.language();
    let has: Vec<usize> = st
        .bible
        .as_ref()
        .map(|bb| {
            (0..bb.books.len().min(66))
                .filter(|&i| has_book(bb, i))
                .collect()
        })
        .unwrap_or_default();
    let books = Column::with_children(has.into_iter().map(|i| {
        button(text(book_name(i, lang)).size(13))
            .padding([4, 8])
            .width(Fill)
            .style(ui_theme::segment_button(i == st.book))
            .on_press(b(BibleMsg::Book(i)))
            .into()
    }))
    .spacing(2);
    card(
        column![
            heading(&s.bible_books),
            scrollable(gutter(books))
                .direction(thin_scrollbar())
                .height(Fill),
            heading(&s.bible_chapters),
            container(scrollable(gutter(chapter_grid(st))).direction(thin_scrollbar()))
                .max_height(190),
        ]
        .spacing(ui_theme::SPACING / 2.0),
    )
    .width(220)
    .height(Fill)
    .into()
}

fn chapter_grid(st: &BibleState) -> Element<'_, Msg> {
    let chapters: Vec<u32> = (1..=st.chapter_count()).collect();
    Column::with_children(chapters.chunks(CHAPTER_COLUMNS).map(|chunk| {
        let mut r = Row::new().spacing(4);
        for c in chunk.iter().copied() {
            r = r.push(
                button(text(c.to_string()).size(12).center())
                    .padding([4, 0])
                    .width(Fill)
                    .style(ui_theme::segment_button(c == st.chapter))
                    .on_press(b(BibleMsg::Chapter(c))),
            );
        }
        for _ in chunk.len()..CHAPTER_COLUMNS {
            r = r.push(space::horizontal());
        }
        r.into()
    }))
    .spacing(4)
    .into()
}

/// Room for the wider of the LIVE and BLANK tags in every language. SCHERMO
/// NERO is the widest.
// shortcut: average glyph widths, not measured ones. The slot clips, so a longer word is cut at worst. Measure with cosmic-text if a language needs more.
const TAG_SLOT_W: f32 = 96.0;
/// The slot and the hint box are as tall as the title line, so the header keeps its height.
const TAG_SLOT_H: f32 = 21.0;

fn verses_pane(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let lang = app.bible.language();
    let title = format_reference(&st.reference(), lang);
    let abbr = st
        .version
        .as_deref()
        .map(|v| st.abbreviation(v))
        .unwrap_or_default();
    let chip = |label: String| {
        container(text(label).size(12))
            .padding([2, 8])
            .style(ui_theme::chip)
    };
    let live_mode = crate::state::bible::chapter_is_live(app);
    let mut header = row![text(title).size(16).font(ui_theme::BOLD), chip(abbr)]
        .spacing(ui_theme::SPACING)
        .align_y(Alignment::Center);
    for (code, _) in crate::state::bible::shown_extras(app) {
        header = header.push(chip(st.abbreviation(code)));
    }
    // The slot is always there, so the chips get the same width live or not
    // and the rows never move.
    let tag: Element<'_, Msg> = match (live_mode, app.live.present.blank) {
        (false, _) => space().into(),
        (true, false) => crate::view::program::live_tag(s),
        (true, true) => crate::view::program::blank_tag(s),
    };
    // Long abbreviations flow to a second line in a narrow window.
    let mut header = row![
        header.wrap().vertical_spacing(4),
        container(tag)
            .width(TAG_SLOT_W)
            .height(TAG_SLOT_H)
            .center_y(TAG_SLOT_H)
            .clip(true),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Start);
    let key = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    let hint: Element<'_, Msg> = if live_mode {
        text(s.bible_live_hint_fmt.replace("{}", key))
            .size(12)
            .color(ui_theme::palette().muted)
            .wrapping(text::Wrapping::None)
            .into()
    } else {
        space().into()
    };
    // The hint never wraps, so the rows below never move. A narrow pane cuts
    // its end. Its box is always there too.
    header = header.push(
        container(hint)
            .width(Fill)
            .height(TAG_SLOT_H)
            .center_y(TAG_SLOT_H)
            .clip(true),
    );
    // Shift and Cmd clicks only select, so they get no cue that a click shows the verse.
    let plain = !app.modifiers.shift() && !app.modifiers.command();

    let verses = st.chapter_verses();
    let empty = verses.is_empty();
    let live = crate::state::bible::live_verses(app);
    let rows = Column::with_children(verses.into_iter().map(|(n, verse)| {
        let selected = st.selected.contains(&n);
        let is_live = live.contains(&n);
        let hovered = st.hovered == Some(n);
        let number = if is_live {
            ui_theme::palette().accent
        } else {
            ui_theme::palette().muted
        };
        // The bar sits inside the 8 point left inset, so a row never moves when it goes live.
        let line = row![
            container(space())
                .width(3)
                .height(Fill)
                .style(ui_theme::verse_bar(is_live, live_mode && plain && hovered)),
            text(n.to_string())
                .size(12)
                .font(ui_theme::BOLD)
                .color(number)
                .width(26),
            text(verse).size(14).width(Fill),
        ]
        .spacing(4)
        .align_y(Alignment::Start);
        mouse_area(
            container(line)
                .padding(iced::Padding::from([4, 8]).left(1))
                .width(Fill)
                .style(ui_theme::verse_row(selected, hovered)),
        )
        .interaction(iced::mouse::Interaction::Pointer)
        .on_press(b(BibleMsg::Press(n)))
        .on_enter(b(BibleMsg::Enter(n)))
        .on_exit(b(BibleMsg::Exit(n)))
        .on_release(b(BibleMsg::Release))
        .into()
    }))
    .spacing(2);
    let list: Element<'_, Msg> = if empty {
        center(
            text(&s.bible_pick_chapter)
                .size(13)
                .color(ui_theme::palette().muted),
        )
        .into()
    } else {
        scrollable(gutter(rows))
            .id(st.scroll.clone())
            .direction(thin_scrollbar())
            .height(Fill)
            .into()
    };
    let column = container(column![header, list].spacing(ui_theme::SPACING))
        .max_width(VERSE_COLUMN_MAX_W)
        .height(Fill);
    card(container(column).center_x(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .into()
}

const PREVIEW_WIDTH: f32 = 380.0;

/// The right column: the preview card over the history card, like the
/// theme and history cards of the Present tab. Text mode lists its hits
/// under the preview instead and takes the whole column for them.
fn side_pane(app: &App) -> Element<'_, Msg> {
    let mut col = column![ring(app, Target::BiblePreview, preview_pane(app))]
        .spacing(ui_theme::SPACING)
        .width(PREVIEW_WIDTH)
        .height(Fill);
    if !app.bible.text_mode {
        col = col.push(history_pane(app));
    }
    col.into()
}

fn history_pane(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let n = app.core.verse_history.len();
    let count = if n == 1 {
        s.history_one_passage.clone()
    } else {
        s.history_passages_fmt.replace("{}", &n.to_string())
    };
    crate::view::present::history_card(
        &s.history,
        s,
        n,
        count,
        app.bible.history_clear,
        [
            BibleMsg::HistoryClearAsk,
            BibleMsg::HistoryClearConfirm,
            BibleMsg::HistoryClearCancel,
        ]
        .map(Msg::Bible),
        move || history_list(app),
    )
}
const PREVIEW_H: f32 = (PREVIEW_WIDTH - 2.0 * ui_theme::SPACING) * 9.0 / 16.0;

fn preview_pane(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let lang = app.bible.language();
    let slides = crate::state::bible::preview_slides(app);
    let count = slides.len();
    let i = st.preview_slide.min(count.saturating_sub(1));
    let w = PREVIEW_WIDTH - 2.0 * ui_theme::SPACING;
    let follow = crate::state::bible::follows_live(app);
    let frame: Element<'_, Msg> = match slides.get(i) {
        _ if follow => space::horizontal().into(),
        None => center(
            text(&s.bible_preview_empty)
                .size(13)
                .color(ui_theme::palette().muted),
        )
        .into(),
        Some(content) if app.gpu_ok => {
            match crate::state::bible::preview_scene(
                app,
                content,
                (w as u32 * 2, PREVIEW_H as u32 * 2),
            ) {
                Some(scene) => scene_view(key("bible_preview"), scene),
                None => space::horizontal().into(),
            }
        }
        Some(SlideContent::Verses { verses, .. }) => {
            let body: String = verses
                .iter()
                .map(|(n, v)| format!("{n} {v}"))
                .collect::<Vec<_>>()
                .join(" ");
            container(text(body).size(12).center())
                .padding(ui_theme::SPACING)
                .into()
        }
        Some(_) => space::horizontal().into(),
    };
    let frame: Element<'_, Msg> = if follow {
        crate::view::program::live_picture(app, w, PREVIEW_H, "bible_preview")
    } else {
        container(frame)
            .width(w)
            .height(PREVIEW_H)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(ui_theme::thumb_frame)
            .into()
    };
    let live = &app.live.present;
    let (at, of, prev, next) = if follow {
        let n = live.slide_count();
        (live.index, n, Some(Msg::LivePrev), Some(Msg::LiveNext))
    } else {
        let prev = (i > 0).then(|| b(BibleMsg::PreviewSlide(i - 1)));
        let next = (i + 1 < count).then(|| b(BibleMsg::PreviewSlide(i + 1)));
        (i, count, prev, next)
    };
    let nav = |glyph: Icon, target: Option<Msg>, tip: &str, id: &'static str| {
        tooltip(
            container(
                button(container(icon(glyph, 16.0)).center(Fill))
                    .width(30)
                    .height(30)
                    .padding(0)
                    .style(ui_theme::bare_button)
                    .on_press_maybe(target),
            )
            .id(id),
            container(text(tip.to_string()).size(12))
                .padding(6)
                .style(ui_theme::card),
            tooltip::Position::Top,
        )
    };
    let pager = row![
        nav(Icon::ChevronLeft, prev, &s.page_prev, PREVIEW_PREV_ID),
        container(
            text(format!("{} / {}", at + 1, of.max(1)))
                .size(12)
                .font(ui_theme::BOLD)
        )
        .height(24)
        .padding([0, 9])
        .center_y(24)
        .style(ui_theme::page_chip),
        nav(Icon::ChevronRight, next, &s.page_next, PREVIEW_NEXT_ID),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    let body = crate::view::present::button_body;
    let present = button(
        container(labeled(
            Some(Icon::Play),
            &s.bible_present_selected,
            15.0,
            Some(Action::Present),
        ))
        .center(Fill),
    )
    .width(Fill)
    .height(42)
    .padding([0, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe((count > 0).then_some(b(BibleMsg::Present)));
    let add = button(
        container(body(
            Some(Icon::ListPlus),
            &s.program_add_to,
            Some(Action::AddToProgram),
        ))
        .center_x(Fill)
        .clip(true),
    )
    .width(Fill)
    .height(36)
    .padding([0, 14])
    .style(ui_theme::outline_button)
    .on_press_maybe(
        (count > 0 && crate::state::bible::selection_point(app).is_some())
            .then_some(Msg::AddToProgram),
    );
    // ponytail: an average glyph width at size 14. When Add to program would
    // be cut beside a full Clear, Clear shows only its icon and pill.
    let est = |label: &str| label.chars().count() as f32 * 7.6 + 28.0 + 15.0 + 8.0 + 8.0 + 30.0;
    let inner = PREVIEW_WIDTH - 2.0 * ui_theme::SPACING;
    let compact = est(&s.program_add_to) + 8.0 + est(&s.clear_selection) > inner;
    let clear_body = if compact {
        body(Some(Icon::X), "", Some(Action::Clear))
    } else {
        body(Some(Icon::X), &s.clear_selection, Some(Action::Clear))
    };
    let clear = button(clear_body)
        .height(36)
        .padding([0, 14])
        .style(ui_theme::outline_button)
        .on_press_maybe((!st.selected.is_empty()).then_some(b(BibleMsg::ClearSelection)));
    let clear: Element<'_, Msg> = if compact {
        let k = crate::shortcuts::hint(Action::Clear);
        tooltip(
            clear,
            container(text(format!("{}  {k}", s.clear_selection)).size(12))
                .padding(6)
                .style(ui_theme::card),
            tooltip::Position::Top,
        )
        .into()
    } else {
        clear.into()
    };
    let actions = column![
        container(pager).center_x(Fill),
        present,
        row![add, clear].spacing(8).align_y(Alignment::Center),
    ]
    .spacing(8);
    let mut head = row![heading(&s.preview)]
        .spacing(10)
        .align_y(Alignment::Center);
    if follow {
        let tag = if live.blank {
            crate::view::program::blank_tag(s)
        } else {
            crate::view::program::live_tag(s)
        };
        let slide = s
            .program_live_slide_fmt
            .replacen("{}", &(live.index + 1).to_string(), 1)
            .replacen("{}", &live.slide_count().to_string(), 1);
        head = head.push(container(tag).id(PREVIEW_LIVE_ID)).push(
            container(
                text(slide)
                    .size(13)
                    .color(ui_theme::palette().muted)
                    .wrapping(text::Wrapping::None),
            )
            .width(Fill)
            .clip(true),
        );
    }
    // A fixed height so the frame never moves when the chapter goes live.
    let head = container(head).height(22).center_y(22);
    let mut col = column![head, frame, actions].spacing(ui_theme::SPACING);
    if st.text_mode {
        let results = Column::with_children(st.results.iter().map(|(r, verse)| {
            button(
                column![
                    text(format_reference(r, lang))
                        .size(12)
                        .font(ui_theme::BOLD),
                    text(verse.as_str())
                        .size(12)
                        .color(ui_theme::palette().muted),
                ]
                .spacing(2),
            )
            .padding([6, 8])
            .width(Fill)
            .style(ui_theme::ghost_button)
            .on_press(b(BibleMsg::Jump(*r)))
            .into()
        }))
        .spacing(4);
        let list: Element<'_, Msg> = if st.results.is_empty() {
            center(
                text(&s.bible_search_empty)
                    .size(13)
                    .color(ui_theme::palette().muted)
                    .center(),
            )
            .padding(ui_theme::SPACING)
            .into()
        } else {
            scrollable(gutter(results))
                .direction(thin_scrollbar())
                .height(Fill)
                .into()
        };
        col = col.push(list);
    }
    // Text mode shows its hits under the preview and needs the height.
    // Otherwise the card hugs the preview and history takes the rest.
    let mut card = card(col).width(Fill);
    if follow {
        card = card.style(ui_theme::live_card);
    }
    if st.text_mode {
        card.height(Fill).into()
    } else {
        card.into()
    }
}

/// Presented verse selections, newest first. A row restores the selection
/// and switches version when needed. Versions not on disk are muted.
fn history_list(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    if app.core.verse_history.is_empty() {
        return center(
            text(&s.verse_history_empty)
                .size(13)
                .color(ui_theme::palette().muted)
                .center(),
        )
        .padding(ui_theme::SPACING)
        .into();
    }
    let now = sda_core::history::unix_now();
    let rows = Column::with_children(app.core.verse_history.iter().enumerate().map(|(i, e)| {
        let installed = st.installed.contains(&e.version);
        let color = if installed {
            ui_theme::palette().text
        } else {
            ui_theme::palette().muted
        };
        let r = Reference {
            book: e.book,
            chapter: e.chapter,
            verses: e.verses.first().zip(e.verses.last()).map(|(a, z)| (*a, *z)),
        };
        let lang = crate::state::bible::version_language(&e.version);
        let line = row![
            container(
                text(crate::view::shell::shorten(&format_reference(&r, lang), 30))
                    .size(13)
                    .color(color)
                    .wrapping(text::Wrapping::None)
            )
            .width(Fill)
            .clip(true),
            container(
                text(crate::view::shell::shorten(
                    &st.abbreviation(&e.version),
                    10
                ))
                .size(10)
                .font(ui_theme::BOLD)
                .wrapping(text::Wrapping::None)
            )
            .padding([3, 6])
            .style(ui_theme::source_tag),
            text(crate::state::present::relative_time(s, e.presented_at, now))
                .size(11)
                .color(ui_theme::palette().muted)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .height(Fill)
        .align_y(Alignment::Center);
        button(line)
            .height(34)
            .padding(iced::Padding::from([0, 6]).left(8))
            .width(Fill)
            .style(ui_theme::pick_row(false))
            .on_press_maybe(installed.then_some(b(BibleMsg::OpenHistory(i))))
            .into()
    }))
    .spacing(2);
    scrollable(gutter(rows))
        .direction(thin_scrollbar())
        .height(Fill)
        .into()
}

fn manage_modal(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.bible;
    let close = button(labeled(None, &s.close, 13.0, Some(Action::Clear)))
        .padding([4, 10])
        .style(ui_theme::ghost_button)
        .on_press(b(BibleMsg::ManageClose));
    let header = row![
        text(&s.bible_manage).size(16).font(ui_theme::BOLD),
        space::horizontal(),
        close,
    ]
    .align_y(Alignment::Center);
    let filter = text_input(&s.bible_filter_hint, &st.manage_filter)
        .id(FILTER_ID)
        .on_input(|t| b(BibleMsg::ManageFilter(t)))
        .icon(icon::input_icon(Icon::Search, 13.0))
        .style(ui_theme::input)
        .padding([6, 10])
        .size(13);
    let mut col = column![header, filter].spacing(ui_theme::SPACING);
    if let Some(e) = &st.error {
        col = col.push(text(e.as_str()).size(12).color(ui_theme::palette().muted));
    }
    if st.index.is_empty() {
        let line = if st.busy.is_some() {
            &s.status_loading
        } else {
            &s.bible_download
        };
        col = col.push(
            center(
                text(line.as_str())
                    .size(13)
                    .color(ui_theme::palette().muted),
            )
            .height(120),
        );
    }
    if !st.index.is_empty() || !st.installed.is_empty() {
        col = col.push(
            scrollable(gutter(version_list(s, st, app.core.language))).direction(thin_scrollbar()),
        );
    }
    let dim = |_: &iced::Theme| container::Style {
        background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6).into()),
        ..container::Style::default()
    };
    mouse_area(
        center(opaque(card(col).width(560).max_height(620)))
            .width(Fill)
            .height(Fill)
            .style(dim),
    )
    .on_press(b(BibleMsg::ManageClose))
    .into()
}

/// Rows the Bibles dialog draws at most. A longer list stalls the layout.
pub const MAX_ROWS: usize = 200;

/// Versions whose name, abbreviation, language, or code contain the filter,
/// accents and case ignored. Versions in `app_lang` come first.
pub fn filtered_versions(st: &BibleState, app_lang: Language) -> Vec<&VersionInfo> {
    let q = sda_core::fold::fold(st.manage_filter.trim());
    let mut out: Vec<&VersionInfo> = st
        .index
        .iter()
        .filter(|v| {
            q.is_empty()
                || [&v.name, &v.abbreviation, &v.language, &v.code]
                    .iter()
                    .any(|f| sda_core::fold::fold(f).contains(&q))
        })
        .collect();
    // A stable sort keeps the index order inside each group.
    out.sort_by_key(|v| sda_core::hymnal::language_code(&v.code) != app_lang.code());
    out
}

/// Installed codes the index does not list, under the dialog filter.
pub fn unlisted_versions(st: &BibleState) -> Vec<&String> {
    let q = sda_core::fold::fold(st.manage_filter.trim());
    st.installed
        .iter()
        .filter(|c| !st.index.iter().any(|v| &v.code == *c))
        .filter(|c| {
            q.is_empty()
                || [c.to_string(), st.abbreviation(c)]
                    .iter()
                    .any(|f| sda_core::fold::fold(f).contains(&q))
        })
        .collect()
}

fn version_list<'a>(s: &'a Strings, st: &'a BibleState, app_lang: Language) -> Element<'a, Msg> {
    let mut col = Column::new().spacing(6);
    let mut language: Option<&str> = None;
    let versions = filtered_versions(st, app_lang);
    for v in versions.iter().take(MAX_ROWS) {
        if language != Some(v.language.as_str()) {
            language = Some(&v.language);
            col = col.push(
                text(v.language.as_str())
                    .size(12)
                    .color(ui_theme::palette().muted)
                    .font(ui_theme::BOLD),
            );
        }
        col = col.push(version_row(s, st, v));
    }
    // Files the index no longer lists still need a Remove.
    for code in unlisted_versions(st) {
        let busy = st.busy.as_deref() == Some(code.as_str());
        col = col.push(
            row![
                text(st.abbreviation(code)).size(13).width(70),
                text(code.as_str()).size(13).width(Fill),
                button(text(&s.bible_remove).size(12))
                    .padding([4, 10])
                    .style(ui_theme::ghost_button)
                    .on_press_maybe((!busy).then_some(b(BibleMsg::Remove(code.clone())))),
            ]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
        );
    }
    if versions.len() > MAX_ROWS {
        col = col.push(
            text(&s.bible_narrow_hint)
                .size(12)
                .color(ui_theme::palette().muted),
        );
    }
    col.into()
}

fn version_row<'a>(s: &'a Strings, st: &'a BibleState, v: &'a VersionInfo) -> Element<'a, Msg> {
    let installed = st.installed.contains(&v.code);
    let busy = st.busy.as_deref() == Some(v.code.as_str());
    let license = v.public_domain.map(|pd| {
        let label = if pd {
            &s.bible_public_domain
        } else {
            &s.bible_restricted
        };
        container(text(label.as_str()).size(11))
            .padding([2, 8])
            .style(ui_theme::chip)
    });
    let coverage = match v.coverage {
        Some(Coverage::Nt) => Some(&s.bible_new_testament),
        Some(Coverage::Partial) => Some(&s.bible_incomplete),
        _ => None,
    }
    .map(|label| {
        container(text(label.as_str()).size(11))
            .padding([2, 8])
            .style(ui_theme::chip)
    });
    let action = if installed {
        button(text(&s.bible_remove).size(12))
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press_maybe((!busy).then_some(b(BibleMsg::Remove(v.code.clone()))))
    } else {
        button(text(&s.bible_download).size(12))
            .padding([4, 10])
            .style(ui_theme::accent_button)
            .on_press_maybe(
                st.busy
                    .is_none()
                    .then_some(b(BibleMsg::Download(v.code.clone()))),
            )
    };
    let mut r = row![
        text(v.abbreviation.to_uppercase()).size(13).width(70),
        text(v.name.as_str()).size(13).width(Fill),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    for chip in [coverage, license].into_iter().flatten() {
        r = r.push(chip);
    }
    r.push(action).into()
}
