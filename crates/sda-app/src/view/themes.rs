//! Themes tab view. Owned by the Themes tab task. Theme cards on the left,
//! the live preview and the form on the right.

use crate::app::App;
use crate::msg::themes::Sample;
use crate::msg::{Msg, ThemesMsg};
use crate::shortcuts::Action;
use crate::state::themes::{PICKER_SURFACE_ID, PREVIEW_SAMPLE, Picker, sorted_themes, thumb_for};
use crate::ui_theme;
use crate::widgets::card::card;
use crate::widgets::color_picker;
use crate::widgets::hint;
use crate::widgets::scene_view::{key, scene_view};
use crate::widgets::segmented::segmented;
use iced::widget::{
    Column, Row, button, checkbox, column, container, mouse_area, opaque, responsive, row,
    scrollable, space, stack, text,
};
use iced::{Alignment, Border, Color, Element, Fill};
use sda_core::resolve::ResolvedSlide;
use sda_core::theme::{Background, Rgba, Theme};
use sda_render::{BackgroundState, Layer, Scene};
use std::sync::Arc;
use std::time::Instant;

/// Lives next to this file. Declared here so `view/mod.rs` stays untouched.
#[path = "theme_form.rs"]
pub mod theme_form;

const LIST_WIDTH: f32 = 300.0;
const THUMB_W: f32 = 96.0;
const THUMB_H: f32 = 54.0;
/// The preview frame is 16 by 9 like the projector, at most this tall.
const PREVIEW_MAX_H: f32 = 540.0;
/// Scrollbar width plus margin, so the form never sits under the bar.
const SCROLL_GUTTER: f32 = 10.0;

pub fn show(app: &App) -> Element<'_, Msg> {
    let page: Element<'_, Msg> = row![theme_list(app), editor(app)]
        .spacing(ui_theme::SPACING)
        .padding([0, ui_theme::SPACING as u16])
        .height(Fill)
        .into();
    match &app.themes.picker {
        Some(p) => stack![page, opaque(picker_card(app, p))].into(),
        None => page,
    }
}

/// Most quick colors the picker offers.
const PICKER_SWATCHES: usize = 9;

/// The colors the draft already uses, each once, for quick reuse.
fn theme_colors(t: &Theme) -> Vec<Rgba> {
    let mut all: Vec<Rgba> = Vec::new();
    for p in [t.text.color, t.reference.color] {
        if let sda_core::theme::Prop::Set(c) = p {
            all.push(c);
        }
    }
    match &t.background {
        Background::Solid(c) => all.push(*c),
        Background::Gradient { stops, .. } => all.extend(stops.iter().map(|s| s.1)),
        Background::Particles { base, color, .. } => all.extend([*base, *color]),
        Background::Scene { kind, colors, .. } => {
            all.extend(&colors[..kind.color_count()]);
        }
        Background::Image(_) | Background::Video { .. } => {}
    }
    let mut out: Vec<Rgba> = Vec::new();
    for c in all {
        let c = Rgba { a: 255, ..c };
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out.truncate(PICKER_SWATCHES);
    out
}

/// The color picker over the tab. It sits at the right so the preview on
/// the left stays in view and shows every change as it is made. A click
/// outside the card closes it.
fn picker_card<'a>(app: &'a App, p: &'a Picker) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let set = |c: Rgba| Msg::Themes(ThemesMsg::PickerSet(c));
    let surface = container(color_picker::surface(p.hsv, |(h, s, v)| {
        Msg::Themes(ThemesMsg::PickerHsv(h, s, v))
    }))
    .id(iced::widget::Id::new(PICKER_SURFACE_ID));
    // The color the field had, then the color it has now. A click on the
    // first one goes back to it.
    let compare = row![
        theme_form::swatch(p.before, 28.0, Some(set(p.before))),
        theme_form::swatch(p.color(), 28.0, None),
        space::horizontal(),
        theme_form::hex_input(app, p.field, p.color()),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_y(Alignment::Center);
    let used = Row::with_children(
        theme_colors(&app.themes.draft)
            .into_iter()
            .map(|c| theme_form::swatch(c, 20.0, Some(set(c)))),
    )
    .spacing(6);
    let close = button(hint::labeled(None, &s.close, 13.0, Some(Action::Clear)))
        .padding([4, 10])
        .style(ui_theme::ghost_button)
        .on_press(Msg::Themes(ThemesMsg::PickerClose));
    let body = column![
        surface,
        compare,
        used,
        row![space::horizontal(), close].align_y(Alignment::Center),
    ]
    .spacing(ui_theme::SPACING)
    .width(color_picker::WIDTH);
    // A light dim. The preview behind it must stay easy to judge.
    let dim = |_: &iced::Theme| container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.25).into()),
        ..container::Style::default()
    };
    mouse_area(
        container(opaque(card(body)))
            .width(Fill)
            .height(Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Center)
            .padding(ui_theme::SPACING * 2.0)
            .style(dim),
    )
    .on_press(Msg::Themes(ThemesMsg::PickerClose))
    .into()
}

pub fn to_color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a as f32 / 255.0)
}

/// The renderer side of a background with no decoded files. Image and
/// video show black, which is what the live path shows before they load.
fn background_state(bg: &Background) -> BackgroundState {
    match bg {
        Background::Solid(c) => BackgroundState::Solid(*c),
        Background::Gradient {
            stops,
            angle,
            drift,
        } => BackgroundState::Gradient {
            stops: stops.clone(),
            angle: *angle,
            drift: *drift,
        },
        Background::Particles {
            base,
            color,
            count,
            speed,
        } => BackgroundState::Particles {
            base: *base,
            color: *color,
            count: *count,
            speed: *speed,
        },
        Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } => BackgroundState::Scene {
            kind: *kind,
            colors: *colors,
            speed: *speed,
            intensity: *intensity,
        },
        Background::Image(_) | Background::Video { .. } => BackgroundState::Solid(Rgba::BLACK),
    }
}

/// The background a card thumbnail shows. A video or image already decoded
/// for the projector or the preview is reused, so the card shows the real
/// frame. `None` when the file is not loaded anywhere.
pub fn thumb_background(app: &App, bg: &Background) -> Option<BackgroundState> {
    let states = [&app.live, &app.themes.preview];
    match bg {
        Background::Video { path } => states
            .iter()
            .find(|l| l.theme.background == *bg)
            .and_then(|l| l.video.clone())
            .map(BackgroundState::Video)
            .or_else(|| {
                states
                    .iter()
                    .find_map(|l| l.bitmaps.get(path))
                    .map(|b| BackgroundState::Image(b.clone()))
            }),
        Background::Image(path) => states
            .iter()
            .find_map(|l| l.bitmaps.get(path))
            .map(|b| BackgroundState::Image(b.clone())),
        other => Some(background_state(other)),
    }
}

/// Video and image frames are dimmed to this at most so the sample text
/// stays readable on a small tile.
const THUMB_MEDIA_OPACITY: f32 = 0.55;
/// Tile surface for a video or image that is not loaded anywhere. Not
/// black, so it does not pass for a black theme.
const MISSING_TILE: Rgba = Rgba::new(0x26, 0x2A, 0x33, 255);

pub fn thumb_scene(
    size: (u32, u32),
    background: BackgroundState,
    theme: &Theme,
    slide: Option<&Arc<ResolvedSlide>>,
    now: f32,
) -> Arc<Scene> {
    let media = matches!(
        background,
        BackgroundState::Video(_) | BackgroundState::Image(_)
    );
    let opacity = if media {
        theme.background_opacity.min(THUMB_MEDIA_OPACITY)
    } else {
        theme.background_opacity
    };
    Arc::new(Scene {
        size,
        background,
        background_opacity: opacity,
        current: slide.map(|s| Layer::Text(s.clone())),
        outgoing: None,
        transition: theme.transition,
        blank: false,
        now_secs: now,
    })
}

fn swatch_color(bg: &Background) -> Color {
    match bg {
        Background::Solid(c) | Background::Particles { base: c, .. } => to_color(*c),
        Background::Gradient { stops, .. } => stops.first().map_or(Color::BLACK, |s| to_color(s.1)),
        Background::Scene { colors, .. } => to_color(colors[0]),
        Background::Image(_) | Background::Video { .. } => Color::BLACK,
    }
}

/// A theme tile of `w` by `h` points. Shows the shared sample slide over
/// the theme background. A video or image not loaded anywhere gets a small
/// kind label instead of a bare black tile.
pub fn theme_tile<'a>(
    app: &'a App,
    theme: &'a Theme,
    slide: Option<Arc<ResolvedSlide>>,
    (w, h): (f32, f32),
    key_name: &'static str,
    now: f32,
) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let background = thumb_background(app, &theme.background);
    let missing = background.is_none();
    let scene = scene_view(
        key((key_name, theme.name.as_str())),
        thumb_scene(
            (w as u32 * 2, h as u32 * 2),
            background.unwrap_or(BackgroundState::Solid(MISSING_TILE)),
            theme,
            slide.as_ref(),
            now,
        ),
    );
    let mut layers = stack![scene];
    if missing {
        let kind = match &theme.background {
            Background::Video { .. } => s.theme_bg_video.as_str(),
            _ => s.theme_bg_image.as_str(),
        };
        layers = layers.push(
            container(
                container(text(kind).size(10))
                    .padding([1, 5])
                    .style(ui_theme::tile_label),
            )
            .width(Fill)
            .height(Fill)
            .padding(3)
            .align_x(Alignment::End)
            .align_y(Alignment::End),
        );
    }
    container(layers)
        .width(w)
        .height(h)
        .style(ui_theme::thumb_frame)
        .into()
}

fn theme_card<'a>(app: &'a App, i: usize, theme: &'a Theme, now: f32) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let thumb: Element<'a, Msg> = if app.gpu_ok {
        theme_tile(
            app,
            theme,
            thumb_for(app, theme),
            (THUMB_W, THUMB_H),
            "theme_card",
            now,
        )
    } else {
        let color = swatch_color(&theme.background);
        container(space::horizontal())
            .width(THUMB_W)
            .height(THUMB_H)
            .style(move |_| container::Style {
                background: Some(color.into()),
                border: Border::default().rounded(4.0),
                ..container::Style::default()
            })
            .into()
    };
    let mut info = row![text(theme.name.as_str()).size(14)]
        .spacing(6)
        .align_y(Alignment::Center);
    if theme.favorite {
        info = info.push(text("★").size(13).color(ui_theme::palette().accent));
    }
    if theme.name == app.core.active_theme.name {
        info = info.push(
            container(text(s.active_suffix.as_str()).size(11))
                .padding([2, 8])
                .style(ui_theme::chip),
        );
    }
    let selected = app.themes.draft_index == i;
    button(
        row![thumb, info]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding(6)
    .style(ui_theme::outlined_row(selected))
    .on_press(Msg::Themes(ThemesMsg::Select(i)))
    .into()
}

fn theme_list(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let now = app.themes.clock.elapsed().as_secs_f32();
    let ghost = |label: &str, msg: Option<Msg>| {
        button(text(label.to_string()).size(13))
            .padding([6, 12])
            .style(ui_theme::ghost_button)
            .on_press_maybe(msg)
    };
    let can_delete = !app.themes.draft.is_builtin_default();
    let toolbar = row![
        ghost(&s.theme_new, Some(Msg::Themes(ThemesMsg::New))),
        ghost(&s.theme_duplicate, Some(Msg::Themes(ThemesMsg::Duplicate))),
        ghost(
            &s.theme_delete,
            can_delete.then_some(Msg::Themes(ThemesMsg::Delete))
        ),
    ]
    .spacing(ui_theme::SPACING / 2.0);
    let cards = sorted_themes(&app.core)
        .into_iter()
        .enumerate()
        .fold(Column::new().spacing(4), |col, (i, t)| {
            col.push(theme_card(app, i, t, now))
        });
    card(
        column![
            ui_theme::section_label(&s.themes_heading),
            toolbar,
            scrollable(cards).height(Fill),
        ]
        .spacing(ui_theme::SPACING),
    )
    .width(LIST_WIDTH)
    .height(Fill)
    .into()
}

/// The preview card, `w` points wide inside the card padding.
fn preview(app: &App, w: f32) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let w = w.max(1.0);
    let h = (w * 9.0 / 16.0).min(PREVIEW_MAX_H);
    let w = h * 16.0 / 9.0;
    let frame: Element<'_, Msg> = if app.gpu_ok {
        container(scene_view(
            key("theme_preview"),
            app.themes
                .preview
                .scene((w as u32 * 2, h as u32 * 2), Instant::now()),
        ))
        .width(w)
        .height(h)
        .style(ui_theme::thumb_frame)
        .into()
    } else {
        let color = swatch_color(&app.themes.draft.background);
        container(text(PREVIEW_SAMPLE).size(20).center())
            .width(w)
            .height(h)
            .center_x(w)
            .center_y(h)
            .style(move |_| container::Style {
                background: Some(color.into()),
                border: Border::default().rounded(4.0),
                ..container::Style::default()
            })
            .into()
    };
    let draft = &app.themes.draft;
    let saved = app.core.theme_named(&draft.name).is_some();
    let is_active = app.core.active_theme.name == draft.name;
    let dirty = sorted_themes(&app.core)
        .get(app.themes.draft_index)
        .is_none_or(|t| *t != draft);
    let can_save = dirty && !draft.is_builtin_default();
    let mut toolbar = row![
        segmented(
            [
                (s.theme_sample_hymn.as_str(), Sample::Hymn),
                (s.theme_sample_bible.as_str(), Sample::Bible),
            ],
            app.themes.sample,
            |k| Msg::Themes(ThemesMsg::Sample(k)),
        ),
        button(text(s.theme_save.as_str()).size(13))
            .padding([6, 14])
            .style(ui_theme::accent_button)
            .on_press_maybe(can_save.then_some(Msg::Themes(ThemesMsg::Save))),
        button(text(s.theme_set_active.as_str()).size(13))
            .padding([6, 14])
            .style(ui_theme::ghost_button)
            .on_press_maybe(
                (saved && !is_active)
                    .then_some(Msg::Themes(ThemesMsg::SetActive(draft.name.clone())))
            ),
        checkbox(draft.favorite)
            .label(s.theme_favorite.as_str())
            .size(16)
            .text_size(13)
            .on_toggle_maybe(
                (!draft.is_builtin_default()).then_some(|f| Msg::Themes(ThemesMsg::Favorite(f)))
            ),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    if let Some(e) = &app.themes.error {
        toolbar = toolbar.push(text(e.as_str()).size(12).color(ui_theme::palette().muted));
    }
    card(
        column![ui_theme::section_label(&s.preview), frame, toolbar.wrap(),]
            .spacing(ui_theme::SPACING),
    )
    .width(Fill)
    .into()
}

fn scroll_column(body: Element<'_, Msg>) -> Element<'_, Msg> {
    scrollable(container(body).padding(iced::Padding::ZERO.right(SCROLL_GUTTER)))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(6)
                .margin(2)
                .scroller_width(6),
        ))
        .height(Fill)
        .width(Fill)
        .into()
}

/// Two scrolling columns. The left one holds the preview, filling its
/// width, above the text and reference sections.
fn editor(app: &App) -> Element<'_, Msg> {
    let right = theme_form::right_column(app);
    let left = responsive(move |avail| {
        // The card padding on both sides and the scrollbar gutter.
        let w = avail.width - 2.0 * ui_theme::SPACING - SCROLL_GUTTER;
        let form = theme_form::left_column(app);
        scroll_column(
            column![preview(app, w), form]
                .spacing(ui_theme::SPACING)
                .into(),
        )
    });
    row![left, scroll_column(right)]
        .spacing(ui_theme::SPACING)
        .height(Fill)
        .width(Fill)
        .into()
}
