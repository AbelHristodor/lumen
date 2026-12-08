# Hymns Live Control Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** On the Hymns tab the preview follows the live slide of the selected hymn and a click on a slide of the live hymn puts that slide on the projector.

**Architecture:** Two small functions in `state/present.rs`. `live_is_selected` tells if the hymn selected in the list is the hymn on the projector. `follow_live` copies the live slide index into `present.preview_slide` when that is true. `App::update` runs `follow_live` after every message next to `program::one_sound`. `Msg::PreviewSlide` jumps the live slide when `live_is_selected` holds.

**Tech Stack:** Rust 1.88. Iced 0.14. `iced_test` simulator tests.

**Spec:** `docs/superpowers/specs/2026-12-08-issue-17-requirements.md` section Plan A. Issue 17 items 1 and 2. The look and the states are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` section Hymns tab.

## Global Constraints

* A click on a slide of a hymn that is not live only previews it. It never changes the live state.
* With another hymn selected a live move never changes `present.preview_slide`.
* A hymn that went live from a program point counts as live. The match is `Source::Hymn` path against the path of the selected hymn.
* A hymn whose live slide count differs from its thumbnail count is treated as not live. This happens when Original was toggled after it went live. A click must never jump to a slide the strip does not show.
* Go Live and Enter on the live hymn at the live slide do nothing. They must not run the transition again in front of the hall.
* One new string `hymn_live_hint` in all three languages. The count in `i18n_test.rs` goes up by one. No new message.
* Each test must fail on the code of commit `ed26989`.
* The tests need a fixture hymn with three slides or more. They name hymn 150. If it has fewer take the hymn with the most slides the way `program_hymn_test.rs:328` does and keep the asserts.
* `CHANGELOG.md` has no unreleased section today. Add one above `## v2.5.0`.
* Checks before each commit: `cargo test -p sda-app --test present_test` and `cargo clippy -p sda-app --all-targets -- -D warnings`.

## Review Focus

1. The live presentation has another slide count than the thumbnails of the selected hymn. Expected: the hymn is treated as not live. The preview does not follow and a click only previews. The test is in task 1.
2. The operator picks the live hymn in the list while it is on slide 3. Expected: the preview lands on slide 3 and not on slide 1. The test is in task 1.
3. Enter on the selected live hymn. Expected: the projector stays on its slide and no transition runs. The test is in task 2.
4. A Bible selection is live and a hymn is selected. Expected: a thumbnail click only previews. The test is in task 2.

---

### Task 1: The preview follows the live slide

**Files:**
- Modify: `crates/sda-app/src/state/present.rs`
- Modify: `crates/sda-app/src/app.rs:352` where `program::one_sound(self)` runs
- Test: `crates/sda-app/tests/present_test.rs`

**Interfaces:**
- Consumes: `present::selected_hymn(app: &App) -> Option<(usize, &Hymn)>`. `app.live.present.source` of type `sda_core::present::Source`. `app.live.present.index`.
- Produces: `pub fn live_is_selected(app: &App) -> bool` and `pub fn follow_live(app: &mut App)` in `state/present.rs`. Task 2 uses `live_is_selected`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_preview_follows_the_live_slide_of_the_selected_hymn() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::LiveJump(3));
    assert_eq!(app.present.preview_slide, 2);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.present.preview_slide, 1);
}

#[test]
fn a_live_move_leaves_the_preview_of_another_hymn_alone() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Search("356".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 2);
    assert_eq!(app.present.preview_slide, 1);
}

#[test]
fn selecting_the_live_hymn_lands_on_its_live_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveJump(3));
    let _ = app.update(Msg::Search("356".into()));
    assert_eq!(app.present.preview_slide, 0);
    let _ = app.update(Msg::Search("150".into()));
    assert_eq!(app.present.preview_slide, 2);
}

#[test]
fn a_hymn_with_another_live_slide_count_is_not_live_on_the_tab() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let mut slides = app.live.present.slides.clone();
    slides.extend(slides.clone());
    let last = slides.len();
    let index = app.live.present.index;
    app.live.replace_slides(slides, index);
    let _ = app.update(Msg::LiveJump(last));
    assert_eq!(app.live.present.index, last - 1);
    assert_eq!(app.present.preview_slide, 0);
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.live.present.index, last - 1);
    let _ = Simulator::new(app.view_operator());
}
```

- [ ] **Step 2: Run the tests and see them fail**

Run: `cargo test -p sda-app --test present_test -- follows_the_live selecting_the_live another_live_slide_count another_hymn_alone`
Expected: `the_preview_follows_the_live_slide_of_the_selected_hymn` and `selecting_the_live_hymn_lands_on_its_live_slide` FAIL on the `preview_slide` asserts. The other two pass today and guard the rule.

- [ ] **Step 3: Add `live_is_selected` and `follow_live` to `state/present.rs`**

`pub fn live_is_selected(app: &App) -> bool` is true when `app.live.present.source` is `Source::Hymn(path)`, `selected_hymn(app)` has that same path and `app.live.present.slides.len()` equals `hymn.slides.len()`. That is the count the thumbnail strip in `view/present.rs` `thumbs` draws.

`pub fn follow_live(app: &mut App)` sets `app.present.preview_slide = app.live.present.index` when `live_is_selected(app)` holds. It does nothing else.

- [ ] **Step 4: Call it after every update**

In `App::update` in `app.rs` call `present::follow_live(self)` on the line before `program::one_sound(self)`. One call site covers the keys and the Live strip and the program and a change of the selection.

- [ ] **Step 5: Run the tests and see them pass**

Run: `cargo test -p sda-app --test present_test`
Expected: PASS for the whole file.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app/src/state/present.rs crates/sda-app/src/app.rs crates/sda-app/tests/present_test.rs
git commit -m "feat(hymns): the preview follows the live slide"
```

### Task 2: A click on a slide of the live hymn puts it live

**Files:**
- Modify: `crates/sda-app/src/app.rs:389` the arm `Msg::PreviewSlide(i)`
- Test: `crates/sda-app/tests/present_test.rs`
- Test: `crates/sda-app/tests/program_hymn_test.rs`
- Modify: `CLAUDE.md` section UI conventions
- Modify: `CHANGELOG.md`

**Interfaces:**
- Consumes: `present::live_is_selected(app: &App) -> bool` from task 1. `LiveState::jump(&mut self, n: usize)` with `n` counted from 1. `App::after_live_move(&mut self) -> Task<Msg>`.
- Produces: nothing for later plans.

- [ ] **Step 1: Write the failing tests in `present_test.rs`**

```rust
#[test]
fn a_click_on_a_slide_of_the_live_hymn_moves_the_projector() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::PreviewSlide(2));
    assert_eq!(app.live.present.index, 2);
    assert_eq!(app.present.preview_slide, 2);
}

#[test]
fn a_click_on_a_slide_of_a_hymn_that_is_not_live_only_previews() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Search("356".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.present.preview_slide, 1);
    assert_eq!(app.live.present, before);
}

#[test]
fn a_click_on_a_slide_with_nothing_live_only_previews() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.present.preview_slide, 1);
    assert!(!app.live.present.is_loaded());
}

#[test]
fn enter_on_the_live_hymn_keeps_its_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveJump(3));
    app.live.started = None;
    let _ = app.update(Msg::GoLive);
    assert_eq!(app.live.present.index, 2);
    assert!(app.live.started.is_none(), "no transition runs again");
    let _ = app.update(Msg::GoLiveAt(0));
    assert_eq!(app.live.present.index, 0, "another slide still goes live");
}
```

- [ ] **Step 2: Write the failing tests in `program_hymn_test.rs`**

Use the helpers of that file: `fixture`, `point_of`, `open_with` and `v`.

```rust
#[test]
fn a_hymn_live_from_a_point_is_live_on_the_hymns_tab_too() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    open_with(&mut app, vec![point_of(&h)]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::PreviewSlide(2));
    assert_eq!(app.live.present.index, 2);
    assert!(app.live.present.point.is_some());
}

#[test]
fn a_thumbnail_click_with_a_bible_point_live_only_previews() {
    let mut app = App::for_test();
    open_with(&mut app, vec![bible_point()]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let before = app.live.present.clone();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.live.present, before);
}
```

`bible_point()` is a `Point::Bible` of the fixture Bible. Copy the way `program_bible_test.rs` builds one and loads its version. If that setup needs more than a few lines put this one test in `program_bible_test.rs`.

- [ ] **Step 3: Run the tests and see them fail**

Run: `cargo test -p sda-app --test present_test --test program_hymn_test`
Expected: `a_click_on_a_slide_of_the_live_hymn_moves_the_projector` and `a_hymn_live_from_a_point_is_live_on_the_hymns_tab_too` FAIL on the `live.present.index` assert. `enter_on_the_live_hymn_keeps_its_slide` FAILS on the `started` assert. The three only previews tests guard the rule.

- [ ] **Step 4: Change the arm `Msg::PreviewSlide(i)` in `app.rs`**

Keep `self.present.preview_slide = i`. Then when `present::live_is_selected(self)` holds call `self.live.jump(i + 1)` and return `self.after_live_move()`. This is the rule of `ProgramMsg::PreviewPage` in `state/program.rs`.

- [ ] **Step 5: Make Go Live on the live slide do nothing**

In the arms `Msg::GoLive` and `Msg::GoLiveAt(i)` return `Task::none()` when `present::live_is_selected(self)` holds and the wanted slide is `self.live.present.index`. Every other case goes live as today.

- [ ] **Step 6: Run the tests and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 7: Update the docs**

In `CLAUDE.md` under UI conventions add one bullet: while the selected hymn is the live hymn the Hymns preview follows the live slide through `present::follow_live` and a thumbnail click jumps the live slide. A click on a hymn that is not live only previews. In `CHANGELOG.md` add the two changes under the unreleased section.

- [ ] **Step 8: Run clippy and commit**

Run: `cargo clippy -p sda-app --all-targets -- -D warnings`
Expected: no warnings.

```bash
git add crates/sda-app CLAUDE.md CHANGELOG.md
git commit -m "feat(hymns): a click on a slide of the live hymn puts it live"
```

### Task 3: The operator sees which slide is live and what a click does

**Files:**
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-core/tests/i18n_test.rs:60`
- Modify: `crates/sda-app/src/view/present.rs` the Preview head and `thumbs` at lines 289 to 347
- Modify: `crates/sda-app/src/ui_theme.rs` `tile`
- Test: `crates/sda-app/tests/present_test.rs`

**Interfaces:**
- Consumes: `present::live_is_selected` from task 1. `ui_theme::live_tag`, `ui_theme::tile_label`, `Strings.program_live_slide_fmt`, `Strings.live`.
- Produces: `Strings.hymn_live_hint`. The text is in the UX spec section Hymns tab.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_hymns_tab_says_when_a_click_shows_the_slide() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let hint = app.core.strings.hymn_live_hint.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_err(), "no hint before the hymn is live");
    let _ = app.update(Msg::GoLive);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_ok());
    let _ = app.update(Msg::Search("356".into()));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_err(), "no hint on another hymn");
}

#[test]
fn the_preview_head_keeps_its_height_when_the_hymn_goes_live() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let before = thumbs_top(&app);
    let _ = app.update(Msg::GoLive);
    assert_eq!(thumbs_top(&app), before);
}
```

`thumbs_top` gives the y of the first thumbnail. Give the thumbnail strip a container id and read its bounds from the simulator the way `hymnals_test.rs` finds widgets by id. If the simulator gives no bounds drop this test and check the height by hand in step 5.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test present_test -- says_when keeps_its_height`
Expected: no compile until the string exists. Then the first test FAILS.

- [ ] **Step 3: Add the string and raise the count in `i18n_test.rs` by one**

- [ ] **Step 4: Draw the cues in `view/present.rs`**

Follow the UX spec section Hymns tab. In short: while `live_is_selected` holds the Preview head shows the `live_tag` and the hint with the live slide number, the tile of the live slide carries a `live_tag` in its top right corner, and a hovered tile gets the accent border at half strength. With blank on the head tag reads Blank. The head row has the same height in both modes.

- [ ] **Step 5: Run the tests, then look at it**

Run: `cargo test -p sda-app --test present_test --test views_test` and `cargo test -p sda-core --test i18n_test`
Expected: PASS.

Run `cargo run -p sda-app` with the real hymnals of this Mac. Put a hymn live. Check each row of the states table of the UX spec: the tag moves with Left and Right on the same frame, a click on a tile moves the projector, another hymn shows no tag, a hymn with more than twelve slides shows the live slide number in the head, nothing shifts when the hymn goes live.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(hymns): mark the live slide and say what a click does"
```
