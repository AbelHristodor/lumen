//! The editor window: the header, the notes, the letters row, one box per
//! slide and the footer.

use crate::app::App;
use crate::msg::{EditorMsg, Msg};
use crate::shortcuts::cmd_label;
use crate::state::editor::{self as st, Ask, Content, EditorState, HymnEdit};
use crate::state::present::as_is_on;
use crate::ui_theme;
use crate::view::program::live_tag;
use crate::widgets::hint;
use crate::widgets::icon::{Icon, icon};
use iced::widget::{
    Column, button, column, container, row, rule, scrollable, space, text, text_editor, tooltip,
};
use iced::{Alignment, Element, Fill};
use sda_core::edits;
use sda_core::media::{self, Kind};
use sda_core::present::Source;
use std::time::Instant;

fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

pub fn show<'a>(app: &'a App, e: &'a EditorState) -> Element<'a, Msg> {
    match &e.content {
        Content::Hymn(h) => hymn(app, e, h),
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
    empty: bool,
    question: &'a str,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let can_save = !e.saving && !empty;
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
