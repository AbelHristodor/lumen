# Program Tab Live Pane and Media Explorer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** The Program tab gets three columns. The list stays on the left and the Preview in the middle. A new right column shows a Live pane on top and a media explorer below. The explorer browses folders and a click on a file adds it to the program.

**Architecture:** Part E changes only the view. `view/program.rs` wraps its page in `responsive` and a pure function `columns` decides the width of the right column and whether the Live pane fits. The Live pane draws `live.scene` under its own key, so it can never disagree with the projector or the strip. Part D adds the explorer as its own unit the way the downloader is one: `state/explorer.rs`, `msg/explorer.rs`, `view/explorer.rs`. The core lists a folder in `media::list_dir`. Workers read folders and make tile pictures off the UI thread. A sequence number drops the result of a folder the operator already left. A click routes through the existing `program::add`, so an added file behaves like every other add.

**Tech Stack:** Rust 1.88. Iced 0.14 with `responsive`. `iced_test` simulator tests. ffmpeg through `sda_media::thumb`. LibreOffice or PowerPoint through `sda_core::asis`.

**Spec:** `docs/superpowers/specs/2026-12-08-issue-17-requirements.md` section Plans E and D. Issue 17 items 9 and 11. The look, the sizes, the states and every string are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` sections Program tab layout and Live pane and Media explorer. Where this plan and the UX spec differ on a look or a text the UX spec wins.

## Global Constraints

* The bottom Live strip is unchanged on every tab.
* The Live pane is a picture only. It has no click, no hover and no control.
* The Live pane and the strip both draw `app.live.scene`. No second source of truth.
* The right column is 300 wide from a page width of 1128 and 240 below it. The Live pane hides below 1128 or when the explorer would get under 180 high.
* The explorer opens at the last folder of `Config.media_dir`. With none it opens at the home folder. When the saved folder is gone it opens the nearest parent that exists and says so.
* A click on a file adds it after the selected point. A click on a folder opens it. A second click on the same file within 400 ms is ignored.
* The explorer lists folders first and then only files `media::kind_of` accepts. Names that start with a dot, `._` or `~$` are hidden.
* At most 200 file tiles are drawn. A line tells how many files the folder has.
* Folder reads and tile pictures never run on the UI thread. One tile picture loads at a time.
* One converter run at a time in the whole app. Deck renders go before explorer renders. No explorer render starts while a live video plays.
* The folder is read again when the Program tab opens and on Refresh. No file watcher.
* The Add files button and the file group of the add box stay as they are.
* New strings come in all three languages from the UX spec. This plan adds fourteen. Raise the count in `i18n_test.rs` by the number each task adds.
* Each new test must fail on the code of commit `ed26989` unless the step says it is a guard.
* Checks before each commit: `cargo test -p sda-core` and `cargo test -p sda-app` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. A folder on a slow network drive. Expected: the path changes at once, the body says it is opening, the window stays smooth and Up still works. The test is in task 5.
2. The operator opens folder A and then B before A has answered. Expected: the answer of A is dropped. The test is in task 5.
3. A double click on a tile. Expected: one new point. The test is in task 5.
4. A USB stick with the saved folder is unplugged. Expected: the nearest parent that exists opens with a notice and Lumen starts normally. The test is in task 3.
5. A folder with 812 files. Expected: 200 tiles, a line with both numbers and no more than 200 pictures queued. The tests are in tasks 5 and 6.
6. A file is deleted between the listing and the click. Expected: no point is added and the tile goes away. The test is in task 5.
7. A live video plays while the operator browses a folder of pptx files. Expected: no converter starts and the video does not stutter. The test is in task 7 and the hand check in task 8.
8. A window of 960 by 640. Expected: nothing is cut, the Live pane is hidden and the strip still shows what is live. The test is in task 2.

---

## Part E. Three columns and the Live pane

### Task 1: The column rule

**Files:**
- Modify: `crates/sda-app/src/view/program.rs`

**Interfaces:**
- Produces in `view/program.rs`:

```rust
pub struct Columns {
    /// Width of the right column.
    pub right: f32,
    /// The Live pane fits.
    pub live: bool,
    /// Height of the picture of the Live pane. 0 when `live` is false.
    pub picture_h: f32,
}

pub fn columns(avail: iced::Size) -> Columns
```

  Constants: `RIGHT_W` 300, `RIGHT_W_NARROW` 240, `WIDE_FROM` 1128, `EXPLORER_MIN_H` 180, `LIVE_CHROME_H` 56 for the head, the spacing and the card padding of the Live pane.
- Rule: `right` is 300 when `avail.width >= 1128` and 240 below. The picture is 16 to 9 at `right - 24` wide and at most 45 percent of `avail.height`. The Live pane takes the picture plus 56. `live` is true when the page is wide and what is left after the pane and one 12 gap is 180 or more.

- [ ] **Step 1: Write the failing unit tests in the test module of `view/program.rs`**

```rust
#[test]
fn the_right_column_is_narrower_below_1128_and_drops_the_live_pane() {
    let c = columns(iced::Size::new(1280.0, 600.0));
    assert_eq!((c.right, c.live), (300.0, true));
    let c = columns(iced::Size::new(1128.0, 600.0));
    assert_eq!((c.right, c.live), (300.0, true));
    let c = columns(iced::Size::new(1127.0, 600.0));
    assert_eq!((c.right, c.live, c.picture_h), (240.0, false, 0.0));
    let c = columns(iced::Size::new(960.0, 500.0));
    assert_eq!((c.right, c.live), (240.0, false));
}

#[test]
fn the_live_pane_gives_way_when_the_explorer_would_be_too_short() {
    let c = columns(iced::Size::new(1280.0, 430.0));
    assert!(c.live);
    assert_eq!(c.picture_h, 155.25);
    assert!(!columns(iced::Size::new(1280.0, 400.0)).live);
    assert!(!columns(iced::Size::new(1280.0, 300.0)).live);
}

#[test]
fn the_picture_never_takes_more_than_45_percent_of_the_height() {
    let c = columns(iced::Size::new(1280.0, 330.0));
    assert!(c.picture_h <= 0.45 * 330.0 + 0.01);
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --lib view::program`
Expected: no compile until `columns` exists.

- [ ] **Step 3: Write `Columns` and `columns`**

- [ ] **Step 4: Run and see them pass. Commit.**

```bash
git add crates/sda-app/src/view/program.rs
git commit -m "feat(program): the column rule of the three column layout"
```

### Task 2: The Live pane and the three columns

**Files:**
- Modify: `crates/sda-app/src/view/program.rs` `show` at line 72 plus a new `live_pane`
- Modify: `crates/sda-app/src/ui_theme.rs` a new style `live_card`
- Modify: `crates/sda-core/src/i18n.rs` and `crates/sda-core/tests/i18n_test.rs:60`
- Test: `crates/sda-app/tests/views_test.rs`

**Interfaces:**
- Consumes: `columns` from task 1. `LiveState::scene(&self, size: (u32, u32), now: Instant) -> Arc<Scene>`. `scene_view` and `key`. `ui_theme::thumb_frame`, `live_tag`, `tile_label`.
- Produces: `fn live_pane(app: &App, c: &Columns) -> Element<'_, Msg>`. The scene key `key("program_live")`. `fn right_column(app: &App, c: &Columns) -> Element<'_, Msg>` which holds the Live pane and, until task 6, an empty card below it. Three strings: `live_pane_empty`, `projector_off_tag`, `live_video_failed`.

- [ ] **Step 1: Write the failing tests in `views_test.rs`**

```rust
fn program_at(app: &App, w: f32, h: f32) -> Simulator<'_, Msg> {
    Simulator::with_size(Settings::default(), Size::new(w, h), app.view_operator())
}

#[test]
fn the_program_tab_shows_a_live_pane_in_a_wide_window() {
    let mut app = app();
    let _ = app.update(Msg::Tab(Tab::Program));
    let empty = app.core.strings.live_pane_empty.clone();
    assert!(program_at(&app, 1280.0, 800.0).find(empty.as_str()).is_ok());
    assert!(program_at(&app, 960.0, 640.0).find(empty.as_str()).is_err());
}

#[test]
fn the_live_pane_stops_saying_nothing_is_live_once_a_slide_is_live() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Tab(Tab::Program));
    let s = app.core.strings.clone();
    let mut ui = program_at(&app, 1280.0, 800.0);
    assert!(ui.find(s.live_pane_empty.as_str()).is_err());
    assert!(ui.find(s.projector_off_tag.as_str()).is_ok(), "no projector window is open in a test");
}

#[test]
fn the_narrow_program_tab_draws_and_keeps_the_strip() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Tab(Tab::Program));
    let mut ui = program_at(&app, 960.0, 640.0);
    assert!(ui.find("150").is_ok(), "the strip still names the live hymn");
}
```

`app()` of this file has no GPU in CI. Then the pane shows the live title as text the way the strip does. So the tests look only at text.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test views_test -- live_pane narrow_program`
Expected: no compile until the strings exist. Then the first two FAIL.

- [ ] **Step 3: Add the three strings and raise the count by three**

- [ ] **Step 4: Build `live_pane`, `right_column` and the new `show`**

`show` wraps the page in `responsive`. The row is `deck`, `preview` at `Fill`, then `right_column` at `c.right`. The overlays of `show` stay as they are. Draw the pane as the UX spec section Program tab layout and Live pane says: a card in the new `live_card` style, the `live_tag` as its head, the picture in `thumb_frame` at `c.picture_h`. Ask `live.scene` for twice the drawn size so text stays sharp. Draw each state of the states table of that section: nothing live, a slide, blank with its chip, a video opening, a video that failed, the Projector off tag when `app.projectors` is empty, and the title as text when there is no GPU. In a narrow page the transport row and the actions row of `preview` use `row.wrap`.

- [ ] **Step 5: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS. Every test that sizes the Program tab still passes.

- [ ] **Step 6: Look at it**

Run `cargo run -p sda-app`. Check at 1280 by 800, at 1128 wide, at 1127 wide and at 960 by 640: nothing is cut, the pane shows and hides at the edge with no flicker, a transition and a live video move in the pane and in the strip together, blank shows the chip.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(program): three columns with a Live pane"
```

## Part D. The media explorer

### Task 3: The core lists a folder and remembers it

**Files:**
- Modify: `crates/sda-core/src/media.rs`
- Modify: `crates/sda-core/src/library.rs` the `Config` struct at lines 69 to 150
- Test: `crates/sda-core/tests/media_test.rs`
- Test: `crates/sda-core/tests/library_test.rs`

**Interfaces:**
- Produces in `sda_core::media`:

```rust
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    /// Sub folders, sorted by name without case.
    pub folders: Vec<PathBuf>,
    /// Files `kind_of` accepts, sorted by name without case.
    pub files: Vec<PathBuf>,
    /// Count of visible files `kind_of` does not accept.
    pub other: usize,
}

pub fn list_dir(dir: &Path) -> std::io::Result<Listing>
pub fn start_dir(saved: Option<&Path>, home: &Path) -> (PathBuf, bool)
```

  `list_dir` gives `Err` for a folder it cannot read. It hides names that start with `.` or `~$`. `start_dir` gives the saved folder when it is a folder, else its nearest parent that is a folder, else `home`. The bool is true when the saved folder was given and is gone.
- Produces in `sda_core::library`: `pub media_dir: Option<String>` on `Config` with `#[serde(default)]`. `pub fn home_dir() -> PathBuf`.

- [ ] **Step 1: Write the failing tests in `media_test.rs`**

```rust
fn touch(dir: &Path, name: &str) {
    std::fs::write(dir.join(name), b"x").unwrap();
}

#[test]
fn list_dir_gives_folders_first_then_media_and_counts_the_rest() {
    let d = tempfile::tempdir().unwrap();
    for n in ["b.MP4", "a.jpg", "notes.docx", "c.pptx", ".hidden.jpg", "._a.jpg", "~$c.pptx"] {
        touch(d.path(), n);
    }
    for n in ["Videos", "audio", ".git"] {
        std::fs::create_dir(d.path().join(n)).unwrap();
    }
    let l = list_dir(d.path()).unwrap();
    let names = |v: &[PathBuf]| -> Vec<String> {
        v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    };
    assert_eq!(names(&l.folders), ["audio", "Videos"]);
    assert_eq!(names(&l.files), ["a.jpg", "b.MP4", "c.pptx"]);
    assert_eq!(l.other, 1);
}

#[test]
fn list_dir_tells_an_unreadable_folder_from_an_empty_one() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(list_dir(d.path()).unwrap(), Listing::default());
    assert!(list_dir(&d.path().join("gone")).is_err());
}

#[test]
fn start_dir_falls_back_to_the_nearest_parent_and_then_home() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let church = d.path().join("church");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&church).unwrap();
    assert_eq!(start_dir(None, &home), (home.clone(), false));
    assert_eq!(start_dir(Some(&church), &home), (church.clone(), false));
    assert_eq!(start_dir(Some(&church.join("sabbath/am")), &home), (church.clone(), true));
    assert_eq!(start_dir(Some(Path::new("/no/such/disk/x")), &home).1, true);
}
```

Add a test in `library_test.rs` next to the other config tests: a config with `media_dir` set survives a save and a load, and a config file with no `media_dir` loads with `None`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test media_test --test library_test`
Expected: no compile until the new items exist.

- [ ] **Step 3: Write `Listing`, `list_dir`, `start_dir`, `home_dir` and the config field**

`home_dir` uses `directories::UserDirs` the way `downloads_dir` does and falls back to `.`. `list_media` stays as it is for its two callers.

- [ ] **Step 4: Run and see them pass. Commit.**

```bash
git add crates/sda-core
git commit -m "feat(core): list a folder for the media explorer and remember it"
```

### Task 4: Three icons and eleven strings

**Files:**
- Modify: `crates/sda-app/fonts/lucide-subset.ttf`
- Modify: `crates/sda-app/src/widgets/icon.rs`
- Modify: `crates/sda-core/src/i18n.rs` and `crates/sda-core/tests/i18n_test.rs:60`

**Interfaces:**
- Produces: `Icon::Folder`, `Icon::ArrowUp`, `Icon::RotateCw`. The strings `media_title`, `media_up`, `media_refresh`, `media_home`, `media_empty`, `media_hidden_one`, `media_hidden_fmt`, `media_unreadable`, `media_gone_fmt`, `media_more_fmt`, `media_in_program` with the texts of the UX spec section Media explorer.

- [ ] **Step 1: Subset the Lucide glyphs `folder`, `arrow-up` and `rotate-cw` into the font the way the doc comment at the top of `widgets/icon.rs` describes and list their codepoints in `Icon`**

- [ ] **Step 2: Raise the count in `i18n_test.rs` by eleven, see it fail, add the strings, see it pass**

Run: `cargo test -p sda-core --test i18n_test` and `cargo test -p sda-app --lib icon`
Expected: PASS.

- [ ] **Step 3: Commit**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat: icons and strings of the media explorer"
```

### Task 5: The explorer state

**Files:**
- Create: `crates/sda-app/src/state/explorer.rs`
- Create: `crates/sda-app/src/msg/explorer.rs`
- Modify: `crates/sda-app/src/msg.rs` a new variant `Msg::Explorer(ExplorerMsg)`
- Modify: `crates/sda-app/src/app.rs` the `App` struct, the arm `Msg::Tab` at line 359 and the route of `Msg::Explorer`
- Modify: `crates/sda-app/src/workers.rs` a new `explorer_list`
- Modify: `crates/sda-app/src/state/program.rs` make `add` at line 1193 `pub`
- Create: `crates/sda-app/tests/explorer_test.rs`

**Interfaces:**
- Consumes: `media::list_dir`, `media::start_dir`, `library::home_dir`, `Config.media_dir` from task 3. `program::add(app: &mut App, paths: Vec<PathBuf>) -> Task<Msg>`. `Core::save_cfg`.
- Produces in `msg/explorer.rs`:

```rust
#[derive(Debug, Clone)]
pub enum ExplorerMsg {
    /// Open this folder.
    Open(PathBuf),
    Up,
    Refresh,
    /// The listing of the folder request `seq`.
    Listed(u64, Result<Listing, String>),
    /// A click on a file tile.
    Add(PathBuf),
    /// The picture of a tile. Task 7.
    Pictured(PathBuf, Result<Picture, String>),
}
```

- Produces in `state/explorer.rs`:

```rust
pub enum Body {
    /// A folder read is running.
    Opening,
    Listed(Listing),
    Unreadable,
}

pub struct ExplorerState {
    pub dir: PathBuf,
    pub body: Body,
    /// Name of the folder shown in place of a saved folder that is gone.
    pub gone: Option<String>,
    /// Counts folder requests. A result with another number is dropped.
    pub seq: u64,
    /// The last added file and when. Guards a double click.
    pub last_add: Option<(PathBuf, Instant)>,
    pub scroll: scrollable::Id,
    // Task 7 adds the tile pictures.
}

pub const MAX_TILES: usize = 200;
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);

pub fn opened(app: &mut App) -> Task<Msg>
pub fn update(app: &mut App, msg: ExplorerMsg) -> Task<Msg>
pub fn in_program(app: &App, path: &Path) -> bool
```

  `opened` runs when the Program tab opens. The first time it picks the folder with `start_dir` and sets `gone`. Every time it reads the folder again. `App` gets `pub explorer: ExplorerState`.
- Produces in `workers.rs`: `pub fn explorer_list(seq: u64, dir: PathBuf) -> Task<Msg>`. It runs `media::list_dir` on a blocking thread and ends in `ExplorerMsg::Listed`.

- [ ] **Step 1: Write the failing tests in `explorer_test.rs`**

```rust
fn e(m: ExplorerMsg) -> Msg {
    Msg::Explorer(m)
}

/// A temp folder with two pictures, one text file and one sub folder.
fn church() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for n in ["a.jpg", "b.jpg", "notes.txt"] {
        std::fs::write(d.path().join(n), b"x").unwrap();
    }
    std::fs::create_dir(d.path().join("Videos")).unwrap();
    d
}

/// An app on the Program tab whose explorer shows `dir`, listed.
fn at(dir: &Path) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(dir.to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Listed(seq, media::list_dir(dir).map_err(|e| e.to_string()))));
    app
}

#[test]
fn opening_a_folder_shows_its_path_at_once_and_saves_it() {
    let d = church();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    assert_eq!(app.explorer.dir, d.path());
    assert!(matches!(app.explorer.body, Body::Opening));
    assert_eq!(app.core.cfg.media_dir.as_deref(), d.path().to_str());
}

#[test]
fn a_listing_of_a_folder_the_operator_left_is_dropped() {
    let a = church();
    let b = tempfile::tempdir().unwrap();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(a.path().to_path_buf())));
    let old = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Open(b.path().to_path_buf())));
    let _ = app.update(e(ExplorerMsg::Listed(old, media::list_dir(a.path()).map_err(|e| e.to_string()))));
    assert!(matches!(app.explorer.body, Body::Opening));
    assert_eq!(app.explorer.dir, b.path());
}

#[test]
fn a_click_on_a_file_adds_it_after_the_selected_point_and_selects_it() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    app.explorer.last_add = None;
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("b.jpg"))));
    let names: Vec<String> = app.program.deck.items().iter()
        .map(|i| i.path().unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["a.jpg", "b.jpg"]);
    assert_eq!(app.program.selected, Some(1));
    assert!(explorer::in_program(&app, &d.path().join("a.jpg")));
    assert!(!explorer::in_program(&app, &d.path().join("c.jpg")));
}

#[test]
fn a_double_click_adds_the_file_once() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 1);
    app.explorer.last_add = app.explorer.last_add.take().map(|(p, t)| (p, t - Duration::from_millis(500)));
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 2, "a later click adds a second copy");
}

#[test]
fn a_file_that_vanished_is_not_added_and_the_folder_is_read_again() {
    let d = church();
    let mut app = at(d.path());
    std::fs::remove_file(d.path().join("a.jpg")).unwrap();
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 0);
    assert!(app.explorer.seq > seq, "a new folder read started");
}

#[test]
fn up_goes_to_the_parent_and_stops_at_the_root() {
    let d = church();
    let mut app = at(&d.path().join("Videos"));
    let _ = app.update(e(ExplorerMsg::Up));
    assert_eq!(app.explorer.dir, d.path());
    let root = d.path().ancestors().last().unwrap().to_path_buf();
    let mut app = at(&root);
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Up));
    assert_eq!((app.explorer.dir.clone(), app.explorer.seq), (root, seq));
}

#[test]
fn an_unreadable_folder_is_not_shown_as_empty() {
    let d = church();
    let mut app = at(&d.path().join("gone"));
    assert!(matches!(app.explorer.body, Body::Unreadable));
}

#[test]
fn a_saved_folder_that_is_gone_opens_its_nearest_parent_with_a_notice() {
    let d = church();
    let mut app = App::for_test();
    app.core.cfg.media_dir = Some(d.path().join("sabbath").to_string_lossy().into_owned());
    let _ = app.update(Msg::Tab(Tab::Program));
    assert_eq!(app.explorer.dir, d.path());
    assert!(app.explorer.gone.is_some());
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    assert!(app.explorer.gone.is_none(), "the notice goes with the next move");
}

#[test]
fn the_folder_is_read_again_when_the_program_tab_opens_and_on_refresh() {
    let d = church();
    let mut app = at(d.path());
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Refresh));
    assert_eq!(app.explorer.seq, seq + 1);
    assert!(matches!(app.explorer.body, Body::Listed(_)), "the old tiles stay until the new ones land");
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Tab(Tab::Program));
    assert_eq!(app.explorer.seq, seq + 2);
}

#[test]
fn a_file_lumen_cannot_open_is_never_added() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("notes.txt"))));
    assert_eq!(app.program.deck.len(), 0);
    assert_eq!(app.program.skipped, 0, "the explorer shows no such tile so no skipped count either");
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test explorer_test`
Expected: no compile until the module exists.

- [ ] **Step 3: Write the message enum, the state, `opened`, `update` and `explorer_list`**

`Open` sets `dir`, clears `gone`, saves `cfg.media_dir`, raises `seq`, sets `Body::Opening` and starts `explorer_list`. `Refresh` and `opened` raise `seq` and start `explorer_list` and keep the body so the tiles do not blink. `Listed` with another `seq` is dropped. `Up` opens the parent and does nothing at a root. `Add` drops a path with no kind, drops a second click on the same path inside `DOUBLE_CLICK`, starts a refresh when the path is no file any more, and else calls `program::add`. In `app.rs` the arm `Tab::Program` batches `explorer::opened(self)`.

- [ ] **Step 4: Run and see them pass**

Run: `cargo test -p sda-app --test explorer_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-app
git commit -m "feat(explorer): browse folders and add a file with a click"
```

### Task 6: The explorer view

**Files:**
- Create: `crates/sda-app/src/view/explorer.rs`
- Modify: `crates/sda-app/src/view/program.rs` `right_column` from task 2
- Test: `crates/sda-app/tests/explorer_test.rs`

**Interfaces:**
- Consumes: `ExplorerState`, `Body`, `MAX_TILES`, `in_program` from task 5. The icons and strings of task 4. `ui_theme::card`, `bare_button`, `pick_row`, `thumb_frame`, `tile_label`. `view::program::short_name`.
- Produces: `pub fn show(app: &App) -> Element<'_, Msg>` in `view/explorer.rs`. Container ids `explorer-up` and `explorer-refresh` for the two icon buttons, since their labels are only in tooltips.

- [ ] **Step 1: Write the failing tests**

```rust
fn ui(app: &App) -> Simulator<'_, Msg> {
    Simulator::with_size(Settings::default(), Size::new(1280.0, 800.0), app.view_operator())
}

#[test]
fn the_explorer_lists_folders_and_media_files_only() {
    let d = church();
    let app = at(d.path());
    let mut ui = ui(&app);
    assert!(ui.find("Videos").is_ok());
    assert!(ui.find("a.jpg").is_ok());
    assert!(ui.find("notes.txt").is_err());
    assert!(ui.find(app.core.strings.media_hidden_one.as_str()).is_err(), "media files exist so no hidden line");
}

#[test]
fn a_click_on_a_folder_opens_it_and_a_click_on_a_file_adds_it() {
    let d = church();
    let app = at(d.path());
    let mut sim = ui(&app);
    sim.click("Videos").unwrap();
    sim.click("a.jpg").unwrap();
    let msgs: Vec<Msg> = sim.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Msg::Explorer(ExplorerMsg::Open(p)) if p.ends_with("Videos"))));
    assert!(msgs.iter().any(|m| matches!(m, Msg::Explorer(ExplorerMsg::Add(p)) if p.ends_with("a.jpg"))));
}

#[test]
fn an_empty_folder_says_so_and_names_hidden_files() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("notes.txt"), b"x").unwrap();
    let app = at(d.path());
    let s = app.core.strings.clone();
    let mut ui = ui(&app);
    assert!(ui.find(s.media_empty.as_str()).is_ok());
    assert!(ui.find(s.media_hidden_one.as_str()).is_ok());
}

#[test]
fn an_unreadable_folder_and_an_opening_folder_each_say_so() {
    let d = church();
    let app = at(&d.path().join("gone"));
    assert!(ui(&app).find(app.core.strings.media_unreadable.as_str()).is_ok());
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    let mut ui = ui(&app);
    assert!(ui.find(app.core.strings.videos_opening.as_str()).is_ok());
    assert!(ui.find("a.jpg").is_err(), "the old folder is not shown under the new path");
}

#[test]
fn a_folder_with_many_files_draws_200_tiles_and_tells_the_total() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..230 {
        std::fs::write(d.path().join(format!("p{i:03}.jpg")), b"x").unwrap();
    }
    let app = at(d.path());
    let mut ui = ui(&app);
    assert!(ui.find("p199.jpg").is_ok());
    assert!(ui.find("p200.jpg").is_err());
    let line = app.core.strings.media_more_fmt.replacen("{}", "200", 1).replacen("{}", "230", 1);
    assert!(ui.find(line.as_str()).is_ok());
}

#[test]
fn the_gone_notice_names_the_folder_shown() {
    let d = church();
    let mut app = App::for_test();
    app.core.cfg.media_dir = Some(d.path().join("sabbath").to_string_lossy().into_owned());
    let _ = app.update(Msg::Tab(Tab::Program));
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Listed(seq, media::list_dir(d.path()).map_err(|e| e.to_string()))));
    let name = d.path().file_name().unwrap().to_string_lossy().into_owned();
    let line = app.core.strings.media_gone_fmt.replace("{}", &name);
    assert!(ui(&app).find(line.as_str()).is_ok());
}

#[test]
fn up_is_off_at_the_root() {
    let d = church();
    let root = d.path().ancestors().last().unwrap().to_path_buf();
    let app = at(&root);
    let mut sim = ui(&app);
    let _ = sim.click(selector::id(iced::widget::Id::new("explorer-up")));
    assert!(sim.into_messages().all(|m| !matches!(m, Msg::Explorer(ExplorerMsg::Up))));
}
```

A long name is cut by `short_name` and the simulator then finds the short form. If `p199.jpg` is cut adapt the two finds to the cut text.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test explorer_test`
Expected: the new tests FAIL since no view draws the explorer.

- [ ] **Step 3: Build `view/explorer.rs` and put it under the Live pane in `right_column`**

Follow the UX spec section Media explorer line by line: the head row with Refresh, the path row with Up, the folder rows, the grid of two tiles per row, every state of its states table, the hover overlay with the add icon, the check badge of a file that is in the program, the warning badge of a file that needs a converter when `app.core.converter` is `None` and `core.converter_checked` is true. Its tooltip is `program_needs_converter` from the plan `2026-12-08-powerpoint-file-types.md`, which must be merged first. Until task 7 a tile shows the kind icon in place of the picture. The whole body is one `scrollable` with the id `explorer.scroll`.

- [ ] **Step 4: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-app
git commit -m "feat(explorer): the media explorer panel of the Program tab"
```

### Task 7: The tile pictures

**Files:**
- Modify: `crates/sda-app/src/state/explorer.rs`
- Modify: `crates/sda-app/src/workers.rs` a new `explorer_picture`
- Modify: `crates/sda-app/src/state/program.rs` `render_next` at line 1249 and the arm `PptxRendered` at line 1952
- Modify: `crates/sda-app/src/view/explorer.rs`
- Test: `crates/sda-app/tests/explorer_test.rs`

**Interfaces:**
- Consumes: `workers::decode_image`, `sda_media::thumb(ffmpeg: &Path, file: &Path, max: (u32, u32))`, `sda_core::pptx::extract`, `asis::cache_dir_for`, `asis::cached`, `asis::render`, `program::renders(app) -> (bool, usize)`, `LiveState::video_playing`.
- Produces in `msg/explorer.rs`:

```rust
#[derive(Debug, Clone)]
pub enum Picture {
    /// A decoded picture, a video frame or a rendered first page.
    Image(Arc<image::RgbaImage>),
    /// The parsed first page of a slide file. Drawn as a scene.
    Slide(Box<sda_core::model::Slide>),
}
```

- Produces in `state/explorer.rs`:

```rust
pub enum Tile {
    Loading,
    Image(iced::widget::image::Handle),
    Slide(Box<sda_core::model::Slide>),
    Failed,
}

pub const TILE_PX: (u32, u32) = (256, 144);

pub fn picture_next(app: &mut App) -> Task<Msg>
pub fn loads(app: &App) -> (bool, usize)
```

  `ExplorerState` gains `pictures: HashMap<PathBuf, Tile>`, `queue: VecDeque<PathBuf>` and `loading: bool`. `loads` gives whether a picture loads and how many wait.
- Rules: a sound file never gets a picture. A new folder clears `pictures` and `queue`. Only the first `MAX_TILES` files are queued. One picture loads at a time. A slide file first gets `Picture::Slide` from the parse when the pptx reader can open it. A slide file gets its true first page only through the converter gate below.
- The converter gate: `program.rendering` is the one gate of the app. `picture_next` starts a converter run only when `program::renders(app)` is `(false, 0)` and no live video plays, and it sets `program.rendering`. Its result clears the flag and calls `program::render_next` first and `picture_next` second. The arm `PptxRendered` of the program calls `explorer::picture_next` after `render_next`. A finished cache of `asis::cached` is read with no converter run.

- [ ] **Step 1: Write the failing tests**

```rust
fn picture(w: u32, h: u32) -> Picture {
    Picture::Image(Arc::new(image::RgbaImage::new(w, h)))
}

#[test]
fn pictures_load_one_at_a_time_and_only_for_the_first_200_files() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..230 {
        std::fs::write(d.path().join(format!("p{i:03}.jpg")), b"x").unwrap();
    }
    let mut app = at(d.path());
    assert_eq!(explorer::loads(&app), (true, 199));
    let first = d.path().join("p000.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(first.clone(), Ok(picture(16, 9)))));
    assert!(matches!(app.explorer.pictures[&first], Tile::Image(_)));
    assert_eq!(explorer::loads(&app), (true, 198));
}

#[test]
fn a_failed_picture_keeps_the_tile_and_goes_on() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Err("bad".into()))));
    assert!(matches!(app.explorer.pictures[&a], Tile::Failed));
    assert_eq!(explorer::loads(&app), (true, 0));
    let _ = app.update(e(ExplorerMsg::Add(a)));
    assert_eq!(app.program.deck.len(), 1, "a click still adds");
}

#[test]
fn a_new_folder_forgets_the_pictures_and_drops_late_ones() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Ok(picture(16, 9)))));
    assert!(!app.explorer.pictures.contains_key(&a));
}

#[test]
fn a_sound_file_gets_no_picture_load() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("song.mp3"), b"x").unwrap();
    let app = at(d.path());
    assert_eq!(explorer::loads(&app), (false, 0));
}

#[test]
fn no_converter_starts_for_a_tile_while_a_deck_render_runs_or_a_live_video_plays() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let mut app = App::for_test();
    detected(&mut app, true);
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![pptx()])));
    let id = app.program.deck.items()[0].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let _ = app.update(Msg::Program(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert!(program::renders(&app).0, "the deck render holds the gate");
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Listed(seq, media::list_dir(d.path()).map_err(|e| e.to_string()))));
    assert_eq!(explorer::loads(&app), (false, 1), "the tile waits for the gate");
    let _ = app.update(Msg::Program(ProgramMsg::PptxRendered(id, Err("x".into()))));
    assert_eq!(explorer::loads(&app), (true, 0), "the tile takes the gate once the deck is done");
    assert!(program::renders(&app).0);
}
```

`detected` and `pptx` are the helpers of `program_test.rs` from the plan `2026-12-08-powerpoint-file-types.md`. Copy them into this file. That plan must be merged first since this test adds a `.ppt`. Add one more test with a live video playing through the helper `program_live_test.rs` uses for a fake player: the `.ppt` tile stays queued until the video stops.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test explorer_test -- picture pictures converter sound_file`
Expected: no compile until `Picture`, `Tile` and `loads` exist.

- [ ] **Step 3: Write `explorer_picture`, the queue and the gate**

`workers::explorer_picture(path: PathBuf, kind: Kind, conv: Option<asis::Converter>, cache: PathBuf, ffmpeg: Option<PathBuf>) -> Task<Msg>` ends in `ExplorerMsg::Pictured`. A picture file goes through `decode_image` at `TILE_PX`. A video goes through `sda_media::thumb` at `TILE_PX`. A slide file reads `asis::cached` first, then runs the converter when it was given one, then falls back to the first slide of `pptx::extract`. Pass the converter only when `picture_next` holds the gate.

Add this comment at the cache: `// shortcut: pictures of the open folder only, keep an LRU over folders if going back to a big folder feels slow`.

- [ ] **Step 4: Draw the pictures**

A `Tile::Image` draws in the tile. A `Tile::Slide` draws through `scene_view` with the key `key(("explorer_tile", i))` the way `hit_preview` in `view/program.rs` builds its scene. `Loading` and a missing entry draw the kind icon in muted. `Failed` adds the small warning triangle.

- [ ] **Step 5: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app
git commit -m "feat(explorer): pictures on the file tiles"
```

### Task 8: Check with real folders and update the docs

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CHANGELOG.md`
- Modify: `README.md`

- [ ] **Step 1: Check by hand on this Mac**

Run `cargo run -p sda-app` with the projector on. Do each row and write the result in the pull request:

1. First start with no `media_dir` in the config. Expected: the home folder.
2. Open Desktop, Documents and Downloads. Expected: macOS asks for access once per folder and the explorer shows the folder after Allow. After Deny it shows the cannot open text.
3. A folder with a few hundred photos. Expected: the tiles show at once with icons and fill with pictures. Scrolling stays smooth.
4. A folder with videos, sounds, a `.pptx`, a `.ppt` and other files. Expected: one tile per media file with the right picture or icon and the hidden files line.
5. A click on five files in a row. Expected: five rows in order after the selected point, each tile gets its check badge, the list scrolls to the new row.
6. A double click on a tile. Expected: one row.
7. A live video on the projector while a folder of slide files is open. Expected: no stutter and the first pages appear after the video stops.
8. Quit and start again. Expected: the same folder.
9. Rename the folder in Finder while Lumen is closed and start again. Expected: its parent opens with the notice.
10. Delete a file in Finder and press Refresh. Expected: the tile goes and the scroll position stays.
11. The window at 960 by 640. Expected: the explorer fills the right column, the Live pane is hidden and nothing is cut.

- [ ] **Step 2: Update the docs**

In `CLAUDE.md` add the explorer files to the module tree, a paragraph under UI conventions on the three columns, `columns`, the Live pane key and the explorer rules, `media_dir` in the Config list and `explorer_test.rs` under Tests. In `README.md` add the explorer to the Program section and the note that macOS asks for folder access. In `CHANGELOG.md` add both changes under the unreleased section. In the pull request text say that it covers the folder listing part of issue 13 and that the share link and the Dropbox guide stay open there.

- [ ] **Step 3: Run the full checks and commit**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS and no warnings.

```bash
git add CLAUDE.md CHANGELOG.md README.md
git commit -m "docs: the Live pane and the media explorer"
```
