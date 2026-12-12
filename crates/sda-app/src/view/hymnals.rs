//! The hymnal row above the Present search box and the Hymnals dialog.

use crate::app::App;
use crate::msg::{HymnalsMsg, Msg};
use crate::shortcuts::Action;
use crate::state::tour::Target;
use crate::ui_theme;
use crate::view::bible::{gutter, thin_scrollbar};
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{self, Icon, icon};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    Column, button, center, column, container, mouse_area, opaque, pick_list, row, scrollable,
    space, text, text_input, tooltip,
};
use iced::{Alignment, Element, Fill};
use sda_core::hymnal::HymnalInfo;
use sda_core::library;

/// Id around the hymnal picker. A pick list shows no text to tests.
pub const PICKER_ID: &str = "hymnal-picker";
/// Id around the button that opens the Hymnals dialog.
pub const MANAGE_ID: &str = "hymnal-manage";
/// Id of the filter in the Hymnals dialog.
pub const FILTER_ID: &str = "hymnal-filter";

fn h(msg: HymnalsMsg) -> Msg {
    Msg::Hymnals(msg)
}

/// The row above the search box: the current library, the scope switch
/// and the button that opens the dialog.
pub fn bar(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let cfg = &app.core.cfg;
    let names: Vec<String> = cfg
        .libraries
        .iter()
        .filter(|l| l.enabled)
        .map(|l| l.name.clone())
        .collect();
    let current = library::current(cfg).map(|l| l.name.clone());
    let many = names.len() > 1;
    let picker = pick_list(names, current, |name| h(HymnalsMsg::Pick(name)))
        .placeholder(s.hymnals.as_str())
        .style(ui_theme::picker)
        .text_size(13)
        .padding([7, 10])
        .width(Fill);
    // A cog alone, as in the Bible tab. The tooltip names it.
    let manage = tooltip(
        button(icon(Icon::Settings, 16.0))
            .padding([7, 9])
            .style(ui_theme::ghost_button)
            .on_press(h(HymnalsMsg::Open)),
        container(text(&s.hymnals).size(12))
            .padding(8)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    );
    let top = row![
        container(picker).id(PICKER_ID).width(Fill),
        container(manage).id(MANAGE_ID),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let mut col = column![top].spacing(6);
    if many {
        col = col.push(segmented_on_card(
            [
                (s.hymnal_scope_all.as_str(), false),
                (s.hymnal_scope_one.as_str(), true),
            ],
            cfg.hymnal_only,
            |only| h(HymnalsMsg::Only(only)),
        ));
    }
    ring(app, Target::HymnalBar, col)
}

/// Catalog entries whose name, abbreviation, language or code contain the
/// filter, accents and case ignored.
pub fn filtered(app: &App) -> Vec<&HymnalInfo> {
    let q = sda_core::fold::fold(app.hymnals.filter.trim());
    app.hymnals
        .index
        .iter()
        .filter(|v| {
            q.is_empty()
                || [&v.name, &v.abbreviation, &v.language, &v.code]
                    .iter()
                    .any(|f| sda_core::fold::fold(f).contains(&q))
        })
        .collect()
}

/// The Hymnals dialog, drawn over the Present tab.
pub fn modal(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.hymnals;
    let close = button(labeled(None, &s.close, 13.0, Some(Action::Clear)))
        .padding([4, 10])
        .style(ui_theme::ghost_button)
        .on_press(h(HymnalsMsg::Close));
    let header = row![
        text(&s.hymnals).size(16).font(ui_theme::BOLD),
        space::horizontal(),
        close,
    ]
    .align_y(Alignment::Center);
    let filter = text_input(&s.hymnals_filter_hint, &st.filter)
        .id(FILTER_ID)
        .on_input(|t| h(HymnalsMsg::Filter(t)))
        .icon(icon::input_icon(Icon::Search, 13.0))
        .style(ui_theme::input)
        .padding([6, 10])
        .size(13);
    let mut col = column![header, filter].spacing(ui_theme::SPACING);
    if let Some(e) = &st.error {
        col = col.push(text(e.as_str()).size(12).color(ui_theme::palette().muted));
    }
    let list: Element<'_, Msg> = if st.index.is_empty() {
        let line = if st.busy.is_some() {
            &s.status_loading
        } else {
            &s.bible_download
        };
        center(
            text(line.as_str())
                .size(13)
                .color(ui_theme::palette().muted),
        )
        .height(120)
        .into()
    } else {
        scrollable(gutter(rows(app)))
            .direction(thin_scrollbar())
            .into()
    };
    col = col.push(list);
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
    .on_press(h(HymnalsMsg::Close))
    .into()
}

/// One row per catalog entry, under a line for each language.
fn rows(app: &App) -> Element<'_, Msg> {
    let mut col = Column::new().spacing(6);
    let mut language: Option<&str> = None;
    for v in filtered(app) {
        if language != Some(v.language.as_str()) {
            language = Some(&v.language);
            col = col.push(
                text(v.language.as_str())
                    .size(12)
                    .color(ui_theme::palette().muted)
                    .font(ui_theme::BOLD),
            );
        }
        col = col.push(hymnal_row(app, v));
    }
    col.into()
}

fn hymnal_row<'a>(app: &'a App, v: &'a HymnalInfo) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let installed = app
        .core
        .cfg
        .libraries
        .iter()
        .any(|l| l.code.as_deref() == Some(v.code.as_str()));
    // Both actions wait for a running sync or download, as
    // `state::hymnals::update` does.
    let free = !app.status.sync_busy && app.hymnals.busy.is_none();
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
    let action = if installed {
        button(text(&s.bible_remove).size(12))
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press_maybe(free.then(|| h(HymnalsMsg::Remove(v.code.clone()))))
    } else {
        button(text(&s.bible_download).size(12))
            .padding([4, 10])
            .style(ui_theme::accent_button)
            .on_press_maybe(free.then(|| h(HymnalsMsg::Download(v.code.clone()))))
    };
    let songs = s.hymnal_songs_fmt.replace("{}", &v.songs.to_string());
    let mut r = row![
        text(v.abbreviation.as_str()).size(13).width(70),
        text(v.name.as_str()).size(13).width(Fill),
        text(songs).size(12).color(ui_theme::palette().muted),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    if let Some(chip) = license {
        r = r.push(chip);
    }
    r.push(action).into()
}
