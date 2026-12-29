//! Settings tab view. Owned by the Settings tab task.

use crate::app::App;
use crate::displays;
use crate::msg::settings::Section;
use crate::msg::{HymnalsMsg, Msg, SettingsMsg, TourMsg};
use crate::state::settings::{data_dir, installed_bibles};
use crate::state::tour::Target;
use crate::ui_theme::{self, AppTheme};
use crate::view::tour::ring;
use crate::widgets::card::card;
use crate::widgets::icon::{Icon, icon};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    Column, button, column, container, pick_list, row, scrollable, space, text, text_input, toggler,
};
use iced::{Alignment, Element, Fill};
use sda_core::asis::Converter;
use sda_core::i18n::Language;
use sda_core::library;

#[path = "screen_picker.rs"]
pub mod screen_picker;

/// The container of the button that shows the tour again.
pub const TOUR_AGAIN_ID: &str = "settings-tour";

fn m(msg: SettingsMsg) -> Msg {
    Msg::Settings(msg)
}

/// Items under one heading sit close. Groups sit far apart.
fn group<'a>(items: impl IntoIterator<Item = Element<'a, Msg>>) -> Element<'a, Msg> {
    items
        .into_iter()
        .fold(
            Column::new().spacing(ui_theme::SPACING * 0.75),
            Column::push,
        )
        .into()
}

fn heading(label: &str) -> Element<'_, Msg> {
    ui_theme::section_label(label).into()
}

fn hint<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    text(label).size(13).color(ui_theme::palette().muted).into()
}

fn ghost<'a>(label: &'a str, msg: Option<Msg>) -> Element<'a, Msg> {
    button(text(label).size(13))
        .padding([6, 12])
        .style(ui_theme::ghost_button)
        .on_press_maybe(msg)
        .into()
}

fn chip(label: String) -> Element<'static, Msg> {
    container(text(label).size(12))
        .padding([3, 8])
        .style(ui_theme::chip)
        .into()
}

/// A status chip with a colored dot, like the library chip in the top bar.
fn dot_chip(label: &str, dot: iced::Color) -> Element<'_, Msg> {
    container(
        row![text("●").size(9).color(dot), text(label).size(12)]
            .spacing(6)
            .align_y(Alignment::Center),
    )
    .padding([3, 10])
    .style(ui_theme::chip)
    .into()
}

/// Keep the start and the end of a long path.
fn truncate_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let head = max / 3;
    let tail = max - head - 1;
    let start: String = s.chars().take(head).collect();
    let end: String = s.chars().skip(n - tail).collect();
    format!("{start}…{end}")
}

pub fn show(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let section = app.settings.section;
    let nav = Section::ALL
        .iter()
        .fold(Column::new().spacing(4), |col, sec| {
            col.push(
                button(text(sec.label(s)).size(14))
                    .padding([8, 12])
                    .width(Fill)
                    .style(ui_theme::segment_button(*sec == section))
                    .on_press(m(SettingsMsg::Section(*sec))),
            )
        });
    let body = match section {
        Section::General => general(app),
        Section::Appearance => appearance(app),
        Section::Library => library_section(app),
        Section::Display => display(app),
        Section::Presenting => presenting(app),
        Section::Downloads => crate::view::downloads::section(app),
        Section::About => about(app),
    };
    row![
        ring(app, Target::SettingsNav, card(nav).width(180).height(Fill)),
        card(scrollable(body.spacing(ui_theme::SPACING * 2.0).width(Fill)).height(Fill))
            .width(Fill)
            .height(Fill),
    ]
    .spacing(ui_theme::SPACING)
    .padding([0, ui_theme::SPACING as u16])
    .height(Fill)
    .into()
}

fn general(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let langs = segmented_on_card(
        Language::all().into_iter().map(|l| (l.label(), l)),
        app.core.language,
        |l| m(SettingsMsg::Language(l)),
    );
    let checking = app.status.update.as_deref() == Some(s.update_checking.as_str());
    // Off once an update is installed, so a second check never swaps the app again.
    let mut updates = row![ghost(
        &s.check_updates,
        (!checking && !app.status.update_restart).then_some(m(SettingsMsg::CheckUpdate)),
    )]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    if let Some(u) = app.status.update.as_deref().filter(|u| !u.is_empty()) {
        let palette = ui_theme::theme().palette();
        let dot = if checking {
            ui_theme::palette().accent
        } else if app.status.update_staged {
            palette.warning
        } else if *u == s.update_failed {
            palette.danger
        } else {
            palette.success
        };
        updates = updates.push(dot_chip(u, dot));
    }
    if app.status.update_restart {
        updates = updates.push(ghost(
            &s.update_restart,
            app.projectors.is_empty().then_some(Msg::RestartForUpdate),
        ));
    }
    let tour = group([
        heading(&s.tour_heading),
        container(ghost(
            &s.tour_again,
            app.projectors
                .is_empty()
                .then_some(Msg::Tour(TourMsg::Open)),
        ))
        .id(TOUR_AGAIN_ID)
        .into(),
        hint(&s.tour_again_hint),
    ]);
    column![
        group([heading(&s.language_heading), langs]),
        group([updates.into()]),
        ring(app, Target::TourAgain, tour),
    ]
}

/// One row per app theme: three swatches, the name, an accent outline on
/// the active one.
fn appearance(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let active = ui_theme::app_theme();
    let swatch = |c: iced::Color| {
        container(space().width(18).height(18)).style(move |_| container::Style {
            background: Some(c.into()),
            border: iced::Border {
                color: ui_theme::palette().surface_hi,
                width: 1.0,
                radius: 4.0.into(),
            },
            ..container::Style::default()
        })
    };
    let rows = AppTheme::ALL.into_iter().map(|t| {
        let p = t.palette();
        button(
            row![
                row![swatch(p.bg), swatch(p.surface), swatch(p.accent)].spacing(4),
                text(t.label()).size(14),
            ]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Fill)
        .style(ui_theme::outlined_row(t == active))
        .on_press(m(SettingsMsg::AppTheme(t)))
        .into()
    });
    column![group([
        heading(&s.app_theme_heading),
        hint(&s.app_theme_hint),
        Column::with_children(rows).spacing(4).into(),
    ])]
}

fn library_section(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let busy = app.status.sync_busy;
    let sync_label = if busy {
        &s.syncing_button
    } else {
        &s.force_sync_button
    };
    let palette = ui_theme::theme().palette();
    let dot = if app.status.library_error {
        palette.danger
    } else if busy {
        ui_theme::palette().accent
    } else {
        palette.success
    };
    let sync_row = row![
        ghost(sync_label, (!busy).then_some(m(SettingsMsg::ForceSync))),
        dot_chip(&app.status.library, dot),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);

    let folders: Vec<&library::Library> = app
        .core
        .cfg
        .libraries
        .iter()
        .filter(|l| !l.managed_by_git)
        .collect();
    let mut table = Column::new().spacing(6);
    if folders.is_empty() {
        table = table.push(hint(&s.user_libraries_description));
    }
    for lib in folders {
        let path = lib.path.clone();
        let mut r = row![
            container(text(lib.name.as_str()).size(13)).width(160),
            container(
                text(truncate_middle(&lib.path, 48))
                    .size(12)
                    .color(ui_theme::palette().muted)
            )
            .width(Fill),
            toggler(lib.enabled).size(18).on_toggle({
                let path = path.clone();
                move |on| m(SettingsMsg::EnableFolder(path.clone(), on))
            }),
        ]
        .spacing(ui_theme::SPACING)
        .align_y(Alignment::Center);
        let state = if library::library_available(&lib.path) {
            &s.library_available
        } else {
            &s.library_missing
        };
        r = r.push(chip(state.clone()));
        r = r.push(ghost(&s.remove, Some(m(SettingsMsg::RemoveFolder(path)))));
        table = table.push(
            container(r)
                .padding([6, 10])
                .width(Fill)
                .style(|_| container::Style {
                    background: Some(ui_theme::palette().surface_hi.into()),
                    border: iced::Border::default().rounded(ui_theme::RADIUS),
                    ..container::Style::default()
                }),
        );
    }
    let mut folders_group = vec![
        heading(&s.user_libraries_heading),
        table.into(),
        ghost(&s.add_folder_button, Some(m(SettingsMsg::AddFolder))),
    ];
    if let Some(e) = &app.settings.folder_error {
        folders_group.push(
            text(e.as_str())
                .size(13)
                .color(ui_theme::theme().palette().danger)
                .into(),
        );
    }
    let mut sync_group = vec![
        heading(&s.library_heading),
        hint(&s.force_sync_description),
        sync_row.into(),
    ];
    if let Some(detail) = &app.status.library_detail {
        sync_group.push(hint(detail));
    }
    let mut hymnals_group = vec![heading(&s.hymnals)];
    for lib in app.core.cfg.libraries.iter().filter(|l| l.code.is_some()) {
        let line = match &lib.language {
            Some(language) => format!("{} · {language}", lib.name),
            None => lib.name.clone(),
        };
        hymnals_group.push(hint(line));
    }
    hymnals_group.push(ghost(&s.hymnals, Some(Msg::Hymnals(HymnalsMsg::Open))));
    column![
        group(sync_group),
        group(hymnals_group),
        group(folders_group)
    ]
}

fn display(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let picker = screen_picker::show(&app.displays, app.projector_display, |i| {
        m(SettingsMsg::DefaultDisplay(i))
    });
    let selected = app.projector_display.and_then(|i| app.displays.get(i));
    let default = pick_list(app.displays.as_slice(), selected, |d| {
        m(SettingsMsg::DefaultDisplay(d.index))
    })
    .placeholder(s.display.as_str())
    .style(ui_theme::picker)
    .text_size(13)
    .padding([6, 10]);
    let controls = row![
        ghost(
            &s.identify,
            (!app.displays.is_empty()).then_some(m(SettingsMsg::Identify))
        ),
        hint(&s.default_display),
        default,
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    let mut items = vec![
        heading(&s.settings_display),
        hint(&s.settings_display_hint),
        container(picker)
            .padding(4)
            .style(|_| container::Style {
                background: Some(ui_theme::palette().bg.into()),
                border: iced::Border::default().rounded(ui_theme::RADIUS),
                ..container::Style::default()
            })
            .into(),
        controls.into(),
        hint(&s.identify_hint),
    ];
    if app.displays.len() < 2 {
        items.push(hint(&s.single_display_hint));
    }
    let mut col = column![group(items)];
    if app.displays.len() >= 3 || !app.core.cfg.output_presets.is_empty() {
        col = col.push(presets(app));
    }
    col
}

/// Id of the container around the button of display `display` in preset `preset`.
pub fn preset_screen_id(preset: usize, display: usize) -> String {
    format!("preset-{preset}-screen-{display}")
}

fn presets(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let mut items = vec![heading(&s.presets), hint(&s.presets_hint)];
    for (p, preset) in app.core.cfg.output_presets.iter().enumerate() {
        let hits = displays::resolve(&preset.screens, &app.displays);
        let name = text_input(&s.preset_new, &preset.name)
            .on_input(move |t| m(SettingsMsg::PresetName(p, t)))
            .style(ui_theme::input)
            .padding([6, 10])
            .size(13)
            .width(200);
        let mut line = row![name]
            .spacing(ui_theme::SPACING / 2.0)
            .align_y(Alignment::Center);
        for d in &app.displays {
            let style = if hits.contains(&Some(d.index)) {
                ui_theme::accent_button
            } else {
                ui_theme::ghost_button
            };
            let b = button(text((d.index + 1).to_string()).size(13))
                .padding([6, 12])
                .style(style)
                .on_press(m(SettingsMsg::PresetScreen(p, d.index)));
            line = line.push(container(b).id(iced::widget::Id::from(preset_screen_id(p, d.index))));
        }
        line = line.push(
            button(icon(Icon::X, 13.0))
                .padding(6)
                .style(ui_theme::ghost_button)
                .on_press(m(SettingsMsg::PresetRemove(p))),
        );
        items.push(line.into());
        if hits.contains(&None) {
            items.push(hint(&s.preset_missing));
        }
    }
    items.push(ghost(&s.preset_new, Some(m(SettingsMsg::PresetAdd))));
    group(items)
}

fn presenting(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let mut conv = row![].spacing(ui_theme::SPACING).align_y(Alignment::Center);
    match &app.core.converter {
        Some(Converter::LibreOffice(p) | Converter::PowerPoint(p) | Converter::DeckCraft(p)) => {
            conv = conv
                .push(text(s.converter_found.as_str()).size(13))
                .push(chip(truncate_middle(&p.to_string_lossy(), 48)));
        }
        None => conv = conv.push(hint(&s.converter_missing)),
    }
    conv = conv.push(ghost(
        &s.detect_again,
        Some(m(SettingsMsg::DetectConverter)),
    ));

    let codes = installed_bibles(&app.core.paths.bibles_dir);
    let chosen = app
        .core
        .cfg
        .bible_version
        .clone()
        .filter(|c| codes.contains(c));
    let bible = row![
        hint(&s.bible_version),
        pick_list(codes, chosen, |c| m(SettingsMsg::BibleDefault(c)))
            .placeholder(s.choose.as_str())
            .style(ui_theme::picker)
            .text_size(13)
            .padding([6, 10]),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    column![
        group([
            heading(&s.settings_presenting),
            hint(&s.settings_presenting_hint),
        ]),
        group([heading(&s.original), conv.into()]),
        group([heading(&s.tab_bible), bible.into()]),
    ]
}

fn about(app: &App) -> Column<'_, Msg> {
    let s = &app.core.strings;
    let version = format!("{}{}", s.version_prefix, env!("CARGO_PKG_VERSION"));
    let dir = data_dir(app);
    column![
        group([
            heading(&s.app_title),
            text(version).size(15).font(ui_theme::BOLD).into(),
            hint(&s.font_licenses),
        ]),
        group([
            heading(&s.data_folder),
            row![
                text(truncate_middle(&dir.to_string_lossy(), 80)).size(13),
                ghost(&s.reveal_in_folder, Some(m(SettingsMsg::RevealData))),
            ]
            .spacing(ui_theme::SPACING)
            .align_y(Alignment::Center)
            .into(),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::truncate_middle;

    #[test]
    fn truncate_keeps_both_ends() {
        assert_eq!(truncate_middle("short", 10), "short");
        let t = truncate_middle("/Users/someone/Documents/Hymns/Folder", 20);
        assert_eq!(t.chars().count(), 20);
        assert!(t.starts_with("/Users"));
        assert!(t.ends_with("Folder"));
        assert!(t.contains('…'));
    }
}
