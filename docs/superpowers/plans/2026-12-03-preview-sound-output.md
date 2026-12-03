# Preview Sound Output Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** The operator hears a Media video on a device of his own before it goes live, and picks the room device in Settings.

**Architecture:** Every `sda_media::Player` carries an `Output`, a device id plus a rule for a missing device. A `Sink` opens that device and can reopen on another one while it keeps its queue and its clock. One app function runs after every `App::update` and puts each open player on the output it belongs to. No play path gets its own routing line.

**Tech Stack:** Rust 2024, Iced 0.14.2, rodio 0.23 with `default-features = false, features = ["playback"]`, cpal 0.18.2 through `rodio::cpal`, ffmpeg CLI.

**Spec:** `docs/superpowers/specs/2026-12-03-preview-sound-output-design.md`. Read it first. This plan argues from it.

## Global Constraints

* No new dependency. Do not turn on the `experimental` feature of rodio.
* Tests never open a device. `LUMEN_NO_AUDIO` keeps its meaning. Media tests and app tests that build a `Player` are unix only and hold the env lock of their file.
* Each test must fail when the behavior is missing. A test never restates the code under test.
* The binary must still pass `crates/sda-app/tests/link_test.rs`.
* A saved output matches a connected device by its id alone. Never by name.
* A preview output whose device is gone is silent. It never falls back to the room device.
* A machine with one output behaves as today.
* Every new UI string exists in En, It and Ro.
* Work on a new branch `feat/preview-sound-output` cut from `main`. The spec and this plan are untracked. They go into the first commit of the branch.
* Test commands: `cargo test -p sda-media -- --test-threads=1`, `cargo test -p sda-core`, `cargo test -p sda-app`. Lint: `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

Failure modes the spec implies and that are most likely to bite. Each has its test in the task named.

1. A saved id that cannot be parsed on this system, such as a `wasapi:` id read on macOS. The preview must be silent and the room must play on the default. Task 1.
2. Plugging in headphones makes them the system default on many machines. With the room on System default the live sound would then follow into the headphones. The Media tab must show the warning, and the hint of the room picker tells the operator to pick a device. Tasks 3 and 4.
3. The preview output is set back to Same as room while the preview and the music both play. The one sound rule must apply again. Task 4.
4. The room output is picked while the previewed video is live. The shared player must go to the new room device and not to the preview device. Task 5.
5. No output device at all, so the device list is empty. Both pickers must draw and a saved device must stay saved. Task 5.

## File Structure

| File | Change | Job |
|---|---|---|
| `crates/sda-media/examples/outputs_spike.rs` | create, delete at the end of Task 0 | throwaway spike |
| `crates/sda-media/src/audio.rs` | modify | `Output`, `Missing`, `Target`, `Device`, `resolve`, `outputs`, `Sink::open`, `Sink::reopen`, `Sink::lost` |
| `crates/sda-media/src/player.rs` | modify | `Player::open_on`, `output`, `set_output`, the lost device check in `tick` |
| `crates/sda-media/src/lib.rs` | modify | export `Output`, `Missing`, `Device` |
| `crates/sda-core/src/library.rs` | modify | `SavedOutput`, three `Config` fields |
| `crates/sda-core/src/i18n.rs` | modify | nine strings |
| `crates/sda-app/src/state/sound.rs` | create | the output list, `room_output`, `preview_output`, `preview_in_room`, `route` |
| `crates/sda-app/src/state/videos.rs` | modify | `one_sound`, the music toggle, the volume message, the preview pick |
| `crates/sda-app/src/state/settings.rs`, `msg/settings.rs`, `msg/videos.rs`, `msg.rs`, `app.rs`, `workers.rs` | modify | messages and wiring |
| `crates/sda-app/src/view/settings.rs`, `view/videos.rs` | modify | the Sound section, the transport picker, the warning |
| `crates/sda-app/tests/sound_test.rs` | create | every app test of this plan |
| `CLAUDE.md`, `CHANGELOG.md`, `README.md` | modify | docs |

---

### Task 0: Spike on real devices

A throwaway. No tests. Its only product is a Spike results section at the end of the spec.

**Files:**
* Create then delete: `crates/sda-media/examples/outputs_spike.rs`
* Modify: `docs/superpowers/specs/2026-12-03-preview-sound-output-design.md`

- [ ] **Step 1: Write the spike.** It prints every output of `rodio::cpal::default_host()` as id string, name and default flag. Then it plays a 440 Hz tone on the default device through a queue backed source like `Pcm`, waits two seconds, moves the tone to the second listed device by dropping the stream and attaching a new source to the same queue, and prints the time the move took. It sets `with_error_callback` and prints every error with its kind. It then plays for 30 seconds.

- [ ] **Step 2: Run it.** `cargo run -p sda-media --example outputs_spike`. Ask the owner to listen for a click at the move and to pull the second device during the 30 seconds.

- [ ] **Step 3: Write the results into the spec** under a new heading `## Spike results`: the id and name of each device as printed, the move time, click or no click, and the exact error kind a pulled device gave.

- [ ] **Step 4: Gate.** Stop and report to the owner when the move took more than 500 ms, or when the pulled device gave no error. Both change Task 2.

- [ ] **Step 5: Delete the example and commit.**

Add only these two files. Other untracked docs in the folder belong to other work.

```bash
rm crates/sda-media/examples/outputs_spike.rs
git add docs/superpowers/specs/2026-12-03-preview-sound-output-design.md docs/superpowers/plans/2026-12-03-preview-sound-output.md
git commit -m "docs: preview sound output design, plan and spike results"
```

---

### Task 1: Outputs in the sink

**Files:**
* Modify: `crates/sda-media/src/audio.rs`, `crates/sda-media/src/lib.rs`
* Test: the `tests` module of `crates/sda-media/src/audio.rs`

**Interfaces:**
* Produces:

```rust
/// What a missing device does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Missing { #[default] Default, Silent }

/// Where a player sends its sound. `device` is a cpal id string, `None` is the system default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output { pub device: Option<String>, pub missing: Missing }
impl Output {
    pub fn room(device: Option<String>) -> Output;   // missing: Default
    pub fn preview(device: String) -> Output;        // missing: Silent
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target { Default, Device(String) }

/// The device to open for `want`, or `None` for silence.
pub fn resolve(want: &Output, connected: &[String]) -> Option<Target>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device { pub id: String, pub name: String, pub default: bool }

/// Every output device. Empty under `LUMEN_NO_AUDIO` and on any error.
pub fn outputs() -> Vec<Device>;

impl Sink {
    pub fn open(start: Duration, out: &Output) -> Option<Sink>;
    /// Move to `out`. Keeps the queue and the clock. False when no device opened, the old stream is then gone.
    pub fn reopen(&mut self, out: &Output) -> bool;
    /// True once the stream reported an error.
    pub fn lost(&self) -> bool;
}
```

* `lib.rs` adds `pub use audio::{Device, Missing, Output};`.

- [ ] **Step 1: Write the failing tests** in `audio.rs`.

```rust
fn ids(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

#[test]
fn a_missing_room_device_plays_on_the_default() {
    let want = Output::room(Some("coreaudio:usb".into()));
    assert_eq!(resolve(&want, &ids(&["coreaudio:built-in"])), Some(Target::Default));
}

#[test]
fn a_missing_preview_device_is_silent_and_never_the_default() {
    let want = Output::preview("coreaudio:phones".into());
    assert_eq!(resolve(&want, &ids(&["coreaudio:built-in"])), None);
    assert_eq!(resolve(&want, &[]), None);
}

#[test]
fn a_connected_device_is_itself() {
    let c = ids(&["coreaudio:built-in", "coreaudio:phones"]);
    let phones = Target::Device("coreaudio:phones".into());
    assert_eq!(resolve(&Output::preview("coreaudio:phones".into()), &c), Some(phones.clone()));
    assert_eq!(resolve(&Output::room(Some("coreaudio:phones".into())), &c), Some(phones));
    assert_eq!(resolve(&Output::room(None), &c), Some(Target::Default));
}

#[test]
fn an_id_of_another_system_counts_as_missing() {
    let c = ids(&["coreaudio:built-in"]);
    assert_eq!(resolve(&Output::preview("wasapi:{0.0.0}".into()), &c), None);
    assert_eq!(resolve(&Output::room(Some("not an id".into())), &c), Some(Target::Default));
}

#[test]
fn no_device_is_listed_without_audio() {
    // SAFETY: no other test of this module reads this variable.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    assert!(outputs().is_empty());
    assert!(Sink::open(Duration::ZERO, &Output::default()).is_none());
}
```

- [ ] **Step 2: Run them.** `cargo test -p sda-media --lib audio -- --test-threads=1`. Expected: a compile error, `Output` not found.

- [ ] **Step 3: Implement the types, `resolve` and `outputs`.** `outputs` uses `rodio::cpal::default_host()` with `rodio::cpal::traits::HostTrait`, `output_devices`, `DeviceTrait::id` turned to a string, `description` for the name, and compares each id with the id of `default_output_device` for the flag. A device whose id or name fails is skipped.

- [ ] **Step 4: Change `Sink::open` and add `reopen` and `lost`.** `open` lists the connected ids, calls `resolve` and opens the target at that moment. `Target::Default` keeps `DeviceSinkBuilder::open_default_sink`. `Target::Device` parses the id with `DeviceId::from_str`, finds it with `device_by_id` and opens it with `DeviceSinkBuilder::from_device`. Both set `with_error_callback` to store true in an `Arc<AtomicBool>` that `lost` reads. `reopen` drops the old stream and the old rodio player first, then opens the new device and appends a new `Pcm` on the same `queue` and `clock`, and carries the volume over. Fix the caller in `player.rs` with `&Output::default()` for now.

- [ ] **Step 5: Run the tests.** `cargo test -p sda-media -- --test-threads=1`. Expected: all pass.

- [ ] **Step 6: Commit.** `git commit -am "feat: a sink opens a chosen output device"`

---

### Task 2: A player that moves between outputs

**Files:**
* Modify: `crates/sda-media/src/player.rs`
* Test: `crates/sda-media/tests/player_test.rs`

**Interfaces:**
* Consumes: `Output`, `Sink::open`, `Sink::reopen`, `Sink::lost` from Task 1.
* Produces:

```rust
impl Player {
    /// `open` stays and calls this with `Output::default()`.
    pub fn open_on(ffmpeg: &Path, file: &Path, max: (u32, u32), out: Output) -> anyhow::Result<Player>;
    /// The output this player wants. Set even when no device opens.
    pub fn output(&self) -> Output;
    /// Move to `out`. Nothing happens when it is the wanted output already.
    pub fn set_output(&self, out: Output);
}
```

- [ ] **Step 1: Write the failing tests** in `player_test.rs`. Use `env_lock` and `fake_ffmpeg` of that file. Keep `FAKE_FRAMES` at 60 for the whole body, because a move with no device restarts the segment.

```rust
#[test]
fn a_player_keeps_its_output_across_a_seek() {
    // opens clip.mp4 with Player::open_on(.., Output::preview("test:cue".into()))
    assert_eq!(p.output(), Output::preview("test:cue".into()));
    p.seek(Duration::from_secs(1));
    assert_eq!(p.output(), Output::preview("test:cue".into()));
}

#[test]
fn open_wants_the_system_default() {
    assert_eq!(open_player().output(), Output::default());
}

#[test]
fn a_move_keeps_the_position_and_the_play_state() {
    // open_on with the preview output, seek to 2 s while paused
    p.set_output(Output::room(None));
    assert_eq!(p.output(), Output::room(None));
    assert_eq!(p.position(), Duration::from_secs(2));
    assert_eq!(p.state(), State::Paused);
    p.play();
    p.set_output(Output::preview("test:cue".into()));
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() >= Duration::from_secs(2));
}
```

- [ ] **Step 2: Run them.** `cargo test -p sda-media --test player_test -- --test-threads=1`. Expected: a compile error, `open_on` not found.

- [ ] **Step 3: Implement.** `Inner` gains `output: Output`. `restart` passes it to `Sink::open`. `set_output` stores the output, then: with a sink in the segment it calls `Sink::reopen`, and when that returns false it calls `fall_back_to_wall_clock`. With no sink and a file that has audio it calls `restart` at `position()`. With no sink and no audio it only stores.

- [ ] **Step 4: Handle a lost device in `tick`.** Add a private `fn after_loss(&self, inner: &mut Inner)`. `tick` calls it when the sink of the segment reports `lost()`. It calls `Sink::reopen` with the wanted output, so the room lands on the default and the preview goes silent. On false it calls `fall_back_to_wall_clock`. In sound only mode a false also kills the feeder child and swaps the clock for a `WallClock` at the current time. No automated test covers this path, because it needs a device. The rule it applies is covered by the `resolve` tests of Task 1, and Step 7 of Task 5 checks the path by hand.

- [ ] **Step 5: Run the tests.** `cargo test -p sda-media -- --test-threads=1`. Expected: all pass.

- [ ] **Step 6: Commit.** `git commit -am "feat: a player moves between output devices"`

---

### Task 3: Config and strings

**Files:**
* Modify: `crates/sda-core/src/library.rs`, `crates/sda-core/src/i18n.rs`
* Test: `crates/sda-core/tests/library_test.rs`

**Interfaces:**
* Produces:

```rust
/// A chosen sound device. `name` is only shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedOutput { pub id: String, pub name: String }

// in Config, each with #[serde(default)] or the full_volume default
pub room_output: Option<SavedOutput>,
pub preview_output: Option<SavedOutput>,
pub preview_volume: f32, // default 1.0
```

* Strings, as field name then En, It, Ro:

| Field | En | It | Ro |
|---|---|---|---|
| `settings_sound` | Sound | Audio | Sunet |
| `room_output` | Room output | Uscita sala | Ieșire sală |
| `room_output_hint` | The live video and the music play here. Pick a device when you use a preview output. | Il video in onda e la musica si sentono qui. Scegli un dispositivo quando usi un'uscita di anteprima. | Videoclipul live și muzica se aud aici. Alege un dispozitiv când folosești o ieșire de previzualizare. |
| `room_output_fallback` | Not connected. Playing on the system default. | Non collegato. Riproduzione sull'uscita predefinita. | Neconectat. Se redă pe ieșirea implicită. |
| `sound_system_default` | System default | Predefinita di sistema | Implicit sistem |
| `sound_not_connected` | not connected | non collegato | neconectat |
| `preview_output` | Preview output | Uscita anteprima | Ieșire previzualizare |
| `preview_same_as_room` | Same as room | Come la sala | La fel ca sala |
| `preview_room_warning` | The room hears this preview. | La sala sente questa anteprima. | Sala aude această previzualizare. |

- [ ] **Step 1: Write the failing tests** in `library_test.rs`, beside the `video_volume` test.

```rust
#[test]
fn sound_outputs_survive_a_save_and_a_load() {
    let cue = SavedOutput { id: "coreaudio:phones".into(), name: "Phones".into() };
    let room = SavedOutput { id: "coreaudio:usb".into(), name: "USB".into() };
    let c = Config { room_output: Some(room.clone()), preview_output: Some(cue.clone()),
                     preview_volume: 0.4, ..Config::default() };
    let back: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
    assert_eq!(back.room_output, Some(room));
    assert_eq!(back.preview_output, Some(cue));
    assert_eq!(back.preview_volume, 0.4);
}

#[test]
fn an_old_config_has_no_outputs_and_a_full_preview_volume() {
    // the same old file text the video_volume test loads
    assert_eq!(old.room_output, None);
    assert_eq!(old.preview_output, None);
    assert_eq!(old.preview_volume, 1.0);
}
```

- [ ] **Step 2: Run them.** `cargo test -p sda-core library`. Expected: a compile error, `SavedOutput` not found.

- [ ] **Step 3: Implement.** Add the type and the fields. Add the fields to `Default` and to every `Config` literal in `library.rs` and its tests. Add the nine strings to `Strings` and to all three languages and to the list that walks every string.

- [ ] **Step 4: Run the tests.** `cargo test -p sda-core`. Expected: all pass.

- [ ] **Step 5: Commit.** `git commit -am "feat: config and strings for the sound outputs"`

---

### Task 4: Routing in the app

**Files:**
* Create: `crates/sda-app/src/state/sound.rs`, `crates/sda-app/tests/sound_test.rs`
* Modify: `crates/sda-app/src/state/mod.rs` or the file that lists the state modules, `app.rs`, `msg.rs`, `workers.rs`, `state/videos.rs`

**Interfaces:**
* Consumes: `Player::open_on`, `output`, `set_output`, `Output`, `Device`, `outputs` from Tasks 1 and 2. `SavedOutput` and the config fields from Task 3.
* Produces:

```rust
// app.rs
pub outputs: Vec<sda_media::Device>,   // on App, empty at start
// msg.rs
Msg::ListOutputs,                      // a picker opened
Msg::OutputsListed(Vec<sda_media::Device>),
// msg/videos.rs
VideosMsg::PreviewVolume(f32),         // Volume stays the room volume

// state/sound.rs
/// A task that lists the devices and ends in `Msg::OutputsListed`.
pub fn list() -> Task<Msg>;
/// The saved room device with the fall back rule.
pub fn room_output(app: &App) -> Output;
/// The saved preview device with the silent rule. `room_output` when none is saved.
pub fn preview_output(app: &App) -> Output;
/// True when a preview device is saved and it is not the device the room plays on.
pub fn preview_separate(app: &App) -> bool;
/// True when the room hears the preview player: it is the live player, or `preview_separate` is false.
pub fn preview_in_room(app: &App) -> bool;
/// True when the transport slider sets the preview volume: the preview player is open, is not the live player and `preview_separate`.
pub fn preview_volume_active(app: &App) -> bool;
/// Put every open player on its output and its volume.
pub fn route(app: &mut App);
```

* The device the room plays on is the saved room id when `app.outputs` holds it, else the id of the entry whose `default` is true, else none.
* `route` rules. The live player and the music player want `room_output` and `videos.volume`. The preview player wants the same when it is the same `Arc` as the live player by `Arc::ptr_eq`. Otherwise it wants `preview_output` and, when `preview_separate`, `cfg.preview_volume`.

- [ ] **Step 1: Write the failing tests** in `sound_test.rs`. Start it with `#![cfg(unix)]`. Copy `lock`, `app`, `v`, `add` and `player` from `music_test.rs`. Add:

```rust
fn cue() -> SavedOutput { SavedOutput { id: "test:cue".into(), name: "Cue".into() } }
fn on_cue() -> Output { Output::preview("test:cue".into()) }
fn on_room() -> Output { Output::room(None) }
/// Rows song.mp3 and clip.mp4 and a.jpg. The preview device is saved. The
/// video row is selected and its preview player is open, opened on the room output.
fn cue_app() -> (App, Arc<Player>);
/// Like `player` but opened with `Player::open_on` on `out`.
fn player_on(name: &str, out: Output) -> Arc<Player>;
```

Tests and their assertions:

```rust
#[test] fn a_preview_player_lands_on_the_preview_output() {
    let (app, p) = cue_app();              // p was opened on the room output
    assert_eq!(p.output(), on_cue());
}
#[test] fn a_live_player_and_the_music_land_on_the_room_output() {
    // feed Msg::LiveVideoOpened and VideosMsg::MusicOpened with players from player_on(.., on_cue())
    assert_eq!(live.output(), on_room());
    assert_eq!(music.output(), on_room());
}
#[test] fn present_moves_the_player_to_the_room_and_stop_moves_it_back() {
    let (mut app, p) = cue_app();
    let _ = app.update(v(VideosMsg::Present));
    assert_eq!(p.output(), on_room());
    assert_eq!(p.state(), State::Playing);
    let _ = app.update(Msg::LiveStop);
    assert_eq!(p.output(), on_cue());
    assert_eq!(p.state(), State::Paused);
}
#[test] fn a_preview_on_its_own_output_keeps_the_music() {
    // music playing, then VideosMsg::Toggle on the preview
    assert_eq!(music.state(), State::Playing);
    assert_eq!(p.state(), State::Playing);
}
#[test] fn same_as_room_brings_the_one_sound_rule_back() {
    // both playing as above, then app.core.cfg.preview_output = None and any update
    assert_eq!(music.state(), State::Paused);
    assert_eq!(p.output(), on_room());
}
#[test] fn play_on_the_music_keeps_a_preview_on_its_own_output() {
    // preview playing, then VideosMsg::MusicToggle
    assert_eq!(p.state(), State::Playing);
    assert_eq!(music.state(), State::Playing);
}
#[test] fn the_preview_volume_touches_only_a_separate_preview() {
    assert!(sound::preview_volume_active(&app));
    let _ = app.update(v(VideosMsg::PreviewVolume(0.3)));
    assert_eq!(app.core.cfg.preview_volume, 0.3);
    assert_eq!(app.core.cfg.video_volume, 1.0);
    assert_eq!(p.volume(), 0.3);
    assert_eq!(music.volume(), 1.0);
    // the slider of the Live strip sends Volume
    let _ = app.update(v(VideosMsg::Volume(0.6)));
    assert_eq!(music.volume(), 0.6);
    assert_eq!(p.volume(), 0.3);
    let _ = app.update(v(VideosMsg::Present));
    assert!(!sound::preview_volume_active(&app));
    assert_eq!(p.volume(), 0.6);
}
#[test] fn the_room_volume_reaches_a_live_player_the_worker_opened() {
    // a.jpg selected so the preview player is not the live one, live player fed by Msg::LiveVideoOpened
    let _ = app.update(v(VideosMsg::Volume(0.2)));
    assert_eq!(live.volume(), 0.2);
    assert_eq!(app.core.cfg.video_volume, 0.2);
}
#[test] fn a_preview_device_that_is_the_room_device_is_not_separate() {
    app.outputs = vec![Device { id: "test:cue".into(), name: "Cue".into(), default: true }];
    assert!(!sound::preview_separate(&app));
    app.outputs[0].default = false;
    assert!(sound::preview_separate(&app));
}
```

- [ ] **Step 2: Run them.** `cargo test -p sda-app --test sound_test`. Expected: a compile error, `sound` not found.

- [ ] **Step 3: Implement `state/sound.rs`** with the signatures above. `list` runs `sda_media::audio::outputs` on a blocking thread like the workers do.

- [ ] **Step 4: Wire it.** `App::update` calls `sound::route(self)` before `videos::one_sound(self)`. `App::new` batches `sound::list()` beside `displays::list`. `Msg::ListOutputs` returns `sound::list()`. `Msg::OutputsListed` stores the list. `workers::open_player` takes an `Output` and calls `Player::open_on`. `open_video` passes `sound::preview_output`. `live_video` and `open_music` pass `sound::room_output`. Their callers compute the output before the task starts.

- [ ] **Step 5: Change the rules in `state/videos.rs`.** `one_sound` counts the preview player only when `sound::preview_in_room`. The loop of `MusicToggle` skips the preview player unless `sound::preview_in_room`. `VideosMsg::Volume` writes `videos.volume` and `cfg.video_volume` as today. `VideosMsg::PreviewVolume` writes `cfg.preview_volume`. Both save the config. Neither calls `set_volume` itself, `route` does. Remove the `set_volume` lines of `Opened`, `MusicOpened` and `Msg::LiveVideoOpened` for the same reason.

- [ ] **Step 6: Run the tests.** `cargo test -p sda-app`. Expected: all pass, the old `music_test.rs` and `videos_test.rs` too.

- [ ] **Step 7: Commit.** The two new files are untracked, so add the crate first.

```bash
git add crates/sda-app
git commit -m "feat: the preview plays on its own output until it goes live"
```

---

### Task 5: The pickers and the docs

**Files:**
* Modify: `crates/sda-app/src/msg/settings.rs`, `msg/videos.rs`, `state/settings.rs`, `state/videos.rs`, `view/settings.rs`, `view/videos.rs`, `CLAUDE.md`, `CHANGELOG.md`, `README.md`
* Test: `crates/sda-app/tests/sound_test.rs`

**Interfaces:**
* Consumes: everything of Task 4, the strings of Task 3.
* Produces:

```rust
// msg/settings.rs
Section::Sound                       // after Display, ALL has seven entries, label settings_sound
SettingsMsg::RoomOutput(Option<SavedOutput>)   // None is System default
// msg/videos.rs
VideosMsg::PreviewOutput(Option<SavedOutput>)  // None is Same as room
// view/settings.rs
pub const ROOM_OUTPUT_ID: &str = "room-output";
pub const ROOM_FALLBACK_ID: &str = "room-output-fallback";
// view/videos.rs
pub const PREVIEW_OUTPUT_ID: &str = "preview-output";
pub const PREVIEW_WARNING_ID: &str = "preview-room-warning";
```

* Both pickers are a `pick_list` wrapped in a container with the id above, styled like the display picker of `view/settings.rs`. Each sends `Msg::ListOutputs` through `on_open`.
* The entries are one first entry, `sound_system_default` or `preview_same_as_room`, then one entry per `app.outputs` by name. When the saved device is not in `app.outputs` one more entry is added with the saved name, a space and `sound_not_connected`, and it is the selected one.
* The room fall back note uses `room_output_fallback` and shows only when a room device is saved and not connected.
* The warning uses `preview_room_warning` and shows only when a preview device is saved and `sound::preview_separate` is false.
* The slider of the transport shows `cfg.preview_volume` and sends `VideosMsg::PreviewVolume` when `sound::preview_volume_active`. Otherwise it shows `videos.volume` and sends `VideosMsg::Volume` as today. The slider of the Live strip is not changed.

- [ ] **Step 1: Write the failing tests** in `sound_test.rs`.

```rust
#[test] fn a_room_pick_is_saved_and_reaches_the_live_player_and_the_music() {
    let usb = SavedOutput { id: "test:usb".into(), name: "USB".into() };
    let _ = app.update(Msg::Settings(SettingsMsg::RoomOutput(Some(usb.clone()))));
    assert_eq!(app.core.cfg.room_output, Some(usb));
    assert_eq!(live.output(), Output::room(Some("test:usb".into())));
    assert_eq!(music.output(), Output::room(Some("test:usb".into())));
}
#[test] fn a_room_pick_while_the_preview_is_live_moves_it_to_the_room_device() {
    // cue_app, Present, then the room pick
    assert_eq!(p.output(), Output::room(Some("test:usb".into())));
}
#[test] fn a_preview_pick_is_saved_and_reaches_only_a_player_that_is_not_live() {
    let _ = app.update(v(VideosMsg::PreviewOutput(Some(cue()))));
    assert_eq!(app.core.cfg.preview_output, Some(cue()));
    assert_eq!(p.output(), on_cue());
    let _ = app.update(v(VideosMsg::Present));
    let _ = app.update(v(VideosMsg::PreviewOutput(None)));
    assert_eq!(p.output(), on_room());
    assert_eq!(app.core.cfg.preview_output, None);
}
#[test] fn the_warning_shows_only_when_the_room_hears_the_preview() {
    // cue_app with app.outputs = [Cue, default: true]: the Media view holds PREVIEW_WARNING_ID
    // with default: false it holds none. With no preview device saved it holds none.
}
#[test] fn both_pickers_draw_with_no_device_and_keep_the_saved_one() {
    // app.outputs empty, both devices saved
    // the Media view holds PREVIEW_OUTPUT_ID, the Settings view on Section::Sound holds ROOM_OUTPUT_ID and ROOM_FALLBACK_ID
    assert_eq!(app.core.cfg.preview_output, Some(cue()));
}
#[test] fn the_sound_section_is_listed() {
    assert!(Section::ALL.contains(&Section::Sound));
}
```

Find a container with `selector::id` the way `music_test.rs` finds `MUSIC_ID`.

- [ ] **Step 2: Run them.** `cargo test -p sda-app --test sound_test`. Expected: a compile error, `RoomOutput` not found.

- [ ] **Step 3: Implement the messages.** `SettingsMsg::RoomOutput` and `VideosMsg::PreviewOutput` store the value and call `save_cfg`. `route` does the rest.

- [ ] **Step 4: Implement the views.** One helper builds the entry list for both pickers. Put it in `state/sound.rs`. The Sound section follows `display` in `view/settings.rs`: `heading`, `hint` with `room_output_hint`, the picker, the note. The transport gets the picker after the volume row.

- [ ] **Step 5: Update the docs.** `CLAUDE.md`: `state/sound.rs` in the module list, the outputs and `route` under the Media bullets, the three config fields, `sound_test.rs` under Tests, and the changed one sound rule. `CHANGELOG.md`: one line under the next version. `README.md`: a short note that the preview output needs a second sound device.

- [ ] **Step 6: Run everything.**

```bash
cargo test -p sda-media -- --test-threads=1
cargo test -p sda-core
cargo test -p sda-app
cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass, `link_test` too, no warning.

- [ ] **Step 7: Check on the real machine.** `cargo run -p sda-app`. Add a real video with sound to the deck. Pick a second device as the preview output. Play the preview and confirm the sound is only there. Present and confirm the sound moves to the room device with no blink of the picture. Stop and play the preview again and confirm it is back on the second device. Pull the second device while the preview plays and confirm the picture runs on. Report each result. Do not call the work done before this step.

- [ ] **Step 8: Commit.** `git commit -am "feat: pick the room output in settings and the preview output in the media tab"`
