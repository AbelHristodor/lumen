//! The editor window: the header, the notes, the letters row, one box per
//! slide and the footer. A text slide has its two boxes, the format row
//! and the letters on the left, the preview and the background on the
//! right.
//!
//! The boxes of a text slide draw bold and color through a highlighter fed
//! from `Block::runs`. Each edit feeds it again, but Iced only highlights
//! the visible lines. Typing speed was not measured by hand yet.

use crate::app::App;
use crate::msg::{EditorMsg, Msg};
use crate::shortcuts::cmd_label;
use crate::state::editor::{self as st, Ask, Content, EditorState, HymnEdit, TextEdit};
use crate::state::present::as_is_on;
use crate::state::program::{self, LookIssue};
use crate::ui_theme;
use crate::view::program::live_tag;
use crate::view::themes::theme_form::swatch;
use crate::widgets::hint;
use crate::widgets::icon::{Icon, icon};
use crate::widgets::scene_view::{key, scene_view};
use crate::widgets::segmented::segmented_on_card;
use iced::advanced::text::highlighter::{self, Highlighter};
use iced::widget::{
    Column, button, column, container, pick_list, row, rule, scrollable, space, text, text_editor,
    tooltip,
};
use iced::{Alignment, Element, Fill};
use sda_core::edits;
use sda_core::media::{self, Kind};
use sda_core::present::Source;
use sda_core::program::Look;
use sda_core::resolve::{SlideContent, resolve};
use sda_core::richtext::Block;
use sda_core::theme::Rgba;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

pub fn show<'a>(app: &'a App, e: &'a EditorState) -> Element<'a, Msg> {
    match &e.content {
        Content::Hymn(h) => hymn(app, e, h),
        Content::Text(t) => text_slide(app, e, t),
    }
}

fn hymn<'a>(app: &'a App, e: &'a EditorState, h: &'a HymnEdit) -> Element<'a, Msg> {
    let mut body = column![header(app, h)].spacing(ui_theme::SPACING);
    for part in [notes(app, h), letters(app, e)].into_iter().flatten() {
        body = body.push(part);
    }
    let body = body
        .push(
            scrollable(boxes(app, e, h))
                .id(st::boxes_scroll_id())
                .height(Fill)
                .spacing(6),
        )
        .push(rule::horizontal(1).style(ui_theme::divider))
        .push(footer(app, e, h));
    container(container(body).max_width(600))
        .center_x(Fill)
        .padding(12)
        .into()
}

fn header<'a>(app: &'a App, e: &'a HymnEdit) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let muted = ui_theme::palette().muted;
    let hymn = app.core.searcher.as_ref().and_then(|x| x.hymn_at(&e.hymn));
    let name = hymn.map_or(String::new(), |h| match &h.number {
        Some(n) => format!("{n} · {}", h.title),
        None => h.title.clone(),
    });
    let mut info = row![text(name).size(13).color(muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    if let Some(h) = hymn {
        let lib = app.core.cfg.libraries.iter().find(|l| l.name == h.library);
        let tag = lib
            .and_then(|l| l.abbreviation.as_deref())
            .unwrap_or(&h.library);
        info = info.push(
            container(text(tag.to_string()).size(10).font(ui_theme::BOLD))
                .padding([3, 6])
                .style(ui_theme::source_tag),
        );
    }
    let mut head = row![
        column![
            text(&s.editor_hymn_title).size(16).font(ui_theme::BOLD),
            info
        ]
        .spacing(4)
        .width(Fill)
    ]
    .align_y(Alignment::Center);
    if edited(app, e) {
        head = head.push(
            container(text(&s.edited_tag).size(12))
                .padding([4, 10])
                .style(ui_theme::chip),
        );
    }
    head.into()
}

fn edited(app: &App, e: &HymnEdit) -> bool {
    app.core
        .searcher
        .as_ref()
        .is_some_and(|s| s.is_edited(&e.hymn))
}

fn notes<'a>(app: &'a App, e: &'a HymnEdit) -> Option<Element<'a, Msg>> {
    let s = &app.core.strings;
    let note = |lead: Element<'a, Msg>, t: &'a str| {
        row![lead, text(t).size(12).color(ui_theme::palette().muted)]
            .spacing(8)
            .align_y(Alignment::Center)
    };
    let hymn = app.core.searcher.as_ref().and_then(|x| x.hymn_at(&e.hymn));
    let mut col: Vec<Element<'a, Msg>> = Vec::new();
    if app.live.present.source == Source::Hymn(e.hymn.clone()) {
        col.push(note(live_tag(s), &s.editor_live_note).into());
    }
    if hymn.is_some_and(|h| as_is_on(app, h)) {
        col.push(
            note(
                icon(Icon::Presentation, 12.0).into(),
                &s.editor_original_note,
            )
            .into(),
        );
    }
    // A fix is plain text, so a pptx loses its own look on the first save.
    if media::kind_of(&e.hymn) == Some(Kind::Pptx) && !edited(app, e) {
        col.push(note(icon(Icon::TriangleAlert, 12.0).into(), &s.editor_pptx_note).into());
    }
    (!col.is_empty()).then(|| Column::with_children(col).spacing(6).into())
}

fn letters<'a>(app: &'a App, e: &'a EditorState) -> Option<Element<'a, Msg>> {
    let s = &app.core.strings;
    let keys = st::letters(&st::language(app, e));
    if keys.is_empty() {
        return None;
    }
    let mut r = row![].spacing(4);
    for &c in keys {
        let key = button(container(text(c.to_string()).size(15).font(ui_theme::BOLD)).center(32))
            .width(32)
            .height(32)
            .padding(0)
            .style(ui_theme::outline_button)
            .on_press_maybe((!e.saving).then_some(ed(EditorMsg::Letter(c))));
        r = r.push(tip(key, s.editor_insert_fmt.replace("{}", &c.to_string())));
    }
    Some(
        column![ui_theme::section_label(&s.editor_letters), r.wrap()]
            .spacing(6)
            .into(),
    )
}

fn tip<'a>(body: impl Into<Element<'a, Msg>>, label: String) -> Element<'a, Msg> {
    tooltip(
        body,
        container(text(label).size(12))
            .padding(6)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    )
    .into()
}

/// The keys of a box. On macOS the box types the letter of any Cmd key
/// besides c, x, v and a, so such a press goes on uncaptured to
/// `shortcuts::filter` as `cmd_key` does for a text field. Alt stays
/// allowed since AltGr reads as Ctrl and Alt on Windows.
pub fn box_keys(kp: text_editor::KeyPress) -> Option<text_editor::Binding<Msg>> {
    let cmd = kp.modifiers.command() && !kp.modifiers.alt();
    let b = text_editor::Binding::from_key_press(kp)?;
    (!(cmd && matches!(b, text_editor::Binding::Insert(_)))).then_some(b)
}

fn is_empty(b: &text_editor::Content) -> bool {
    b.text().trim().is_empty()
}

fn boxes<'a>(app: &'a App, e: &'a EditorState, h: &'a HymnEdit) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let labels = edits::boxes(&h.draft);
    let mut col = Column::new().spacing(12);
    for (i, b) in h.boxes.iter().enumerate() {
        // The slide number the thumbnails show. The title slide is 0.
        let n = h
            .draft
            .box_of
            .iter()
            .position(|x| *x == Some(i))
            .unwrap_or(i + 1);
        let caption = match labels.get(i).and_then(|l| l.label.as_deref()) {
            Some(l) => format!("{n} · {l}"),
            None => s.slide_fmt.replace("{}", &n.to_string()),
        };
        let mut head = row![ui_theme::section_label(&caption).width(Fill)];
        if h.clean.get(i).is_some_and(|c| *c != b.text()) {
            head = head.push(
                text(&s.editor_changed)
                    .size(11)
                    .color(ui_theme::palette().muted),
            );
        }
        let mut field = text_editor(b)
            .id(st::box_id(i))
            .key_binding(box_keys)
            .size(15)
            .min_height(80)
            .padding(8)
            .style(ui_theme::editor_box(is_empty(b)));
        if !e.saving {
            field = field.on_action(move |a| ed(EditorMsg::Edit(i, a)));
        }
        col = col.push(column![head, field].spacing(6));
    }
    col.into()
}

fn footer<'a>(app: &'a App, e: &'a EditorState, h: &'a HymnEdit) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let empty = h.boxes.iter().any(is_empty);
    match e.ask {
        Some(Ask::Close) => return ask_close(app, e, empty, &s.editor_close_ask),
        Some(Ask::Quit) => return ask_close(app, e, empty, &s.editor_quit_ask),
        Some(Ask::Reset) => return ask_reset(app),
        None => {}
    }
    let p = ui_theme::palette();
    let has_fix = edited(app, h);
    let reset = button(text(&s.reset).size(13))
        .padding([6, 12])
        .style(ui_theme::danger_ghost_button)
        .on_press_maybe((has_fix && !e.saving).then_some(ed(EditorMsg::ResetAsk)));
    let reset_tip = if has_fix {
        &s.editor_reset_tip
    } else {
        &s.editor_reset_none
    };
    let dirty = st::dirty(e);
    let status: Element<'a, Msg> = if e.saving {
        text(&s.editor_saving).size(12).color(p.muted).into()
    } else if let Some(err) = &e.error {
        text(s.editor_save_failed_fmt.replace("{}", err))
            .size(12)
            .color(p.danger)
            .into()
    } else if e.busy_until.is_some_and(|t| Instant::now() < t) {
        text(&s.editor_busy).size(12).color(p.warning).into()
    } else if empty {
        text(&s.editor_empty_slide).size(12).color(p.warning).into()
    } else if dirty {
        row![
            text("●").size(10).color(p.warning),
            text(&s.editor_unsaved).size(12)
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        space::horizontal().width(0).into()
    };
    let cancel = button(with_key(text(&s.cancel).size(13), "Esc".into()))
        .padding([6, 12])
        .style(ui_theme::outline_button)
        .on_press_maybe((!e.saving).then_some(ed(EditorMsg::Cancel)));
    let save = button(with_key(
        text(&s.save).size(13).font(ui_theme::BOLD),
        format!("{}S", cmd_label()),
    ))
    .padding([6, 12])
    .style(ui_theme::accent_button)
    .on_press_maybe((dirty && !empty && !e.saving).then_some(ed(EditorMsg::Save)));
    row![
        tip(reset, reset_tip.clone()),
        container(status).width(Fill),
        cancel,
        save
    ]
    .spacing(8)
    .height(36)
    .align_y(Alignment::Center)
    .into()
}

fn with_key<'a>(label: text::Text<'a>, key: String) -> Element<'a, Msg> {
    row![label, hint::key(key)]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
}

/// Close or quit with changes: Keep editing, Discard, Save and close.
fn ask_close<'a>(
    app: &'a App,
    e: &'a EditorState,
    blocked: bool,
    question: &'a str,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let can_save = !e.saving && !blocked;
    let buttons = row![
        space::horizontal(),
        button(text(&s.editor_keep).size(13))
            .padding([6, 12])
            .style(ui_theme::outline_button)
            .on_press(ed(EditorMsg::Keep)),
        button(text(&s.editor_discard).size(13))
            .padding([6, 12])
            .style(ui_theme::danger_ghost_button)
            .on_press_maybe((!e.saving).then_some(ed(EditorMsg::Discard))),
        button(text(&s.editor_save_close).size(13).font(ui_theme::BOLD))
            .padding([6, 12])
            .style(ui_theme::accent_button)
            .on_press_maybe(can_save.then_some(ed(EditorMsg::SaveAndClose))),
    ]
    .spacing(8);
    confirm(question, buttons.into())
}

fn ask_reset(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let buttons = row![
        space::horizontal(),
        button(text(&s.cancel).size(13))
            .padding([6, 12])
            .style(ui_theme::outline_button)
            .on_press(ed(EditorMsg::Keep)),
        button(text(&s.reset).size(13).font(ui_theme::BOLD))
            .padding([6, 12])
            .style(ui_theme::danger_button)
            .on_press(ed(EditorMsg::Reset)),
    ]
    .spacing(8);
    confirm(&s.editor_reset_ask, buttons.into())
}

fn confirm<'a>(question: &'a str, buttons: Element<'a, Msg>) -> Element<'a, Msg> {
    container(column![text(question).size(13).font(ui_theme::BOLD), buttons].spacing(8))
        .padding(8)
        .width(Fill)
        .style(ui_theme::confirm_block)
        .into()
}

/// The style of a run: bold and its color.
type Style = (bool, Option<Rgba>);

/// The styled byte ranges of each line of a block. Empty with no span.
fn line_styles(b: &Block) -> Vec<Vec<(Range<usize>, Style)>> {
    if b.spans.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![Vec::new()];
    let mut at = 0;
    for (run, bold, color) in b.runs() {
        for (n, piece) in run.split('\n').enumerate() {
            if n > 0 {
                lines.push(Vec::new());
                at = 0;
            }
            let len = piece.strip_suffix('\r').unwrap_or(piece).len();
            if (bold || color.is_some()) && len > 0 {
                let line = lines.last_mut().expect("one line at least");
                line.push((at..at + len, (bold, color)));
            }
            at += piece.len();
        }
    }
    lines
}

/// Draws the bold and the color of a block in its box.
struct Styled {
    lines: Vec<Vec<(Range<usize>, Style)>>,
    current: usize,
}

impl Highlighter for Styled {
    type Settings = Vec<Vec<(Range<usize>, Style)>>;
    type Highlight = Style;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Style)>;

    fn new(settings: &Self::Settings) -> Self {
        Styled {
            lines: settings.clone(),
            current: 0,
        }
    }

    fn update(&mut self, settings: &Self::Settings) {
        self.lines = settings.clone();
        self.current = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.current = self.current.min(line);
    }

    fn highlight_line(&mut self, _line: &str) -> Self::Iterator<'_> {
        let styles = self.lines.get(self.current).cloned().unwrap_or_default();
        self.current += 1;
        styles.into_iter()
    }

    fn current_line(&self) -> usize {
        self.current
    }
}

fn style_format(st: &Style, _theme: &iced::Theme) -> highlighter::Format<iced::Font> {
    highlighter::Format {
        color: st.1.map(crate::view::themes::to_color),
        font: st.0.then_some(ui_theme::BOLD),
    }
}

/// The keys of the title box: those of a body box with no Enter.
fn title_keys(kp: text_editor::KeyPress) -> Option<text_editor::Binding<Msg>> {
    box_keys(kp).filter(|b| !matches!(b, text_editor::Binding::Enter))
}

const PREVIEW_W: f32 = 316.0;
const PREVIEW_H: f32 = 178.0;
const RIGHT_W: f32 = 340.0;

fn text_slide<'a>(app: &'a App, e: &'a EditorState, t: &'a TextEdit) -> Element<'a, Msg> {
    let mut left = column![title_box(app, t), format_row(app, t)].spacing(ui_theme::SPACING);
    if let Some(l) = letters(app, e) {
        left = left.push(l);
    }
    left = left.push(body_box(app, t));
    let columns = row![
        left.width(Fill).height(Fill),
        right_column(app, t).width(RIGHT_W)
    ]
    .spacing(12)
    .height(Fill);
    let mut body = column![].spacing(ui_theme::SPACING);
    if let Some(n) = text_notes(app, t) {
        body = body.push(n);
    }
    body.push(columns)
        .push(rule::horizontal(1).style(ui_theme::divider))
        .push(text_footer(app, e, t))
        .padding(12)
        .into()
}

fn title_box<'a>(app: &'a App, t: &'a TextEdit) -> Element<'a, Msg> {
    text_editor(&t.title)
        .id(st::title_id())
        .placeholder(app.core.strings.text_title_hint.as_str())
        .key_binding(title_keys)
        .font(ui_theme::BOLD)
        .size(16)
        .padding(8)
        .style(ui_theme::editor_box(t.title_block.text.trim().is_empty()))
        .highlight_with::<Styled>(line_styles(&t.title_block), style_format)
        .on_action(|a| ed(EditorMsg::TitleEdit(a)))
        .into()
}

fn body_box<'a>(app: &'a App, t: &'a TextEdit) -> Element<'a, Msg> {
    text_editor(&t.body)
        .id(st::body_id())
        .placeholder(app.core.strings.text_body_hint.as_str())
        .key_binding(box_keys)
        .size(15)
        // Six lines of text at 15 and the padding.
        .min_height(6.0 * 15.0 * 1.3 + 16.0)
        .height(Fill)
        .padding(8)
        .style(ui_theme::editor_box(t.body_block.text.trim().is_empty()))
        .highlight_with::<Styled>(line_styles(&t.body_block), style_format)
        .on_action(|a| ed(EditorMsg::BodyEdit(a)))
        .into()
}

/// The theme the slide shows under: its own look, else the live theme.
fn shown_theme<'a>(
    app: &'a App,
    own: &'a Option<sda_core::theme::Theme>,
) -> &'a sda_core::theme::Theme {
    own.as_ref().unwrap_or(&app.live.theme)
}

fn format_row<'a>(app: &'a App, t: &'a TextEdit) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let (c, b) = if t.in_title {
        (&t.title, &t.title_block)
    } else {
        (&t.body, &t.body_block)
    };
    let range = st::selection(c).unwrap_or(0..b.text.chars().count());
    let bold_on = b.all_bold(range);
    let bold = button(container(icon(Icon::Bold, 15.0)).center(32))
        .width(32)
        .height(32)
        .padding(0)
        .style(move |th, st| {
            if bold_on {
                ui_theme::segment_button(true)(th, st)
            } else {
                ui_theme::outline_button(th, st)
            }
        })
        .on_press(ed(EditorMsg::Bold));
    let own = program::look_theme(app, &t.look).0;
    let text_color = shown_theme(app, &own).text.color.resolve(None, Rgba::WHITE);
    let colors = [
        Rgba::WHITE,
        Rgba::new(242, 193, 78, 255),
        Rgba::new(230, 57, 70, 255),
        Rgba::new(69, 123, 237, 255),
        Rgba::new(76, 175, 80, 255),
        text_color,
    ];
    let mut r = row![tip(bold, format!("{} · {}B", s.text_bold, cmd_label()))]
        .spacing(6)
        .align_y(Alignment::Center);
    for c in colors {
        r = r.push(swatch(c, 24.0, Some(ed(EditorMsg::Color(c)))));
    }
    let plain = button(container(icon(Icon::X, 15.0)).center(32))
        .width(32)
        .height(32)
        .padding(0)
        .style(ui_theme::outline_button)
        .on_press(ed(EditorMsg::Plain));
    r.push(tip(plain, s.text_plain.clone())).height(32).into()
}

fn right_column<'a>(app: &'a App, t: &'a TextEdit) -> Column<'a, Msg> {
    let s = &app.core.strings;
    let p = ui_theme::palette();
    let (own, issue) = program::look_theme(app, &t.look);
    let frame: Element<'a, Msg> = match (preview(app, t, &own), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("editor_preview"), scene),
        (Some(_), false) => text(&s.gpu_unavailable).size(13).center().into(),
        (None, _) => space::horizontal().into(),
    };
    let stage = container(frame)
        .width(PREVIEW_W)
        .height(PREVIEW_H)
        .style(ui_theme::thumb_frame);
    // Values for the segments: live theme, a theme, a picture.
    let at = match t.look {
        Look::LiveTheme => 0,
        Look::Theme { .. } => 1,
        Look::Picture { .. } => 2,
    };
    let active = app.live.theme.name.clone();
    let segments = segmented_on_card(
        [
            (s.bg_live_theme.as_str(), 0),
            (s.theme_label.as_str(), 1),
            (s.bg_picture.as_str(), 2),
        ],
        at,
        move |v| match v {
            1 => ed(EditorMsg::LookTheme(active.clone())),
            2 => ed(EditorMsg::LookPicture),
            _ => ed(EditorMsg::LookLive),
        },
    );
    let mut col = column![
        ui_theme::section_label(&s.preview),
        stage,
        ui_theme::section_label(&s.text_background),
        segments,
    ]
    .spacing(ui_theme::SPACING);
    match &t.look {
        Look::Theme { name } => {
            let names: Vec<String> = app.core.themes.iter().map(|t| t.name.clone()).collect();
            let picked = names.iter().find(|n| *n == name).cloned();
            col = col.push(
                pick_list(names, picked, |n| ed(EditorMsg::LookTheme(n)))
                    .placeholder(name.as_str())
                    .style(ui_theme::picker)
                    .text_size(13)
                    .padding([7, 10])
                    .width(Fill),
            );
        }
        Look::Picture { path } => {
            let choose = button(text(format!("{}…", s.choose)).size(13))
                .padding([6, 12])
                .style(ui_theme::outline_button)
                .on_press(ed(EditorMsg::LookPicture));
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut r = row![choose].spacing(8).align_y(Alignment::Center);
            if issue == Some(LookIssue::PictureGone) {
                r = r.push(text(&s.picture_missing).size(12).color(p.warning));
            }
            let tile = container(icon(Icon::Image, 15.0).color(p.muted))
                .width(32)
                .height(32)
                .center_x(32)
                .center_y(32)
                .style(ui_theme::icon_tile);
            col = col.push(r).push(
                row![
                    tile,
                    container(text(name).size(12).wrapping(text::Wrapping::None))
                        .width(Fill)
                        .clip(true)
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        Look::LiveTheme => {}
    }
    col
}

/// The slide drawn under `own`, else under the live theme.
fn preview(
    app: &App,
    t: &TextEdit,
    own: &Option<sda_core::theme::Theme>,
) -> Option<Arc<sda_render::Scene>> {
    let theme = shown_theme(app, own);
    let slide = SlideContent::Text {
        title: t.title_block.clone(),
        body: t.body_block.clone(),
    };
    let resolved = Arc::new(resolve(theme, &slide, None)?);
    // shortcut: a picture shows once the projector decoded it, decode it
    // for the editor too if operators pick pictures here often.
    Some(crate::state::present::still(
        theme,
        &app.live.bitmaps,
        sda_render::Layer::Text(resolved),
        (1280, 720),
    ))
}

/// The live note and the note of a slide that left the program.
fn text_notes<'a>(app: &'a App, t: &'a TextEdit) -> Option<Element<'a, Msg>> {
    let s = &app.core.strings;
    let p = ui_theme::palette();
    if t.gone {
        return Some(
            row![
                icon(Icon::TriangleAlert, 12.0).color(p.warning),
                text(&s.text_point_gone).size(12).color(p.warning)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
        );
    }
    let live = t.item.is_some() && app.live.present.point == t.item;
    live.then(|| {
        row![live_tag(s), text(&s.text_live_note).size(12).color(p.muted)]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
    })
}

fn text_footer<'a>(app: &'a App, e: &'a EditorState, t: &'a TextEdit) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let can_save = st::can_save_text(t);
    match e.ask {
        Some(Ask::Close) => return ask_close(app, e, !can_save, &s.editor_close_ask),
        Some(Ask::Quit) => return ask_close(app, e, !can_save, &s.editor_quit_ask),
        _ => {}
    }
    let p = ui_theme::palette();
    let status: Element<'a, Msg> = if e.busy_until.is_some_and(|b| Instant::now() < b) {
        text(&s.editor_busy).size(12).color(p.warning).into()
    } else if st::dirty(e) && !t.gone {
        row![
            text("●").size(10).color(p.warning),
            text(&s.editor_unsaved).size(12)
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        space::horizontal().width(0).into()
    };
    let cancel = button(with_key(text(&s.cancel).size(13), "Esc".into()))
        .padding([6, 12])
        .style(ui_theme::outline_button)
        .on_press(ed(EditorMsg::Cancel));
    let label = if t.item.is_none() {
        &s.program_add_to
    } else {
        &s.save
    };
    let save = button(with_key(
        text(label).size(13).font(ui_theme::BOLD),
        format!("{}S", cmd_label()),
    ))
    .padding([6, 12])
    .style(ui_theme::accent_button)
    .on_press_maybe(can_save.then_some(ed(EditorMsg::Save)));
    row![container(status).width(Fill), cancel, save]
        .spacing(8)
        .height(36)
        .align_y(Alignment::Center)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_styles_give_byte_ranges_per_line() {
        let mut b = Block {
            text: "aș\nbț c".into(),
            spans: vec![],
        };
        assert!(line_styles(&b).is_empty(), "no span, no highlight");
        // "ș" to "b" across the line break, then "c" in red.
        b.set_bold(1..4, true);
        let red = Rgba::new(255, 0, 0, 255);
        b.set_color(6..7, Some(red));
        assert_eq!(
            line_styles(&b),
            [
                vec![(1..3, (true, None))],
                vec![(0..1, (true, None)), (4..5, (false, Some(red)))],
            ]
        );
    }
}
