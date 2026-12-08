# Continuous Bible Reading Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** Next on the last live verse shows the following verse and keeps going into the next chapter. It works for a selection from the Bible tab and for a Bible point of a program. Once a verse of the shown chapter is live a click on another verse puts it live.

**Architecture:** The live state gains a `Reading`. It pins the Bible that went live, the book and the chapter of every live slide. `bible::read_on` runs when Next is pressed on the last slide or Prev on the first one. It asks the core for the next verse with text, builds one slide for it with the existing `slides_for`, and adds it to the live presentation. So the presentation grows by one slide per step and Prev walks back through what was read. The core finds the next verse in `bible::next_verse` and `bible::prev_verse`. The Bible tab reads the `Reading` to mark the live verse, to follow it into the next chapter and to decide what a click does.

**Tech Stack:** Rust 1.88. Iced 0.14. `iced_test` simulator tests.

**Spec:** `docs/superpowers/specs/2026-12-08-issue-17-requirements.md` section Plan B. Issue 17 items 4, 5 and 8. The look and the states are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` section Bible tab.

## Global Constraints

* One verse per step. It stands alone on its slide.
* A step crosses into the next chapter of the same book. It stops at the last verse with text of the book. Prev stops at the first one.
* A verse with no text and a chapter with no verse are skipped. They never show as an empty slide.
* The saved program point is never changed by reading on. `save_open` must not write.
* Next point and Previous point work as today after any number of steps.
* The version that went live keeps being read. A version switch on the Bible tab must not change the text of the next step.
* Extra versions follow today's rule through `slides_for`. The subtitle names the versions on the slide that is on screen.
* Blank stays as it is across a step. A step runs the normal slide transition.
* The number keys 1 to 9 and the slide counter work over the slides read so far.
* Stepping and a click in live mode write nothing to the verse history.
* A click selects as today while no verse of the shown chapter is live.
* A press that turns into a drag never presents. Shift click never presents.
* Cmd click on macOS and Ctrl click elsewhere toggles the verse in the selection in live mode and never presents. So the operator can still pick single verses while a chapter is live.
* A click that presents makes the clicked verse the selection and the anchor. So the selection fill and the live mark agree and a Shift click ranges from it.
* One new string `bible_live_hint_fmt` in all three languages. Its `{}` is Cmd on macOS and Ctrl elsewhere. The count in `i18n_test.rs` goes up by one.
* Each new test must fail on the code of commit `ed26989` unless the step says it is a guard.
* Checks before each commit: `cargo test -p sda-core --test bible_test` and `cargo test -p sda-app --test bible_test --test program_bible_test` and `cargo clippy --workspace --all-targets -- -D warnings`.

## What the operator sees

| Moment | Projector | Live strip | Verses pane of the Bible tab |
|---|---|---|---|
| A selection goes live | first slide of the selection | reference of the selection and 1 / 3 | live verses carry the live mark |
| Next inside the selection | next slide | 2 / 3 | mark moves |
| Next on the last slide | the following verse alone | reference of that verse and 4 / 4 | mark moves and the pane scrolls to it |
| Next on the last verse of a chapter | verse 1 of the next chapter | reference in the new chapter | the pane opens the new chapter if it showed the live one |
| Next on the last verse of the book | no change | no change | no change |
| Prev after reading on | the slide before | reference of that slide | mark moves back |
| Prev on the first slide | the verse before alone | reference of that verse and 1 / 5 | mark moves and the pane follows |
| Click on a verse while its chapter is live | that verse alone | reference of that verse and 1 / 1 | mark moves and the selection becomes that verse |
| Cmd or Ctrl click on a verse while its chapter is live | no change | no change | the verse is toggled in the selection |
| Click on a verse while nothing of the chapter is live | no change | no change | the verse is selected as today |

## Review Focus

1. An extra version has another verse count in the next chapter. Expected: the step shows the main version alone and the subtitle drops the extra. The test is in task 3.
2. The operator switches the version on the Bible tab while reading on. Expected: the next step still reads the version that went live. The test is in task 3.
3. A selection with a gap such as verses 16 and 18. Expected: Next after 18 gives 19 and Prev before 16 gives 15. The slides of the selection keep their own verses. The test is in task 3.
4. A theme change while reading past a Bible point. Expected: the read slides stay and the next step still works. The test is in task 4.
5. The operator looks at another chapter while the reading crosses a chapter. Expected: the pane does not move. The test is in task 5.
6. A click on the verse that is already alone on the projector. Expected: nothing happens and no transition runs. The test is in task 6.
7. A press on a verse and a release outside the pane with no other verse entered. Expected: it counts as a click. The test is in task 6.

---

### Task 1: The core finds the next and the previous verse

**Files:**
- Modify: `crates/sda-core/src/bible/mod.rs`
- Test: `crates/sda-core/tests/bible_test.rs`

**Interfaces:**
- Produces in `sda_core::bible`:
  `pub fn next_verse(b: &Bible, book: usize, chapter: u32, verse: u32) -> Option<(u32, u32)>`
  `pub fn prev_verse(b: &Bible, book: usize, chapter: u32, verse: u32) -> Option<(u32, u32)>`
  Each gives the chapter and the verse number of the nearest verse with text in the same book. `None` at the end or the start of the book and for a book out of range. Chapters and verses count from 1.

- [ ] **Step 1: Write the failing tests**

The fixture `bible_nt.json` has Matthew at book 39 with three chapters. Chapter 1 has verses 1 and 3 with text and an empty verse 2. Chapter 2 has no verse. Chapter 3 has one verse. Revelation is book 65 with one chapter of one verse. Load it with the helper the file already uses for this fixture.

```rust
#[test]
fn next_verse_skips_empty_verses_and_empty_chapters() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 1, 1), Some((1, 3)));
    assert_eq!(next_verse(&b, 39, 1, 3), Some((3, 1)));
}

#[test]
fn next_verse_stops_at_the_end_of_the_book() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 3, 1), None);
    assert_eq!(next_verse(&b, 65, 1, 1), None);
    assert_eq!(next_verse(&b, 99, 1, 1), None);
}

#[test]
fn prev_verse_mirrors_next_verse() {
    let b = nt();
    assert_eq!(prev_verse(&b, 39, 3, 1), Some((1, 3)));
    assert_eq!(prev_verse(&b, 39, 1, 3), Some((1, 1)));
    assert_eq!(prev_verse(&b, 39, 1, 1), None);
}

#[test]
fn a_verse_number_past_the_chapter_still_finds_the_next_chapter() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 1, 50), Some((3, 1)));
    assert_eq!(prev_verse(&b, 39, 3, 0), Some((1, 3)));
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test bible_test -- next_verse prev_verse past_the_chapter`
Expected: no compile until the two functions exist.

- [ ] **Step 3: Write `next_verse` and `prev_verse` in `bible/mod.rs`**

Walk `b.books[book].chapters`. A verse counts when its string is not empty after `trim`. Put the two functions next to `verses`.

- [ ] **Step 4: Run and see them pass**

Run: `cargo test -p sda-core --test bible_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-core
git commit -m "feat(bible): next and previous verse with text inside a book"
```

### Task 2: The live state can hold a reading and grow by a slide

**Files:**
- Modify: `crates/sda-app/src/state/live.rs`

**Interfaces:**
- Produces in `state/live.rs`:

```rust
/// What a live Bible presentation reads from. One chapter per live slide.
pub struct Reading {
    pub bible: Arc<Bible>,
    pub book: usize,
    /// The chapter of each slide of `present.slides`, same order and length.
    pub chapters: Vec<u32>,
    /// A step was taken. From then on the title names the slide on screen.
    pub stepped: bool,
    /// The chapter of the slide that was on screen after the last move.
    pub seen_chapter: u32,
    /// How many slides were added in front of the first slide that went live.
    pub before: usize,
}
```

  `pub reading: Option<Reading>` on `LiveState`.
  `pub fn read(&mut self, bible: Arc<Bible>, book: usize, chapter: u32)` sets a `Reading` for the presentation that is live now. Every slide gets `chapter`.
  `pub fn append(&mut self, slide: SlideContent, chapter: u32)` adds the slide at the end, moves to it and runs the transition.
  `pub fn prepend(&mut self, slide: SlideContent, chapter: u32)` adds the slide in front, shows it and runs the transition. It adds 1 to `before`.
- Rules: `go`, `go_deck`, `stop` and `replace_slides` set `reading` to `None`. `append` and `prepend` do nothing when `reading` is `None`.

- [ ] **Step 1: Write the failing unit tests in the test module of `live.rs`**

```rust
fn verse(n: u32) -> SlideContent {
    SlideContent::Verses {
        reference: format!("X 1:{n}"),
        verses: vec![(n, "t".into())],
        stacked: false,
    }
}

fn reading_live() -> LiveState {
    let mut live = LiveState::default();
    live.go(Presentation {
        slides: vec![verse(3), verse(4)],
        ..Presentation::default()
    });
    live.read(Arc::new(Bible::default()), 0, 1);
    live
}

#[test]
fn append_adds_a_slide_at_the_end_and_shows_it_with_a_transition() {
    let mut live = reading_live();
    live.next();
    live.started = None;
    live.append(verse(5), 1);
    assert_eq!(live.present.slides.len(), 3);
    assert_eq!(live.present.index, 2);
    assert_eq!(live.present.current(), Some(&verse(5)));
    assert_eq!(live.outgoing, Some(verse(4)));
    assert!(live.started.is_some());
    assert_eq!(live.reading.as_ref().unwrap().chapters, [1, 1, 1]);
}

#[test]
fn prepend_adds_a_slide_in_front_and_shows_it_with_a_transition() {
    let mut live = reading_live();
    live.started = None;
    live.prepend(verse(2), 1);
    assert_eq!(live.present.index, 0);
    assert_eq!(live.present.current(), Some(&verse(2)));
    assert_eq!(live.present.slides[1], verse(3));
    assert_eq!(live.outgoing, Some(verse(3)));
    assert!(live.started.is_some());
    let r = live.reading.as_ref().unwrap();
    assert_eq!((r.before, r.chapters.len()), (1, 3));
}

#[test]
fn a_new_presentation_and_stop_drop_the_reading() {
    let mut live = reading_live();
    live.go(Presentation { slides: vec![verse(1)], ..Presentation::default() });
    assert!(live.reading.is_none());
    let mut live = reading_live();
    live.stop();
    assert!(live.reading.is_none());
    let mut live = reading_live();
    live.replace_slides(vec![verse(9)], 0);
    assert!(live.reading.is_none());
}
```

If `LiveState` or `Bible` has no `Default` build them the way the existing tests of the crate do.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --lib live`
Expected: no compile until `Reading` exists.

- [ ] **Step 3: Write `Reading`, `read`, `append` and `prepend`**

`append` pushes the slide and the chapter and then calls `self.next()`. `prepend` takes `snapshot`, inserts the slide and the chapter at 0, calls `clear_cache` since every slide index moved, and calls `step` with the snapshot. Both set `stepped`.

- [ ] **Step 4: Run and see them pass**

Run: `cargo test -p sda-app --lib live`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-app/src/state/live.rs
git commit -m "feat(live): a reading that grows by one slide"
```

### Task 3: Next and Prev read on from the Bible tab

**Files:**
- Modify: `crates/sda-app/src/state/bible.rs` in `present` near line 410 plus two new functions
- Modify: `crates/sda-app/src/app.rs:459-479` the arms `LiveNext`, `LiveSpace`, `LivePrev` and `after_live_move` at line 343
- Test: `crates/sda-app/tests/bible_test.rs`

**Interfaces:**
- Consumes: `bible::next_verse`, `bible::prev_verse` from task 1. `LiveState::read`, `append`, `prepend` and `Reading` from task 2. `slides_for(app: &App, main: &Bible, r: &Reference, picked: &[u32]) -> Vec<SlideContent>`. `subtitle_for(app: &App, main: &Bible, r: &Reference) -> String`.
- Produces in `state/bible.rs`:
  `pub fn read_on(app: &mut App, forward: bool) -> bool`. True when it added a slide. It acts only when a `Reading` exists, its `chapters` are as long as the live slides, and the live slide is the last one for forward or the first one for backward.
  `pub fn after_live_move(app: &mut App)`. Runs after every live move. With a `Reading` that has `stepped` it sets `live.present.title` to the `reference` of the slide on screen and `live.present.subtitle` to `subtitle_for` of that chapter.

- [ ] **Step 1: Write the failing tests in `bible_test.rs`**

`app()` loads `bible_mini.json`. John is book 42 and its chapter 3 has 18 verses. `nt_app()` loads `bible_nt.json`.

```rust
fn m(msg: BibleMsg) -> Msg {
    Msg::Bible(msg)
}

fn live_verses(app: &App) -> Vec<u32> {
    match app.live.present.current() {
        Some(SlideContent::Verses { verses, .. }) => verses.iter().map(|(n, _)| *n).collect(),
        _ => Vec::new(),
    }
}

/// John 3 with `verses` selected and live.
fn john3_live(verses: &[u32]) -> App {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    for n in verses {
        let _ = app.update(m(BibleMsg::Press(*n)));
        let _ = app.update(m(BibleMsg::Release));
    }
    let _ = app.update(m(BibleMsg::Present));
    app
}

#[test]
fn next_on_the_last_live_verse_shows_the_following_verse_alone() {
    let mut app = john3_live(&[15, 16]);
    let last = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(last));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(app.live.present.slides.len(), last + 1);
    assert_eq!(app.live.present.index, last);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [18]);
}

#[test]
fn space_reads_on_like_next() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LiveSpace);
    assert_eq!(live_verses(&app), [17]);
}

#[test]
fn next_stops_at_the_last_verse_of_the_book() {
    let mut app = john3_live(&[18]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present, before);
}

#[test]
fn prev_on_the_first_live_verse_shows_the_verse_before() {
    let mut app = john3_live(&[16]);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slides.len(), 2);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [16]);
}

#[test]
fn a_selection_with_a_gap_reads_on_from_its_ends() {
    let mut app = john3_live(&[14, 16]);
    let own: Vec<SlideContent> = app.live.present.slides.clone();
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [13]);
    let last = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(last));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    let n = app.live.present.slides.len();
    assert_eq!(&app.live.present.slides[1..n - 1], &own[..]);
}

#[test]
fn the_title_names_the_verse_on_screen_once_reading_on() {
    let mut app = john3_live(&[16]);
    let first = app.live.present.title.clone();
    let _ = app.update(Msg::LiveNext);
    assert_ne!(app.live.present.title, first);
    assert!(app.live.present.title.ends_with("17"));
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.title, first);
}

#[test]
fn reading_on_crosses_an_empty_verse_and_an_empty_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(1)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [3]);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [1]);
    assert_eq!(app.live.reading.as_ref().unwrap().chapters.last(), Some(&3));
    assert!(app.live.present.title.contains("3"));
    let len = app.live.present.slides.len();
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.slides.len(), len);
}

#[test]
fn reading_on_keeps_blank_and_writes_no_history() {
    let mut app = john3_live(&[16]);
    let rows = app.core.verse_history.len();
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(Msg::LiveNext);
    assert!(app.live.present.blank);
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(app.core.verse_history.len(), rows);
}

#[test]
fn a_version_switch_on_the_tab_does_not_change_what_is_read_next() {
    let mut app = john3_live(&[16]);
    app.bible.bible = Some(nt());
    app.bible.version = Some("sq_x".into());
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
}

#[test]
fn a_hymn_does_not_read_on() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let n = app.live.present.slides.len();
    let _ = app.update(Msg::LiveJump(n));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.slides.len(), n);
    assert!(app.live.reading.is_none());
}
```

Add one more test for the extra version of review focus 1. Build the main and one extra version the way the existing test of `shown_extras` near line 995 does, with an extra whose chapter 3 of Matthew has another verse count. Assert that the slide after the step is not `stacked` and that `live.present.subtitle` no longer names the extra.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test bible_test -- next_on prev_on space_reads gap title_names crosses keeps_blank version_switch`
Expected: FAIL on the first `live_verses` assert of each. `next_stops_at_the_last_verse_of_the_book` and `a_hymn_does_not_read_on` pass today and guard the rule.

- [ ] **Step 3: Start a reading in `bible::present`**

After `app.live.go(...)` call `app.live.read(b.clone(), app.bible.book, app.bible.chapter)`.

- [ ] **Step 4: Write `read_on` and `after_live_move` in `state/bible.rs`**

Forward takes the chapter of the last slide and the highest verse number on it. Backward takes the chapter of the first slide and its lowest verse number. The slide comes from `slides_for(app, &bible, &r, &[verse])` with `r` naming that one verse. Take its first slide. Call `append` or `prepend`. Return false when the core gives `None` or `slides_for` gives nothing.

- [ ] **Step 5: Call them from `app.rs`**

In `LiveNext` and in the `None => self.live.next()` arm of `LiveSpace` run `self.live.next()` only when `bible::read_on(self, true)` is false. In `LivePrev` do the same with `false` and `self.live.prev()`. In `after_live_move` call `bible::after_live_move(self)` first.

- [ ] **Step 6: Run and see them pass**

Run: `cargo test -p sda-app --test bible_test`
Expected: PASS for the whole file.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-app
git commit -m "feat(bible): Next and Prev read on past the live verses"
```

### Task 4: A Bible point of a program reads on

**Files:**
- Modify: `crates/sda-app/src/state/program.rs` in `go_live` near line 1528 and `follow_live` at line 1136
- Test: `crates/sda-app/tests/program_bible_test.rs`

**Interfaces:**
- Consumes: `LiveState::read` from task 2. `bible::read_on` from task 3. `bible_for(app, version)`.
- Produces: nothing for later tasks.

- [ ] **Step 1: Write the failing tests in `program_bible_test.rs`**

Use the helpers of the file at lines 24 to 43 and the setup of the test at line 145. The program holds a Bible point for John 3 verse 16 of the fixture and one more ready point after it.

```rust
#[test]
fn a_bible_point_reads_on_past_its_verses() {
    let mut app = with_john_3_16_and_a_second_point();
    let saved = app.program.deck.items()[0].point.clone();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert!(app.live.present.point.is_some());
    assert_eq!(app.program.deck.items()[0].point, saved);
    assert_eq!(app.program.deck.items()[0].slides.len(), 1);
}

#[test]
fn the_program_preview_stays_on_the_point_while_the_live_reads_on() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.program.selected, Some(0));
    assert_eq!(app.program.preview_page, 0);
    assert!(program::preview_slide(&app).is_some());
    let _ = app.update(Msg::LivePrev);
    let _ = app.update(Msg::LivePrev);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(app.program.preview_page, 0);
}

#[test]
fn next_point_still_goes_to_the_next_point_after_reading_on() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(program::live_item(&app), Some(1));
    assert!(app.live.reading.is_none() || app.live.present.index == 0);
}

#[test]
fn reading_on_does_not_save_the_program() {
    let mut app = with_john_3_16_and_a_second_point();
    let file = program_file(&app);
    let before = std::fs::metadata(&file).unwrap().modified().unwrap();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);
}

#[test]
fn a_theme_change_keeps_what_was_read() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    change_theme(&mut app);
    assert_eq!(live_verses(&app), [17]);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [18]);
}
```

`change_theme` does what the test at lines 364 to 384 does. `program_file` gives the path of the open program in the `programs` dir. Add a test for a point of a version that is not the main one from the setup at lines 225 to 247 and assert that the step reads that version.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test program_bible_test -- reads_on preview_stays next_point_still does_not_save theme_change_keeps`
Expected: FAIL on the first `live_verses` assert. `reading_on_does_not_save_the_program` fails the same way before the step and guards the rule after it.

- [ ] **Step 3: Start a reading in `program::go_live`**

In the Bible arm near line 1485 keep `b`, `book` and `chapter`. After `app.live.go_deck(p, player)` near line 1529 call `app.live.read(b, book, chapter)` for a Bible point.

- [ ] **Step 4: Keep the Program preview on the point in `follow_live`**

With a `Reading` the page is `live index` minus `reading.before` clamped to the slides of the item. Without one it is the live index as today.

- [ ] **Step 5: Run and see them pass**

Run: `cargo test -p sda-app --test program_bible_test --test program_test --test program_live_test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app
git commit -m "feat(program): a Bible point reads on past its verses"
```

### Task 5: The verses pane marks the live verse and follows it

**Files:**
- Modify: `crates/sda-app/src/state/bible.rs` the `BibleState` struct and `after_live_move`
- Modify: `crates/sda-app/src/view/bible.rs:376-415` the verse rows and the scrollable
- Modify: `crates/sda-app/src/ui_theme.rs` a new style `verse_bar` next to `verse_row` at line 685
- Test: `crates/sda-app/tests/bible_test.rs`

**Interfaces:**
- Consumes: `Reading` and `after_live_move` from tasks 2 and 3.
- Produces in `state/bible.rs`:
  `pub fn chapter_is_live(app: &App) -> bool`. True when a `Reading` exists, its Bible has the code of the main Bible of the tab, its book is the shown book and the chapter of the live slide is the shown chapter.
  `pub fn live_verses(app: &App) -> Vec<u32>`. The verse numbers on the live slide when `chapter_is_live` holds. Empty otherwise.
  `pub scroll: scrollable::Id` on `BibleState` for the verses list.
  `ui_theme::verse_bar(live: bool)`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_pane_knows_the_live_verses_of_the_shown_chapter() {
    let mut app = john3_live(&[15, 16]);
    assert!(bible::chapter_is_live(&app));
    assert_eq!(bible::live_verses(&app), live_verses(&app));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(bible::live_verses(&app), live_verses(&app));
    app.bible.chapter = 2;
    assert!(!bible::chapter_is_live(&app));
    assert!(bible::live_verses(&app).is_empty());
}

#[test]
fn nothing_is_marked_for_a_hymn_or_another_version() {
    let mut app = john3_live(&[16]);
    app.bible.bible = Some(nt());
    assert!(!bible::chapter_is_live(&app));
    let mut app = app_with_a_live_hymn();
    app.bible.book = 42;
    app.bible.chapter = 3;
    assert!(!bible::chapter_is_live(&app));
}

#[test]
fn the_pane_follows_the_reading_into_the_next_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.bible.chapter, 3);
    assert!(app.bible.selected.is_empty());
    assert_eq!(bible::live_verses(&app), [1]);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.bible.chapter, 1);
}

#[test]
fn the_pane_stays_when_the_operator_looks_at_another_chapter() {
    let mut app = nt_app();
    app.bible.book = 39;
    app.bible.chapter = 1;
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Release));
    let _ = app.update(m(BibleMsg::Present));
    app.bible.book = 40;
    app.bible.chapter = 1;
    let _ = app.update(Msg::LiveNext);
    assert_eq!((app.bible.book, app.bible.chapter), (40, 1));
}
```

`app_with_a_live_hymn` is `app()` plus `Msg::Search("150")` and `Msg::GoLive`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test bible_test -- the_pane nothing_is_marked`
Expected: no compile until `chapter_is_live` and `live_verses` exist. Then the follow test FAILS on `app.bible.chapter`.

- [ ] **Step 3: Write `chapter_is_live` and `live_verses`**

- [ ] **Step 4: Follow the chapter in `after_live_move`**

Read the chapter of the live slide. When it differs from `reading.seen_chapter` and the tab shows the same Bible, the same book and `seen_chapter`, set `app.bible.chapter` to the new chapter, clear `selected` and `anchor` and call `selection_changed`. Then store the new chapter in `seen_chapter`. Return a task that snaps the verses list. With the live chapter on screen the offset is the place of the first live verse in `chapter_verses` over the count minus one, the way `present::snap_to_selection` does it for hymns. `after_live_move` now returns `Task<Msg>` and `App::after_live_move` batches it.

Add this comment at the snap: `// shortcut: rows have unequal heights so the offset is approximate, measure the rows if operators report a verse out of view`.

- [ ] **Step 5: Draw the mark**

In `view/bible.rs` give the scrollable the id `st.scroll`. Follow the UX spec section Bible tab. In short: every verse row has a 3 point bar inside its left padding. The bar is transparent unless the verse is in `live_verses`, so a row never moves when it goes live. A live verse has the bar and its number in the accent color. The selection fill is unchanged, so a verse can be selected and live at once.

- [ ] **Step 6: Run and see them pass**

Run: `cargo test -p sda-app --test bible_test --test views_test`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-app
git commit -m "feat(bible): the verses pane marks and follows the live verse"
```

### Task 6: A click on a verse of the live chapter puts it live

**Files:**
- Modify: `crates/sda-app/src/state/bible.rs` the `BibleState` struct and the arms `Press`, `Enter`, `Release` at lines 732 to 752
- Modify: `crates/sda-app/src/view/bible.rs` the verses pane header
- Test: `crates/sda-app/tests/bible_test.rs`

**Interfaces:**
- Consumes: `chapter_is_live` from task 5. `slides_for`, `subtitle_for`, `LiveState::read`.
- Produces: `pub pressed: Option<u32>` on `BibleState`. The verse of a press that may still become a click to present.

- [ ] **Step 1: Write the failing tests**

```rust
fn click(app: &mut App, n: u32) {
    let _ = app.update(m(BibleMsg::Press(n)));
    let _ = app.update(m(BibleMsg::Release));
}

#[test]
fn a_click_on_a_verse_of_the_live_chapter_puts_it_live() {
    let mut app = john3_live(&[16]);
    let rows = app.core.verse_history.len();
    click(&mut app, 5);
    assert_eq!(live_verses(&app), [5]);
    assert_eq!(app.live.present.slides.len(), 1);
    assert!(app.live.present.title.ends_with("5"));
    assert_eq!(app.bible.selected.iter().copied().collect::<Vec<_>>(), [5]);
    assert_eq!(app.bible.anchor, Some(5));
    assert_eq!(app.core.verse_history.len(), rows);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [6]);
}

#[test]
fn a_click_selects_while_nothing_of_the_chapter_is_live() {
    let mut app = app();
    app.bible.book = 42;
    app.bible.chapter = 3;
    click(&mut app, 5);
    assert!(app.bible.selected.contains(&5));
    assert!(!app.live.present.is_loaded());
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    app.bible.book = 0;
    app.bible.chapter = 1;
    click(&mut app, 1);
    assert!(app.bible.selected.contains(&1));
    assert_eq!(app.live.present, before);
}

#[test]
fn a_drag_in_the_live_chapter_selects_a_range_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(m(BibleMsg::Press(3)));
    let _ = app.update(m(BibleMsg::Enter(5)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(app.live.present, before);
    for n in [3, 4, 5, 16] {
        assert!(app.bible.selected.contains(&n), "{n}");
    }
    let _ = app.update(m(BibleMsg::Present));
    assert_eq!(app.live.present.slides.iter().map(count_verses).sum::<usize>(), 4);
}

#[test]
fn a_command_click_in_the_live_chapter_selects_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Modifiers(iced::keyboard::Modifiers::COMMAND));
    click(&mut app, 5);
    assert_eq!(app.live.present, before);
    assert!(app.bible.selected.contains(&5));
    click(&mut app, 5);
    assert!(!app.bible.selected.contains(&5));
    assert_eq!(app.live.present, before);
}

#[test]
fn the_verses_pane_says_when_a_click_shows_the_verse() {
    let mut app = john3_live(&[16]);
    let key = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
    let hint = app.core.strings.bible_live_hint_fmt.replace("{}", key);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_ok());
    app.bible.chapter = 2;
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(hint.as_str()).is_err());
}

#[test]
fn a_shift_click_in_the_live_chapter_extends_the_selection_and_never_presents() {
    let mut app = john3_live(&[16]);
    let before = app.live.present.clone();
    let _ = app.update(Msg::Modifiers(iced::keyboard::Modifiers::SHIFT));
    click(&mut app, 18);
    assert_eq!(app.live.present, before);
    assert!(app.bible.selected.contains(&17));
}

#[test]
fn a_click_on_the_verse_that_is_alone_on_screen_does_nothing() {
    let mut app = john3_live(&[16]);
    app.live.started = None;
    click(&mut app, 16);
    assert!(app.live.started.is_none());
    assert_eq!(live_verses(&app), [16]);
}

#[test]
fn a_press_released_with_no_other_verse_entered_is_a_click() {
    let mut app = john3_live(&[16]);
    let _ = app.update(m(BibleMsg::Press(7)));
    let _ = app.update(m(BibleMsg::Enter(7)));
    let _ = app.update(m(BibleMsg::Release));
    assert_eq!(live_verses(&app), [7]);
}

#[test]
fn a_click_while_a_program_bible_point_of_this_chapter_is_live_takes_over() {
    // In program_bible_test.rs with its helpers. The point is John 3:16.
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Tab(Tab::Bible));
    app.bible.book = 42;
    app.bible.chapter = 3;
    click(&mut app, 2);
    assert_eq!(live_verses(&app), [2]);
    assert!(app.live.present.point.is_none());
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(program::live_item(&app), Some(1));
}
```

`count_verses` gives the number of verses of a `SlideContent::Verses`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test bible_test --test program_bible_test -- click drag_in shift_click press_released`
Expected: FAIL. Today the click toggles verse 5 in the selection and the live state stays.

- [ ] **Step 3: Change `Press`, `Enter` and `Release`**

`Press(n)` with Shift is as today. `Press(n)` with the command modifier is as today in both modes, so it toggles the verse. `Press(n)` with no modifier while `chapter_is_live` holds does not toggle. It sets `pressed`, `anchor`, `drag_base` and `dragging`. Otherwise it is as today. `Enter(m)` while dragging with `pressed` set to another verse clears `pressed` and then calls `drag_to(m)`. `Enter` of the pressed verse itself changes nothing. `Release` clears `dragging` and takes `pressed`. With a verse in it and that verse not alone on the live slide it presents the verse and makes it the whole selection and the anchor: one slide from `slides_for`, a `Presentation` with the reference of that verse as title, `app.live.go` and `app.live.read`. It writes no history. It returns nothing while another version loads, the same guard as `present`.

- [ ] **Step 4: Tell the operator which mode a click is in**

Follow the UX spec section Bible tab. Add the string `bible_live_hint_fmt` with the three texts of that section and raise the count in `i18n_test.rs` by one. While `chapter_is_live` holds the header of the verses pane shows the `live_tag` and the hint. With blank on the tag reads Blank. In live mode a hovered row shows the bar at 40 percent. With Shift or the command modifier held it does not, since such a click only selects.

- [ ] **Step 5: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app
git commit -m "feat(bible): a click on a verse of the live chapter puts it live"
```

### Task 7: Check with the real Bibles and update the docs

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CHANGELOG.md`

- [ ] **Step 1: Check by hand with the Bibles on this Mac**

The installed versions are in `/Users/abelor/Library/Application Support/org.hymnal.HymnFinder/bibles`. Run `cargo run -p sda-app` and open the projector. Do each row and write the result in the pull request:

1. Psalm 117 verse 2 live and Next. Expected: Psalm 118 verse 1.
2. Jude verse 25 live and Next. Expected: no change.
3. Two versions on one slide and a step into a chapter where their verse counts differ. Expected: the main version alone and a subtitle without the extra.
4. Hold Right for five seconds in a long chapter. Expected: no stutter and the pane follows.
5. A Bible point in a program, three steps of Next, then Cmd Right. Expected: the next point goes live.
6. A click on five verses in a row in the live chapter. Expected: each shows at once with the transition of the theme.
7. Blank on and three steps. Expected: the projector stays black and the Live strip names the verse.

- [ ] **Step 2: Update the docs**

In `CLAUDE.md` under Bible data add the `Reading`, `read_on`, `next_verse` and the click rule. Under Keyboard change the Left and Right row to say that they read on for a Bible presentation. In the Program part change the sentence that says Right on the last slide stays on the point: a Bible point reads on. In `CHANGELOG.md` add the changes under the unreleased section.

- [ ] **Step 3: Run the full checks and commit**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS and no warnings.

```bash
git add CLAUDE.md CHANGELOG.md
git commit -m "docs: continuous Bible reading"
```
