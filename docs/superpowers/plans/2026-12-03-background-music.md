# Background Music Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A sound row of the Media deck plays as music under whatever is live, with a small player in the Live strip under Prev and Next.

**Architecture:** A sound stops being a slide. `VideosState` gets one music slot that holds the last selected sound row and its `sda_media::Player`. The Live strip draws that slot. One check after every `App::update` pauses the music when a deck video plays.

**Tech Stack:** Rust 1.88, Iced 0.14, `iced_test` simulator, `sda-media` sound only player, the fake ffmpeg script of `sda-media`.

**Spec:** `docs/superpowers/specs/2026-12-03-background-music-design.md`

## Global Constraints

* Work on branch `feat/mp3-playback`. Commits are local. Never push.
* Read `CLAUDE.md` first. Keep its layout: logic in `state/`, drawing in `view/`, workers end in exactly one message.
* `sda-media` gets no change. `sda-core` changes only `Deck::push`.
* One volume for music and video. It is `Config.video_volume`.
* No new keyboard shortcut. Space keeps its job.
* No loop, no playlist, no fade, no separate music volume.
* The strip keeps its height. The four live buttons never move when the player shows or hides.
* The music refreshes on a timer of 250 ms. `window::frames` is never added for the music.
* Every test must fail when the behavior is missing. Never restate the code under test.
* Prose and comments: short simple sentences, simple US English, no parentheses, no dashes as punctuation.
* A shortcut with a known limit gets a comment `shortcut: <the limit>, <when to upgrade>`.
* Tests that open a player hold the `ENV` lock of their file and set `LUMEN_NO_AUDIO=1`, as `media_live_test.rs` does.

## Review Focus

The spec implies these and its own test list does not cover them. Each has a test in the task named.

1. A sound that is the first file added is selected at once. It must load paused and make no sound. Task 1.
2. One file added twice gives two rows. The music belongs to one row by id. Removing the other row keeps it. Task 1.
3. Moving the music row up or down keeps the music. Task 1.
4. The song reaches its end. The player stays, shows the end and Play starts it again from zero. Task 2.
5. A live video that starts again after Blank or by Space pauses the music. Task 2.

---

### Task 0: Commit the mp3 work that is already on the branch

**Files:** none changed.

- [ ] **Step 1: Check the tree**

Run: `git status --short`
Expected: modified files of the mp3 work, the spec, this plan and `.gitignore`.

- [ ] **Step 2: Commit the mp3 work without `.gitignore` and without `docs/superpowers`**

```bash
git add crates CLAUDE.md CHANGELOG.md README.md
git commit -m "feat: sound files play from the media deck"
```

- [ ] **Step 3: Commit the spec and the plan**

```bash
git add docs/superpowers/specs/2026-12-03-background-music-design.md docs/superpowers/plans/2026-12-03-background-music.md
git commit -m "docs: spec and plan for background music"
```

---

### Task 1: A sound row is no slide and loads the music slot

**Files:**
* Modify: `crates/sda-core/src/deck.rs` `Deck::push`
* Modify: `crates/sda-core/tests/deck_test.rs`
* Modify: `crates/sda-app/src/msg/videos.rs`
* Modify: `crates/sda-app/src/workers.rs`
* Modify: `crates/sda-app/src/state/videos.rs` `VideosState`, `select`, `preview_waiting`, `remove`, the `Clear` arm, `update`
* Modify: `crates/sda-app/src/app.rs` `release_media`
* Modify: `crates/sda-app/tests/media_deck_test.rs`
* Create: `crates/sda-app/tests/music_test.rs`

**Interfaces:**
* Produces in `state/videos.rs`:

```rust
/// The sound loaded in the music player of the Live strip.
pub struct Music {
    /// The deck item it belongs to.
    pub id: u64,
    pub path: PathBuf,
    /// `None` while it opens.
    pub player: Option<Arc<sda_media::Player>>,
    /// Seconds under the music seek bar while it is dragged.
    pub scrub: Option<f32>,
}
// VideosState
pub music: Option<Music>,
```

* Produces in `msg/videos.rs`: `VideosMsg::MusicOpened(u64, Result<Arc<sda_media::Player>, String>)`. The `u64` is the deck item id.
* Produces in `workers.rs`: `pub fn open_music(id: u64, file: PathBuf) -> Task<Msg>`. It calls the existing `open_player(&file, (2, 2))` and ends in `MusicOpened(id, ..)`.

- [ ] **Step 1: Write the failing core test**

In `deck_test.rs` replace `a_sound_is_one_video_slide` with:

```rust
#[test]
fn a_sound_has_no_slide_and_the_deck_skips_it() {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    let id = d.push(PathBuf::from("song.mp3"), Kind::Audio);
    assert!(d.items()[d.index_of(id).unwrap()].slides.is_empty());
    assert_eq!(d.slides(), vec![SlideContent::Image(PathBuf::from("a.jpg"))]);
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p sda-core --test deck_test`
Expected: FAIL. The deck holds two slides.

- [ ] **Step 3: `Deck::push` gives `Kind::Audio` an empty slide list. Fix its doc comment.**

- [ ] **Step 4: Run it**

Run: `cargo test -p sda-core`
Expected: PASS.

- [ ] **Step 5: Write the failing app tests**

In `media_deck_test.rs` delete `a_sound_is_a_row_that_opens_a_player_like_a_video`. Keep `a_sound_probe_stores_the_duration_and_no_thumb`.

Create `music_test.rs`. Copy `app`, `v`, `add` from `media_deck_test.rs` and `ENV` plus `player(name)` from `media_live_test.rs`. Add `fn lock() -> MutexGuard<'static, ()>` that locks `ENV` and takes a poisoned lock. The whole file is `#![cfg(unix)]`. It uses `sda_media::{Player, State}`, `std::sync::Arc` and `std::time::Duration`. Add this helper and these tests:

```rust
/// Rows a.jpg, song.mp3, clip.mp4. The sound row is selected and its
/// player is open and paused. The caller holds `ENV`.
fn music_app() -> (App, Arc<Player>) {
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3", "clip.mp4"]);
    let _ = app.update(v(VideosMsg::Select(1)));
    let id = app.videos.deck.items()[1].id;
    let p = player("song.mp3");
    let _ = app.update(v(VideosMsg::MusicOpened(id, Ok(p.clone()))));
    (app, p)
}

fn music_id(app: &App) -> Option<u64> {
    app.videos.music.as_ref().map(|m| m.id)
}

#[test]
fn a_selected_sound_loads_paused_and_opens_no_preview_player() {
    let _env = lock();
    let (app, p) = music_app();
    assert_eq!(music_id(&app), Some(app.videos.deck.items()[1].id));
    assert_eq!(p.state(), State::Paused);
    assert!(app.videos.player.is_none());
    assert!(!app.videos.opening);
    assert!(!sda_app::state::videos::preview_waiting(&app));
}

#[test]
fn a_sound_added_first_is_loaded_and_silent() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.videos.deck.items()[0].id;
    assert_eq!(music_id(&app), Some(id), "the first row is selected at once");
    let p = player("song.mp3");
    let _ = app.update(v(VideosMsg::MusicOpened(id, Ok(p.clone()))));
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn another_kind_of_row_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    p.play();
    for row in [0, 2] {
        let _ = app.update(v(VideosMsg::Select(row)));
        assert!(app.videos.music.as_ref().unwrap().player.is_some());
    }
    let _ = app.update(v(VideosMsg::Select(0)));
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn another_sound_row_swaps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(VideosMsg::Select(3)));
    let m = app.videos.music.as_ref().unwrap();
    assert_eq!(m.id, app.videos.deck.items()[3].id);
    assert!(m.player.is_none(), "the new sound still opens");
}

#[test]
fn a_late_result_for_a_sound_that_is_not_loaded_is_dropped() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let old = app.videos.deck.items()[1].id;
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(VideosMsg::Select(3)));
    let _ = app.update(v(VideosMsg::MusicOpened(old, Ok(player("song.mp3")))));
    assert!(app.videos.music.as_ref().unwrap().player.is_none());
}

#[test]
fn a_failed_open_shows_on_the_row_and_unloads_the_music() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::MusicOpened(id, Err("Invalid data".into()))));
    assert!(app.videos.music.is_none());
    assert_eq!(app.videos.deck.items()[0].error.as_deref(), Some("Invalid data"));
}

#[test]
fn removing_the_music_row_or_clearing_unloads_it() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let _ = app.update(v(VideosMsg::Remove(1)));
    assert!(app.videos.music.is_none());
    let (mut app, _p) = music_app();
    let _ = app.update(v(VideosMsg::Clear));
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.music.is_none());
}

#[test]
fn the_music_belongs_to_one_row_of_a_file_added_twice() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["song.mp3"]);
    let _ = app.update(v(VideosMsg::Remove(3)));
    assert_eq!(music_id(&app), Some(app.videos.deck.items()[1].id));
}

#[test]
fn moving_the_music_row_keeps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let id = music_id(&app);
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::MoveSelected(1)));
    assert_eq!(app.videos.deck.items()[2].name(), "song.mp3");
    assert_eq!(music_id(&app), id);
    assert!(app.videos.music.as_ref().unwrap().player.is_some());
}

#[test]
fn a_deck_of_a_photo_and_a_sound_goes_live_with_one_slide() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    assert!(!app.live.present.is_loaded(), "a sound row presents nothing");
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    assert_eq!(app.live.present.slide_count(), 1);
}
```

- [ ] **Step 6: Run them**

Run: `cargo test -p sda-app --test music_test`
Expected: FAIL to compile. `music` and `MusicOpened` do not exist.

- [ ] **Step 7: Implement**

* Add `Music`, the `music` field, `MusicOpened` and `open_music` as in Interfaces.
* `select`: a sound row with no error sets `selected`, drops the video preview player as a photo row does, and loads the music when `music.id` is another item. Loading sets `Music { id, path, player: None, scrub: None }` and returns `open_music`. Only `Kind::Video` opens a preview player again.
* `preview_waiting` is false for `Kind::Audio`.
* `MusicOpened(id, Ok(p))`: when `music.id == id` and it has no player, set the volume from `v.volume` and store it. Else drop it.
* `MusicOpened(id, Err(e))`: when `music.id == id`, unload the music and call the existing `fail(app, id, e)`.
* `remove` unloads the music when the removed item is its row. The `Clear` arm unloads it. `App::release_media` unloads it.

- [ ] **Step 8: Run the tests**

Run: `cargo test -p sda-core && cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add crates
git commit -m "feat: a sound row is no slide and loads the music slot"
```

---

### Task 2: Music controls and the one sound rule

**Files:**
* Modify: `crates/sda-app/src/msg/videos.rs`
* Modify: `crates/sda-app/src/state/videos.rs`
* Modify: `crates/sda-app/src/app.rs` `update`, `subscription`
* Modify: `crates/sda-app/tests/music_test.rs`

**Interfaces:**
* Consumes: `Music`, `VideosState.music`, `music_app()` from Task 1.
* Produces in `msg/videos.rs`: `VideosMsg::MusicToggle`, `MusicScrub(f32)`, `MusicSeek(f32)`, `MusicTick`.
* Produces in `state/videos.rs`:

```rust
/// How often the strip refreshes while the music plays.
pub const MUSIC_TICK: Duration = Duration::from_millis(250);
/// The open player of the loaded sound.
pub fn music_player(app: &App) -> Option<&Arc<sda_media::Player>>;
pub fn music_playing(app: &App) -> bool;
/// Pause the music when the preview video or the live video plays.
pub fn one_sound(app: &mut App);
```

* Produces in `app.rs`: `App::update` keeps its signature. Its body moves to a private `fn update_inner(&mut self, msg: Msg) -> Task<Msg>`. `update` calls it, then `videos::one_sound(self)`, then returns the task.

- [ ] **Step 1: Write the failing tests** in `music_test.rs`

```rust
/// Copy the body of `three_slides` of `views_test.rs`.
fn hymn(app: &App) -> sda_core::present::Presentation;

#[test]
fn live_controls_never_touch_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert_eq!(p.state(), State::Playing);
    app.live.go(hymn(&app));
    for m in [Msg::LiveNext, Msg::LivePrev, Msg::LiveBlank, Msg::LiveBlank,
              Msg::Tab(Tab::Present), Msg::LiveStop] {
        let _ = app.update(m);
        assert_eq!(p.state(), State::Playing);
    }
}

#[test]
fn play_on_the_preview_video_pauses_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::MusicToggle));
    let _ = app.update(v(VideosMsg::Select(2)));
    let clip = player("clip.mp4");
    let _ = app.update(v(VideosMsg::Opened(Ok(clip.clone()))));
    assert_eq!(p.state(), State::Playing, "a paused video changes nothing");
    let _ = app.update(v(VideosMsg::Toggle));
    assert_eq!(clip.state(), State::Playing);
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn a_live_video_that_opens_late_pauses_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::MusicToggle));
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    assert_eq!(p.state(), State::Playing, "the video is still opening");
    let _ = app.update(Msg::LiveVideoOpened("clip.mp4".into(), Ok(player("clip.mp4"))));
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn play_on_the_music_pauses_a_playing_video() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let clip = player("clip.mp4");
    let _ = app.update(Msg::LiveVideoOpened("clip.mp4".into(), Ok(clip.clone())));
    assert_eq!(clip.state(), State::Playing);
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert_eq!(clip.state(), State::Paused);
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn space_and_the_end_of_a_blank_start_the_video_and_pause_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let clip = player("clip.mp4");
    let _ = app.update(Msg::LiveVideoOpened("clip.mp4".into(), Ok(clip.clone())));
    let _ = app.update(v(VideosMsg::MusicToggle));
    let _ = app.update(Msg::LiveSpace);
    assert_eq!((clip.state(), p.state()), (State::Playing, State::Paused));
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert_eq!(p.state(), State::Playing);
    let _ = app.update(Msg::LiveBlank);
    assert_eq!((clip.state(), p.state()), (State::Playing, State::Paused));
}

#[test]
fn the_music_pause_keeps_its_position() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::MusicSeek(1.0)));
    let _ = app.update(v(VideosMsg::MusicToggle));
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert_eq!(p.state(), State::Paused);
    assert!(p.position() >= Duration::from_secs(1));
}

#[test]
fn the_music_seek_bar_seeks_only_the_music_on_release() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::MusicScrub(1.5)));
    assert_eq!(p.position(), Duration::ZERO, "a drag only stores the value");
    assert_eq!(app.videos.scrub, None, "the video scrub is another field");
    let _ = app.update(v(VideosMsg::MusicSeek(0.2)));
    assert_eq!(p.position(), Duration::from_millis(1500), "the last drag wins");
}

#[test]
fn a_volume_change_reaches_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(VideosMsg::Volume(0.3)));
    assert_eq!(p.volume(), 0.3);
}

#[test]
fn the_song_ends_stays_loaded_and_plays_again_from_zero() {
    let _env = lock();
    unsafe { std::env::set_var("FAKE_DURATION", "1") };
    let (mut app, p) = music_app();
    unsafe { std::env::remove_var("FAKE_DURATION") };
    let _ = app.update(v(VideosMsg::MusicToggle));
    std::thread::sleep(Duration::from_millis(1100));
    let _ = app.update(v(VideosMsg::MusicTick));
    assert_eq!(p.state(), State::Ended);
    assert!(app.videos.music.is_some());
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() < Duration::from_millis(500));
}

#[test]
fn playing_music_needs_no_frame_clock() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let _ = app.update(v(VideosMsg::MusicToggle));
    assert!(sda_app::state::videos::music_playing(&app));
    assert!(!sda_app::state::videos::preview_playing(&app));
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p sda-app --test music_test`
Expected: FAIL to compile. The new messages do not exist.

- [ ] **Step 3: Implement**

* `MusicToggle`: clear `music.scrub`. A playing music player pauses. Else pause `videos.player` and `live.player` when they play, then call `play` on the music player.
* `MusicScrub(x)` stores `music.scrub`. `MusicSeek(x)` seeks to `music.scrub.take().unwrap_or(x)`, as `Seek` does for the video.
* `MusicTick` calls `tick` on the music player.
* The `Volume` arm also sets the music player.
* `one_sound`: when `music_playing` and `videos.player` or `live.player` is `State::Playing`, pause the music player.
* `App::update` wraps `update_inner` as in Interfaces.
* `App::subscription` adds `iced::time::every(MUSIC_TICK)` mapped to `Msg::Videos(VideosMsg::MusicTick)` while `music_playing`. It does not add `window::frames` for the music.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates
git commit -m "feat: music controls and one sound at a time"
```

---

### Task 3: The music player in the Live strip

**Files:**
* Modify: `crates/sda-app/src/view/live_strip.rs`
* Modify: `crates/sda-app/src/view/videos.rs` `preview`
* Modify: `crates/sda-app/tests/music_test.rs`

**Interfaces:**
* Consumes: `music_player`, `Music.scrub`, `Music.path`, the four music messages, `VideosMsg::Volume`, `view::videos::short_name`, `sda_core::media::format_time`.
* Produces in `view/live_strip.rs`:

```rust
/// Container id of the music player. Tests find it by this.
pub const MUSIC_ID: &str = "live-music";
/// Id of its play and pause button.
pub const MUSIC_TOGGLE_ID: &str = "live-music-toggle";
/// The player keeps this room under the buttons, loaded or not.
const MUSIC_H: f32 = 34.0;
const MUSIC_W: f32 = 440.0;
```

* Produces in `view/videos.rs`: `pub const SOUND_PREVIEW_ID: &str = "media-sound-preview"`.

- [ ] **Step 1: Write the failing tests** in `music_test.rs`

```rust
use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::view::live_strip::{MUSIC_ID, MUSIC_TOGGLE_ID};

#[test]
fn the_strip_shows_the_player_on_every_tab_only_while_a_sound_is_loaded() {
    let _env = lock();
    let (mut app, _p) = music_app();
    for tab in [Tab::Present, Tab::Bible, Tab::Videos, Tab::Themes, Tab::Settings] {
        let _ = app.update(Msg::Tab(tab));
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_ok());
        assert!(ui.find("song.mp3").is_ok());
    }
    let _ = app.update(v(VideosMsg::Remove(1)));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_err());
}

#[test]
fn the_player_is_hidden_while_the_sound_still_opens() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_err());
}

#[test]
fn the_play_button_of_the_strip_toggles_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(Msg::Tab(Tab::Present));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        ui.click(selector::id(Id::new(MUSIC_TOGGLE_ID))).unwrap();
        ui.into_messages().collect()
    };
    for m in msgs {
        let _ = app.update(m);
    }
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn the_media_preview_names_a_sound_row_and_no_other_row() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let sound = selector::id(Id::new(sda_app::view::videos::SOUND_PREVIEW_ID));
    assert!(Simulator::new(app.view_operator()).find(sound.clone()).is_ok());
    let _ = app.update(v(VideosMsg::Select(0)));
    assert!(Simulator::new(app.view_operator()).find(sound).is_err());
}
```

- [ ] **Step 2: Run them**

Run: `cargo test -p sda-app --test music_test`
Expected: FAIL to compile. The ids do not exist.

- [ ] **Step 3: Implement the strip**

* The four buttons and the music area go into one column. The music area is a container of height `MUSIC_H` and width `MUSIC_W` that is always there. It is empty when no player is open. This keeps the buttons in one place.
* The loaded row from left to right: the play or pause button with `MUSIC_TOGGLE_ID`, the playing mark, the name through `short_name(name, 22)`, the position, the seek slider, the length, the volume slider at width 64. The row sits in a container with `MUSIC_ID`.
* Play shows `Icon::Play` and pause shows `Icon::Square`, as the Media transport does.
* The playing mark uses the accent color while the music plays and the muted color otherwise. It never animates. Three small bars drawn with containers are fine. A music glyph may be subset into the icon font the way `CLAUDE.md` says.
* The seek slider shows `music.scrub` while dragged, sends `MusicScrub` on change and `MusicSeek` on release, range zero to the length, step 0.1.
* The volume slider sends `VideosMsg::Volume`, range 0 to 1, step 0.05. It has no text label.
* No new i18n string.

- [ ] **Step 4: Implement the Media preview card**

In `preview` of `view/videos.rs` a selected sound row with no error shows its file name centered in the frame, inside a container with the id `pub const SOUND_PREVIEW_ID: &str = "media-sound-preview"`. It gets no transport because `videos.player` is `None` for it. If the selector is not `Clone`, build it twice in the test.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat: the music player in the live strip"
```

---

### Task 4: Docs and the whole check

**Files:**
* Modify: `CLAUDE.md`
* Modify: `CHANGELOG.md`
* Modify: `README.md`
* Modify: `docs/superpowers/specs/2026-12-03-background-music-design.md` status line

- [ ] **Step 1: Docs**

* `CLAUDE.md`: the Media tab paragraph says a sound is a deck row with no slide, names `VideosState.music`, `videos::one_sound` and the 250 ms timer. The Live strip sentence names the music player. The `SlideContent` sentence no longer says a sound is a `Video` slide.
* `CHANGELOG.md` Unreleased: replace the mp3 line. Say that a sound file plays as music under hymns and verses from a player in the Live strip, that it lists mp3, wav, m4a, flac, ogg, aac and opus, and that a deck video and the music never play together.
* `README.md`: the Media lines say the same in one sentence.
* Spec status: `Status: built 2026-12-03. Plan in docs/superpowers/plans/2026-12-03-background-music.md.`

- [ ] **Step 2: The whole check**

```bash
cargo test --workspace
cargo test -p sda-media -- --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
```

Expected: exit 0 for all three.

- [ ] **Step 3: Commit**

```bash
git add CLAUDE.md CHANGELOG.md README.md docs/superpowers
git commit -m "docs: background music"
```

- [ ] **Step 4: Hand the owner the list of checks only a person can do**

* Play a real mp3, go live with a hymn, change slides and tabs, and listen.
* Minimize the app for a minute while it plays.
* Start a deck video while the music plays. Then press play on the music.
* Look at the strip at the smallest window width and in Italian and Romanian.
