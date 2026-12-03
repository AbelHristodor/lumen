# Multi Display Projection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The operator projects the live slide to several screens at once and picks a saved set of screens in the Live strip.

**Architecture:** The one projector window becomes a list of windows. Each entry is a window id plus a display index. A pure function `outputs` gives the displays to project to from the active preset or from the single display choice. A function `retarget` closes and opens only the windows that differ. Presets live in `Config` and name screens by display name and rectangle so they survive a replug.

**Tech Stack:** Rust 1.88. Iced 0.14. `display-info` 0.5. `iced_test` Simulator. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-03-multi-display-design.md`. Read it before any task.

**Repo:** `/Users/abelor/projects/lumen` on a new branch `multi-display`. Never push.

## Global Constraints

- No new dependency.
- With two displays or fewer and no preset the app looks and acts as 2.4.3.
- Every screen shows the same slide.
- `output_display` keeps its meaning. A preset run never changes it.
- A new UI string needs En and It and Ro or the build fails. Add it to the list in `i18n.rs` near line 518 too.
- Each test fails when its bug is present and does not restate the code.
- The app stays thin. Workers and `Task` rules in `CLAUDE.md` hold.
- `cargo clippy --workspace --all-targets -- -D warnings` passes after every task.
- Commit after each task with a message in the style of `git log`.

## Review Focus

- Two projectors of the same model in one preset. Each saved screen finds its own display. Test in Task 2.
- A screen is unplugged while live and the OS closes its window. The other windows stay. Test in Task 3.
- A preset saved in one room is active in a room with none of its screens. The single display choice is used and the preset stays saved. Test in Task 3.
- A preset is removed while another one after it is active. The active index still names the same preset. Test in Task 5.
- A config written by 2.4.3 loads and a preset run does not overwrite `output_display`. Tests in Task 1 and Task 3.
- Several fullscreen windows at once on macOS. No test can see it. Hand check in Task 6.

## File Structure

| File | Change |
|---|---|
| `crates/sda-core/src/library.rs` | `ScreenRef`, `OutputPreset`, two `Config` keys |
| `crates/sda-core/src/i18n.rs` | four strings |
| `crates/sda-app/src/displays.rs` | `Display.name`, `screen_ref`, `resolve` |
| `crates/sda-app/src/state/projector.rs` | window list, `outputs`, `retarget`, `Target` |
| `crates/sda-app/src/app.rs` | `projectors` field, `title`, `view`, two messages |
| `crates/sda-app/src/msg.rs` | `Msg::ProjectorPreset` |
| `crates/sda-app/src/msg/settings.rs` | four `SettingsMsg` variants |
| `crates/sda-app/src/state/settings.rs` | preset edits |
| `crates/sda-app/src/state/videos.rs` | `projector_size` |
| `crates/sda-app/src/view/projector.rs` | `show` takes the window id |
| `crates/sda-app/src/view/live_strip.rs` | pick list of targets |
| `crates/sda-app/src/view/settings.rs` | Presets group |

---

### Task 1: Presets in the config

**Files:**
- Modify: `crates/sda-core/src/library.rs` near line 55 and its `Default` impl near line 95
- Test: the `tests` module of the same file

**Interfaces:**
- Produces:
  - `pub struct ScreenRef { pub name: String, pub rect: (i32, i32, u32, u32) }`. The rect is x, y, width, height in logical points.
  - `pub struct OutputPreset { pub name: String, pub screens: Vec<ScreenRef> }`
  - `Config.output_presets: Vec<OutputPreset>` with `#[serde(default)]`
  - `Config.output_preset: Option<usize>` with `#[serde(default)]`. It is an index into `output_presets`.
  - Both structs derive `Debug, Clone, Serialize, Deserialize, PartialEq`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn config_persists_output_presets() {
    let cfg = Config {
        output_presets: vec![OutputPreset {
            name: "Both walls".into(),
            screens: vec![
                ScreenRef { name: "BenQ".into(), rect: (1440, 0, 1920, 1080) },
                ScreenRef { name: "BenQ".into(), rect: (-1920, -40, 1920, 1080) },
            ],
        }],
        output_preset: Some(0),
        output_display: Some(1),
        ..Config::default()
    };
    let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
    assert_eq!(back, cfg);
}

#[test]
fn config_without_output_presets_loads_empty() {
    let back = Config::from_toml("libraries = []\noutput_display = 1\n").unwrap();
    assert!(back.output_presets.is_empty());
    assert_eq!(back.output_preset, None);
    assert_eq!(back.output_display, Some(1));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p sda-core -- output_presets`
Expected: a compile error that names `output_presets`.

- [ ] **Step 3: Add the two structs and the two `Config` keys**

Put the keys right after `output_display`. Defaults are an empty list and `None`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sda-core`
Expected: all pass.

- [ ] **Step 5: Commit**

`git commit -am "feat: output presets in the config"`

---

### Task 2: A display has a name and a saved screen finds it

**Files:**
- Modify: `crates/sda-app/src/displays.rs`
- Modify: every `Display { .. }` literal. They are in `app.rs` line 221, `view/screen_picker.rs` line 195, `tests/projector_test.rs` line 8 and 15, `tests/views_test.rs` line 262.

**Interfaces:**
- Consumes: `sda_core::library::ScreenRef` from Task 1.
- Produces:
  - `Display.name: String`. `list` fills it with `friendly_name`, or with `name` when that is empty.
  - `Display::screen_ref(&self) -> ScreenRef`
  - `pub fn resolve(refs: &[ScreenRef], displays: &[Display]) -> Vec<Option<usize>>`. One entry per ref in the same order. `Some` holds a `Display.index`.

- [ ] **Step 1: Write the failing tests in the `tests` module of `displays.rs`**

```rust
fn d(i: usize, name: &str, rect: (i32, i32, u32, u32)) -> Display {
    Display { index: i, name: name.into(), label: String::new(), rect, scale: 1.0, is_primary: i == 0 }
}
fn r(name: &str, rect: (i32, i32, u32, u32)) -> ScreenRef {
    ScreenRef { name: name.into(), rect }
}
const A: (i32, i32, u32, u32) = (1440, 0, 1920, 1080);
const B: (i32, i32, u32, u32) = (3360, 0, 1920, 1080);

#[test]
fn resolve_finds_a_screen_that_moved() {
    let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
    let saved_on_the_left = [r("BenQ", (-1920, 0, 1920, 1080))];
    assert_eq!(resolve(&saved_on_the_left, &displays), vec![Some(1)]);
}

#[test]
fn resolve_tells_two_equal_screens_apart_by_position() {
    let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A), d(2, "BenQ", B)];
    assert_eq!(resolve(&[r("BenQ", B)], &displays), vec![Some(2)]);
    assert_eq!(resolve(&[r("BenQ", B), r("BenQ", A)], &displays), vec![Some(2), Some(1)]);
}

#[test]
fn resolve_gives_one_display_to_one_ref_and_marks_the_missing() {
    let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
    let refs = [r("BenQ", B), r("BenQ", A), r("Epson", (0, 0, 1280, 800))];
    assert_eq!(resolve(&refs, &displays), vec![None, Some(1), None]);
}

#[test]
fn resolve_ignores_a_same_name_with_another_size() {
    let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", (1440, 0, 1280, 720))];
    assert_eq!(resolve(&[r("BenQ", A)], &displays), vec![None]);
}

#[test]
fn screen_ref_round_trips_through_resolve() {
    let displays = [d(0, "Built in", (0, 0, 1440, 900)), d(1, "BenQ", A)];
    assert_eq!(resolve(&[displays[1].screen_ref()], &displays), vec![Some(1)]);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p sda-app --lib -- resolve`
Expected: a compile error that names `resolve` or `name`.

- [ ] **Step 3: Add `name`, `screen_ref` and `resolve`**

`resolve` runs two passes over the refs. Pass one claims a free display with the same name and the same rect. Pass two runs over the refs still empty and claims the first free display in list order with the same name and the same width and height. The third test fails when the passes are merged into one.

Give every `Display` literal a `name`. Use `"Built in"` in `App::for_test`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sda-app`
Expected: all pass.

- [ ] **Step 5: Commit**

`git commit -am "feat: displays carry a name and saved screens resolve to them"`

---

### Task 3: Many projector windows

**Files:**
- Modify: `crates/sda-app/src/state/projector.rs`
- Modify: `crates/sda-app/src/app.rs` lines 84, 126, 233 to 249, 446 to 447
- Modify: `crates/sda-app/src/msg.rs` line 137
- Modify: `crates/sda-app/src/view/projector.rs`
- Modify: `crates/sda-app/src/state/videos.rs` line 158
- Modify: `crates/sda-app/src/view/live_strip.rs` lines 140 to 152. Only the `app.projector.is_some()` reads.
- Test: `crates/sda-app/tests/projector_test.rs`

**Interfaces:**
- Consumes: `displays::resolve`, `Display::screen_ref`, `Config.output_presets`, `Config.output_preset`.
- Produces:
  - `App.projectors: Vec<(window::Id, usize)>` replaces `App.projector`. The `usize` is a `Display.index`. `App.projector_display` stays as the single display choice.
  - `projector::outputs(app: &App) -> Vec<usize>`. The connected screens of the active preset in the order of its refs. When that is empty it is `projector_display` alone when that index exists. Else empty.
  - `projector::retarget(app: &mut App) -> Task<Msg>`. Does nothing when no window is open. Else closes each window whose display is not in `outputs` and opens one for each output with no window.
  - `projector::choose_preset(app: &mut App, index: usize) -> Task<Msg>`. Sets `cfg.output_preset` to `Some(index)`, saves and retargets.
  - `projector::display_of(app: &App, id: window::Id) -> Option<&Display>`
  - `Msg::ProjectorPreset(usize)`
  - `view::projector::show(app: &App, id: window::Id)`

- [ ] **Step 1: Update the old tests and write the new ones**

In the old tests `app.projector.is_none()` becomes `app.projectors.is_empty()` and `app.projector.expect(..)` becomes `app.projectors[0].0`. Give display 2 of `two_displays` the name `BenQ`.

Add these helpers and tests. Import `sda_core::library::{OutputPreset, ScreenRef}`.

```rust
fn three_displays() -> Vec<Display> {
    let mut d = two_displays();
    d.push(Display {
        index: 2,
        name: "BenQ".into(),
        label: "Display 3 · 1920x1080".into(),
        rect: (3360, 0, 1920, 1080),
        scale: 1.0,
        is_primary: false,
    });
    d
}

/// Three displays and an active preset Both with displays 2 and 3.
fn preset_app() -> App {
    let mut app = App::for_test();
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(three_displays()));
    app.core.cfg.output_presets = vec![OutputPreset {
        name: "Both".into(),
        screens: vec![app.displays[1].screen_ref(), app.displays[2].screen_ref()],
    }];
    app.core.cfg.output_preset = Some(0);
    app
}

fn shown_on(app: &App) -> Vec<usize> {
    app.projectors.iter().map(|(_, d)| *d).collect()
}

fn epson() -> ScreenRef {
    ScreenRef { name: "Epson".into(), rect: (0, 0, 1280, 800) }
}

#[test]
fn a_preset_opens_one_window_per_screen() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1, 2]);
    assert_ne!(app.projectors[0].0, app.projectors[1].0);
    for (id, _) in &app.projectors {
        assert_eq!(app.title(*id), "Lumen Projector");
    }
    assert_eq!(app.core.cfg.output_display, Some(1), "the single choice is kept");
}

#[test]
fn a_window_the_os_closed_leaves_the_others_open() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let first = app.projectors[0].0;
    let _ = app.update(Msg::ProjectorClosed(first));
    assert_eq!(shown_on(&app), vec![2]);
    let _ = app.update(Msg::ProjectorToggle);
    assert!(app.projectors.is_empty(), "toggle closes what is left");
}

#[test]
fn a_new_pick_while_live_keeps_the_window_both_picks_share() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let keep = app.projectors[0];
    let _ = app.update(Msg::ProjectorDisplay(1));
    assert_eq!(app.projectors, vec![keep]);
    assert_eq!(app.core.cfg.output_preset, None);
    let _ = app.update(Msg::ProjectorPreset(0));
    assert_eq!(shown_on(&app), vec![1, 2]);
    assert!(app.projectors.contains(&keep), "display 2 never closed");
}

#[test]
fn a_pick_while_off_opens_nothing() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorDisplay(2));
    let _ = app.update(Msg::ProjectorPreset(0));
    assert!(app.projectors.is_empty());
}

#[test]
fn a_preset_skips_missing_screens_and_falls_back_when_all_are_missing() {
    let mut app = preset_app();
    app.core.cfg.output_presets[0].screens.push(epson());
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1, 2]);
    let _ = app.update(Msg::ProjectorToggle);

    app.core.cfg.output_presets[0].screens = vec![epson()];
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1], "the single display choice");
    assert_eq!(app.core.cfg.output_preset, Some(0), "the preset stays saved");
}

#[test]
fn stop_closes_every_window() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let _ = app.update(Msg::LiveStop);
    assert!(app.projectors.is_empty());
}

#[test]
fn video_size_is_the_largest_output() {
    let mut app = preset_app();
    app.displays[2].rect = (3360, 0, 3840, 2160);
    app.core.cfg.output_presets[0].screens[1] = app.displays[2].screen_ref();
    assert_eq!(sda_app::state::videos::projector_size(&app), (3840, 2160));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p sda-app --test projector_test`
Expected: a compile error that names `projectors`.

- [ ] **Step 3: Turn the window into a list in `state/projector.rs`**

- `open` pushes `(id, display.index)` and no longer writes the config.
- `close` closes every window and empties the list.
- `toggle` closes when any window is open. Else it saves `cfg.output_display` when it differs from `projector_display`, then opens one window per entry of `outputs`. With no output it refreshes the display list as today. The refresh with fewer than two displays stays.
- `choose_display` sets `projector_display` and `cfg.output_display`, sets `cfg.output_preset` to `None`, saves and returns `retarget`.
- `closed` drops the entry with that id.
- Add `outputs`, `retarget`, `choose_preset` and `display_of` as in Interfaces.

- [ ] **Step 4: Wire the rest**

- `app.rs`: the field and its init. `title` and `view` ask whether the id is in `projectors`. `view` calls `view::projector::show(self, id)`. `Msg::ProjectorPreset(i)` returns `projector::choose_preset(self, i)`.
- `view/projector.rs`: `show` takes the size from `display_of(app, id)` and falls back to 1920 by 1080. The scene key is `key(("projector", index))` so two windows never share a prepared scene.
- `state/videos.rs`: `projector_size` returns the pixel size of the output with the most pixels, or 1920 by 1080 with no output.
- `view/live_strip.rs`: the three `app.projector.is_some()` reads become `!app.projectors.is_empty()`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app` then `cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass and no warning.

- [ ] **Step 6: Commit**

`git commit -am "feat: the projector opens on every screen of the active preset"`

---

### Task 4: The Live strip picks a display or a preset

**Files:**
- Modify: `crates/sda-app/src/state/projector.rs`
- Modify: `crates/sda-app/src/view/live_strip.rs` lines 130 to 138
- Test: `crates/sda-app/tests/projector_test.rs`

**Interfaces:**
- Consumes: `outputs`, `displays::resolve`, `Msg::ProjectorPreset`.
- Produces in `state/projector.rs`:
  - `pub enum Target { Screen(usize, String), Preset(usize, String) }` with `Debug, Clone, PartialEq`. The `usize` is the display index or the preset index. The `String` is the label and `Display` prints it.
  - `pub fn targets(app: &App) -> Vec<Target>`. Every display with its `label`. Then every preset with at least one connected screen. A preset label is the name, then ` · `, then found, `/` and total, such as `Both · 2/2`.
  - `pub fn active_target(app: &App) -> Option<Target>`. The active preset when it has a connected screen. Else the single display choice. The value equals an entry of `targets`.

- [ ] **Step 1: Write the failing tests**

Import `sda_app::state::projector::{self, Target}`.

```rust
#[test]
fn the_pick_list_holds_every_display_then_the_presets_that_can_show() {
    let mut app = preset_app();
    let half = vec![app.displays[2].screen_ref(), epson()];
    app.core.cfg.output_presets.push(OutputPreset { name: "Gone".into(), screens: vec![epson()] });
    app.core.cfg.output_presets.push(OutputPreset { name: "Half".into(), screens: half });
    let t = projector::targets(&app);
    assert_eq!(t.len(), 5);
    assert_eq!(t[2], Target::Screen(2, "Display 3 · 1920x1080".into()));
    assert_eq!(t[3], Target::Preset(0, "Both · 2/2".into()));
    assert_eq!(t[4], Target::Preset(2, "Half · 1/2".into()));
    assert_eq!(t[4].to_string(), "Half · 1/2");
}

#[test]
fn the_selected_pick_is_the_preset_or_the_display_it_fell_back_to() {
    let mut app = preset_app();
    let active = projector::active_target(&app).unwrap();
    assert_eq!(active, Target::Preset(0, "Both · 2/2".into()));
    assert!(projector::targets(&app).contains(&active));

    app.core.cfg.output_presets[0].screens = vec![epson()];
    assert!(matches!(projector::active_target(&app), Some(Target::Screen(1, _))));
    app.core.cfg.output_preset = None;
    assert!(matches!(projector::active_target(&app), Some(Target::Screen(1, _))));
}

#[test]
fn two_displays_and_no_preset_list_two_displays() {
    let app = app();
    assert_eq!(projector::targets(&app).len(), 2);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p sda-app --test projector_test`
Expected: a compile error that names `Target`.

- [ ] **Step 3: Add `Target`, `targets` and `active_target`**

- [ ] **Step 4: Feed the pick list in `live_strip.rs`**

The pick list takes `projector::targets(app)` and `projector::active_target(app)`. A `Screen(i, _)` sends `Msg::ProjectorDisplay(i)` and a `Preset(i, _)` sends `Msg::ProjectorPreset(i)`. Placeholder, style, size and width stay.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app` then clippy.
Expected: all pass.

- [ ] **Step 6: Commit**

`git commit -am "feat: the live strip picks a display or a preset"`

---

### Task 5: Presets in Settings

**Files:**
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-app/src/msg/settings.rs` line 58
- Modify: `crates/sda-app/src/state/settings.rs` line 102
- Modify: `crates/sda-app/src/view/settings.rs` in `display` at line 296
- Test: `crates/sda-app/tests/settings_test.rs`

**Interfaces:**
- Consumes: `projector::retarget`, `displays::resolve`, `Display::screen_ref`.
- Produces:
  - `SettingsMsg::PresetAdd`
  - `SettingsMsg::PresetName(usize, String)`. Preset index and new name.
  - `SettingsMsg::PresetScreen(usize, usize)`. Preset index and display index. It toggles the display.
  - `SettingsMsg::PresetRemove(usize)`
  - `pub fn preset_screen_id(preset: usize, display: usize) -> String` in `view/settings.rs`. It gives `preset-{preset}-screen-{display}`.
  - Strings:

| Key | En | It | Ro |
|---|---|---|---|
| `presets` | Presets | Preset | Presetări |
| `preset_new` | New preset | Nuovo preset | Presetare nouă |
| `presets_hint` | A preset projects to several screens at once. Pick it next to the Projector button. | Un preset proietta su più schermi insieme. Sceglilo accanto al pulsante Proiettore. | O presetare proiectează pe mai multe ecrane odată. Alege-o lângă butonul Proiector. |
| `preset_missing` | Some screens of this preset are not connected. | Alcuni schermi di questo preset non sono collegati. | Unele ecrane ale acestei presetări nu sunt conectate. |

- [ ] **Step 1: Write the failing tests**

Copy `two_displays`, `three_displays` and `shown_on` from `projector_test.rs` into this file. Import `iced::widget::Id`, `iced_test::selector`, `sda_app::view::settings::preset_screen_id` and `sda_core::library::OutputPreset`.

```rust
fn display_app() -> App {
    let mut app = settings_app(Section::Display);
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(three_displays()));
    app
}

fn s(m: SettingsMsg) -> Msg {
    Msg::Settings(m)
}

#[test]
fn the_presets_group_hides_until_a_third_display_or_a_preset() {
    let mut app = settings_app(Section::Display);
    let _ = app.update(Msg::DisplaysListed(two_displays()));
    let new = app.core.strings.preset_new.clone();
    assert!(Simulator::new(app.view_operator()).find(&*new).is_err());

    let _ = app.update(Msg::DisplaysListed(three_displays()));
    assert!(Simulator::new(app.view_operator()).find(&*new).is_ok());

    let _ = app.update(s(SettingsMsg::PresetAdd));
    let _ = app.update(Msg::DisplaysListed(two_displays()));
    assert!(Simulator::new(app.view_operator()).find(&*new).is_ok());
}

#[test]
fn preset_edits_reach_the_config() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    assert_eq!(app.core.cfg.output_presets[0].name, app.core.strings.preset_new);
    assert!(app.core.cfg.output_presets[0].screens.is_empty());

    let _ = app.update(s(SettingsMsg::PresetName(0, "Both".into())));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 2)));
    let p = &app.core.cfg.output_presets[0];
    assert_eq!(p.name, "Both");
    assert_eq!(p.screens, vec![app.displays[1].screen_ref(), app.displays[2].screen_ref()]);

    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(app.core.cfg.output_presets[0].screens, vec![app.displays[2].screen_ref()]);
}

#[test]
fn a_toggle_keeps_a_missing_screen_of_the_preset() {
    let mut app = display_app();
    let gone = sda_core::library::ScreenRef { name: "Epson".into(), rect: (0, 0, 1280, 800) };
    app.core.cfg.output_presets = vec![OutputPreset { name: "Hall".into(), screens: vec![gone.clone()] }];
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(app.core.cfg.output_presets[0].screens, vec![gone]);
    let missing = app.core.strings.preset_missing.clone();
    assert!(Simulator::new(app.view_operator()).find(&*missing).is_ok());
}

#[test]
fn a_removed_preset_keeps_the_active_index_on_the_same_preset() {
    let mut app = display_app();
    for name in ["A", "B", "C"] {
        app.core.cfg.output_presets.push(OutputPreset { name: name.into(), screens: vec![] });
    }
    app.core.cfg.output_preset = Some(2);
    let _ = app.update(s(SettingsMsg::PresetRemove(0)));
    assert_eq!(app.core.cfg.output_preset, Some(1));
    assert_eq!(app.core.cfg.output_presets[1].name, "C");
    let _ = app.update(s(SettingsMsg::PresetRemove(1)));
    assert_eq!(app.core.cfg.output_preset, None);
    let _ = app.update(s(SettingsMsg::PresetRemove(7)));
    assert_eq!(app.core.cfg.output_presets.len(), 1, "a stale index does nothing");
}

#[test]
fn an_edit_of_the_live_preset_moves_the_windows() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(Msg::ProjectorPreset(0));
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1]);
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 2)));
    assert_eq!(shown_on(&app), vec![1, 2]);
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(shown_on(&app), vec![2]);
}

#[test]
fn a_click_on_a_screen_button_toggles_that_display() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        ui.click(selector::id(Id::from(preset_screen_id(0, 2)))).expect("screen button");
        ui.into_messages().collect()
    };
    drain(&mut app, &msgs);
    assert_eq!(app.core.cfg.output_presets[0].screens, vec![app.displays[2].screen_ref()]);
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p sda-app --test settings_test`
Expected: a compile error that names `PresetAdd`.

- [ ] **Step 3: Add the four strings in all three languages and in the list near line 518**

- [ ] **Step 4: Handle the four messages in `state/settings.rs`**

Each one saves the config and returns `projector::retarget(app)`. An index out of range does nothing.

- `PresetAdd` pushes a preset named `strings.preset_new` with no screens.
- `PresetScreen(p, d)` resolves the refs of preset `p`. When a ref resolves to `d` that ref is removed. Else `displays[d].screen_ref()` is pushed. Refs that are missing are never touched.
- `PresetRemove(p)` removes the preset. `cfg.output_preset` becomes `None` when it was `p` and drops by one when it was above `p`.

- [ ] **Step 5: Draw the group in `view/settings.rs`**

`display` returns a second `group` when `app.displays.len() >= 3` or a preset exists. The group holds the heading `presets`, the hint `presets_hint`, one row per preset and a `ghost` button `preset_new`.

A row holds a `text_input` for the name, one button per connected display labeled `index + 1` and a remove button with `Icon::X`. Wrap each display button in a `container` with the id `preset_screen_id(p, d)` the way `theme_form.rs` line 222 does. A display that resolves into the preset uses `ui_theme::accent_button`. The others use `ui_theme::ghost_button`. A row with a missing ref gets the hint `preset_missing` under it.

- [ ] **Step 6: Run the tests**

Run: `cargo test --workspace` then clippy.
Expected: all pass.

- [ ] **Step 7: Commit**

`git commit -am "feat: presets of screens in the display settings"`

---

### Task 6: Docs and the check on real hardware

**Files:**
- Modify: `CLAUDE.md`. The Live strip bullet, the projector bullet, the `Config` key list and the app tests paragraph.
- Modify: `CHANGELOG.md`. One line under the next version.
- Modify: `README.md` when it names the display pick list.

- [ ] **Step 1: Update the docs**

- [ ] **Step 2: Run everything**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 3: Check against the real config of this Mac**

Run: `cargo run -p sda-app`
Expected: the app starts with the config in the OS config dir. The saved display is still picked. The config file gains no preset keys until a preset is made.

- [ ] **Step 4: Check by hand with the screens at hand**

With two displays add this to the config file to get a preset without a third screen. Use the names and rects that the log prints for the displays, or make the preset in Settings when three displays are connected.

```toml
output_preset = 0

[[output_presets]]
name = "Both"

[[output_presets.screens]]
name = "<name of display 1>"
rect = [0, 0, 1440, 900]

[[output_presets.screens]]
name = "<name of display 2>"
rect = [1440, 0, 1920, 1080]
```

Check each line and write down what failed.

1. Projector on fills both screens. Next and Prev move both.
2. A video slide plays on both with one sound.
3. A pick of one display while live closes only the other window.
4. Stop closes both.
5. Unplug one screen while live. The other keeps the slide.
6. On macOS repeat line 1 with Displays have separate Spaces off.

- [ ] **Step 5: Commit**

`git commit -am "docs: multi display projection"`
