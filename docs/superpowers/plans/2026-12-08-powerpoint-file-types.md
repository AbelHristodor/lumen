# PowerPoint File Types Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** The program accepts `.ppsx` and `.ppt` and `.pps` and `.odp` files next to `.pptx` and tells the operator in plain words when a file needs LibreOffice or PowerPoint.

**Architecture:** All five types stay `Kind::Pptx` so saved programs and older app versions keep working. `media::needs_converter` tells the three types the pptx reader cannot open. Such a point skips the text parse and goes straight to the page render of the as-is converter. With no converter the row carries an error and cannot go live. A new flag `Core.converter_checked` keeps the row calm until the converter check has ended. When a converter shows up later the waiting points load without a restart.

**Tech Stack:** Rust 1.88. Iced 0.14. `iced_test` simulator tests. LibreOffice or PowerPoint through `sda_core::asis`.

**Spec:** `docs/superpowers/specs/2026-12-08-issue-17-requirements.md` section Plan G. Issue 17 item 7. The look and the states are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` section PowerPoint row with no converter.

## Global Constraints

* No new `Kind` variant. `Kind` is saved in program files.
* The hymn crawl in `index.rs` still takes only `.txt` and `.pptx`. `present::as_is_available` must not turn true for any new type.
* A `.ppsx` file works with no converter the way a `.pptx` does today.
* A `.ppt` or `.pps` or `.odp` point with no converter has `error` set, no slides and `program::ready` false.
* A row never shows the needs converter text before the converter check has ended.
* Four new strings in all three languages. The exact text is in task 2. The string count in `i18n_test.rs` goes up by four. The waiting text reuses the existing `status_rendering`. The button reuses the existing `detect_again`.
* A row with the warning carries a Detect again button. A converter found later loads the waiting rows with no click.
* Showing the pictures of a `.pptx` with no converter is out of scope.
* Each new test must fail on the code of commit `ed26989` unless the step says it is a guard.
* Checks before each commit: `cargo test -p sda-core --test media_test --test i18n_test` and `cargo test -p sda-app --test program_test` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Row states of a file that needs a converter

| State | Second line of the row | Color | Can go live |
|---|---|---|---|
| Converter check not ended | Slides | normal | no |
| Converter found and rendering | Slides · the text of `status_rendering` | normal | no |
| Converted | Slides · 12 pages | normal | yes |
| No converter on the computer | Needs LibreOffice or PowerPoint. The row has a Detect again button. The preview frame explains what to install. | warning | no |
| The converter failed | LibreOffice or PowerPoint could not open this file | danger | no |

## Review Focus

1. The program opens at start with a `.ppt` point before the converter check ends. Expected: the row shows its kind word, then the rendering text and then its pages. It never flashes the needs converter text. The test is in task 3.
2. The operator installs LibreOffice and presses Detect in Settings. Expected: every waiting `.ppt` row loads with no restart. The test is in task 3.
3. An upper case name such as `SERMON.PPT`. Expected: accepted. The test is in task 1.
4. A `.ppsx` on a computer with no converter. Expected: parsed text pages as for a `.pptx`. The test is in task 1.
5. PowerPoint on macOS may start a show when AppleScript opens a `.ppsx` or `.pps`. No test can cover it. Check by hand in task 4 and note the result in the pull request.
6. A Keynote `.key` file is still skipped with the old message. The test is in task 1.

---

### Task 1: The core knows the new types

**Files:**
- Modify: `crates/sda-core/src/media.rs:29-43`
- Test: `crates/sda-core/tests/media_test.rs`
- Test: `crates/sda-core/tests/pptx_test.rs`

**Interfaces:**
- Produces: `media::kind_of` gives `Some(Kind::Pptx)` for `pptx`, `ppsx`, `ppt`, `pps` and `odp` in any case. `pub fn needs_converter(path: &Path) -> bool` in `media.rs` is true for `ppt`, `pps` and `odp` in any case and false for everything else.

- [ ] **Step 1: Write the failing tests in `media_test.rs`**

```rust
#[test]
fn every_presentation_type_is_a_pptx_point() {
    for name in ["a.pptx", "a.ppsx", "a.ppt", "a.pps", "a.odp", "SERMON.PPT", "Show.PpSx"] {
        assert_eq!(kind_of(Path::new(name)), Some(Kind::Pptx), "{name}");
    }
    for name in ["a.key", "a.pdf", "a.docx", "a.potx", "ppt"] {
        assert_eq!(kind_of(Path::new(name)), None, "{name}");
    }
}

#[test]
fn only_the_types_the_reader_cannot_open_need_a_converter() {
    for name in ["a.ppt", "a.pps", "a.odp", "A.PPT"] {
        assert!(needs_converter(Path::new(name)), "{name}");
    }
    for name in ["a.pptx", "a.ppsx", "a.mp4", "a.jpg", "a"] {
        assert!(!needs_converter(Path::new(name)), "{name}");
    }
}
```

- [ ] **Step 2: Write the guard test in `pptx_test.rs`**

It passes today. It pins that the reader does not look at the extension.

```rust
#[test]
fn a_ppsx_reads_like_a_pptx() {
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("001.ppsx");
    std::fs::copy(fixture("001.pptx"), &show).unwrap();
    let a = sda_core::pptx::extract(&fixture("001.pptx")).unwrap();
    let b = sda_core::pptx::extract(&show).unwrap();
    assert_eq!(a.slides, b.slides);
}
```

Use the fixture path helper that `pptx_test.rs` already has.

- [ ] **Step 3: Run and see the two media tests fail**

Run: `cargo test -p sda-core --test media_test --test pptx_test`
Expected: both media tests FAIL. The first on `a.ppsx`. The second does not compile until `needs_converter` exists.

- [ ] **Step 4: Change `kind_of` and add `needs_converter` in `media.rs`**

Add two constants beside the other extension lists. `SLIDES_EXTENSIONS` holds `pptx`, `ppsx`, `ppt`, `pps`, `odp`. `CONVERTER_ONLY` holds `ppt`, `pps`, `odp`. Update the doc comment of `Kind::Pptx` to name the five types.

- [ ] **Step 5: Run and see them pass. Then check that hymns did not change.**

Run: `cargo test -p sda-core`
Expected: PASS. `index_test` still passes since the crawl has its own extension check.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-core
git commit -m "feat(core): ppsx, ppt, pps and odp files are slide points"
```

### Task 2: Four strings

**Files:**
- Modify: `crates/sda-core/src/i18n.rs`
- Test: `crates/sda-core/tests/i18n_test.rs:60`

**Interfaces:**
- Produces: `Strings.program_needs_converter`, `Strings.program_convert_failed`, `Strings.program_needs_long`, `Strings.program_install_hint`.

- [ ] **Step 1: Raise the count in `i18n_test.rs` by four and see it fail**

Run: `cargo test -p sda-core --test i18n_test`
Expected: FAIL with the old count on the left.

- [ ] **Step 2: Add the four fields next to `program_kind_pptx` in the struct, in `as_fields` and in every language**

The UX spec lists the same strings. If a text differs the UX spec wins. In the last row use the wording that `detect_again` has in each language.

| Field | En | It | Ro |
|---|---|---|---|
| `program_needs_converter` | Needs LibreOffice or PowerPoint | Serve LibreOffice o PowerPoint | Necesită LibreOffice sau PowerPoint |
| `program_convert_failed` | LibreOffice or PowerPoint could not open this file | LibreOffice o PowerPoint non ha potuto aprire questo file | LibreOffice sau PowerPoint nu a putut deschide acest fișier |
| `program_needs_long` | Lumen needs LibreOffice or PowerPoint to show this file. | Lumen ha bisogno di LibreOffice o PowerPoint per mostrare questo file. | Lumen are nevoie de LibreOffice sau PowerPoint pentru a afișa acest fișier. |
| `program_install_hint` | Install LibreOffice, then press Detect again. | Installa LibreOffice, poi premi Rileva di nuovo. | Instalează LibreOffice, apoi apasă Detectează din nou. |

- [ ] **Step 3: Run and see it pass**

Run: `cargo test -p sda-core --test i18n_test`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/sda-core
git commit -m "feat(i18n): strings for slide files that need a converter"
```

### Task 3: The program loads a file that needs a converter

**Files:**
- Modify: `crates/sda-app/src/state/core.rs` the `Core` struct
- Modify: `crates/sda-app/src/state/settings.rs:157` the arm `SettingsMsg::Detected`
- Modify: `crates/sda-app/src/state/program.rs` in `load_next` near line 1238, in the arm `ProgramMsg::PptxRendered` near line 1952, plus one new function
- Modify: `crates/sda-app/src/view/program.rs` `second_line` at line 1058, `deck_row` at line 913 and the preview frame next to `missing_frame` at line 1319
- Test: `crates/sda-app/tests/program_test.rs`

**Interfaces:**
- Consumes: `media::needs_converter` from task 1. The strings of task 2. `program::renders(app: &App) -> (bool, usize)`. `program::ready(deck: &Deck, i: usize) -> bool`. `fn fail(app: &mut App, id: u64, error: String)`.
- Produces: `pub converter_checked: bool` on `Core`. It starts false and `SettingsMsg::Detected` sets it true. `pub fn converter_changed(app: &mut App) -> Task<Msg>` in `state/program.rs`.

- [ ] **Step 1: Write the failing tests in `program_test.rs`**

Add this helper next to `rendered`. `SettingsMsg` and `Converter` come from `sda_app::msg` and `sda_core::asis`.

```rust
fn detected(app: &mut App, found: bool) {
    let conv = found.then(|| Converter::LibreOffice("/nonexistent/soffice".into()));
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(conv)));
}

fn add_ppt(app: &mut App) -> u64 {
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from("/x/old.ppt")])));
    app.program.deck.items().last().unwrap().id
}
```

```rust
#[test]
fn a_ppt_is_added_and_not_skipped() {
    let mut app = app();
    detected(&mut app, true);
    add_ppt(&mut app);
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(app.program.skipped, 0);
}

#[test]
fn a_ppt_with_a_converter_goes_straight_to_the_render() {
    let mut app = app();
    detected(&mut app, true);
    add_ppt(&mut app);
    assert!(program::renders(&app).0, "the render runs with no text parse");
    assert!(app.program.deck.items()[0].error.is_none());
}

#[test]
fn a_ppt_with_no_converter_says_so_and_cannot_go_live() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    let item = &app.program.deck.items()[0];
    assert_eq!(
        item.error.as_deref(),
        Some(app.core.strings.program_needs_converter.as_str())
    );
    assert!(item.slides.is_empty());
    assert!(!program::ready(&app.program.deck, 0));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(!app.live.present.is_loaded());
}

#[test]
fn a_ppt_added_before_the_converter_check_ends_waits_without_a_warning() {
    let mut app = app();
    add_ppt(&mut app);
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(!program::ready(&app.program.deck, 0));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.program_needs_converter.as_str()).is_err());
    assert!(ui.find(app.core.strings.detect_again.as_str()).is_err());
    detected(&mut app, true);
    assert!(program::renders(&app).0);
    assert!(app.program.deck.items()[0].error.is_none());
}

#[test]
fn a_ppt_that_waited_gets_the_warning_once_the_check_finds_nothing() {
    let mut app = app();
    add_ppt(&mut app);
    detected(&mut app, false);
    assert_eq!(
        app.program.deck.items()[0].error.as_deref(),
        Some(app.core.strings.program_needs_converter.as_str())
    );
}

#[test]
fn a_converter_found_later_loads_the_ppt_that_failed() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    detected(&mut app, true);
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(program::renders(&app).0);
}

#[test]
fn a_rendered_ppt_has_its_pages_and_can_go_live() {
    let mut app = app();
    detected(&mut app, true);
    let id = add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(3)))));
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn a_ppt_the_converter_cannot_open_shows_a_plain_reason() {
    let mut app = app();
    detected(&mut app, true);
    let id = add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Err("soffice failed: x".into()))));
    let item = &app.program.deck.items()[0];
    assert_eq!(
        item.error.as_deref(),
        Some(app.core.strings.program_convert_failed.as_str())
    );
    assert!(!program::ready(&app.program.deck, 0));
}

#[test]
fn a_ppsx_parses_like_a_pptx_with_no_converter() {
    let mut app = app();
    detected(&mut app, false);
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("show.ppsx");
    std::fs::copy(pptx(), &show).unwrap();
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![show.clone()])));
    let id = app.program.deck.items()[0].id;
    let slides = sda_core::pptx::extract(&show).unwrap().slides;
    let _ = app.update(v(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(program::ready(&app.program.deck, 0));
}
```

```rust
#[test]
fn a_ppt_row_with_no_converter_offers_detect_again_and_explains() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::Select(0)));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(s.program_needs_converter.as_str()).is_ok());
    assert!(ui.find(s.program_needs_long.as_str()).is_ok());
    assert!(ui.find(s.program_install_hint.as_str()).is_ok());
    ui.click(s.detect_again.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(msgs
        .iter()
        .any(|m| matches!(m, Msg::Settings(SettingsMsg::DetectConverter))));
}

#[test]
fn a_ready_row_has_no_detect_again_button() {
    let (app, _, _) = with_pptx();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.detect_again.as_str()).is_err());
}
```

The existing test `a_failed_render_keeps_the_parsed_pages_and_notes_the_reason` must keep passing. A `.pptx` whose render fails keeps its parsed pages and its `note`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test program_test -- ppt ppsx`
Expected: the file does not compile until `converter_checked` and the strings exist. After a stub the tests FAIL. `a_ppt_is_added_and_not_skipped` fails on `skipped` only before task 1.

- [ ] **Step 3: Add `converter_checked` to `Core` and set it in `SettingsMsg::Detected`**

`Detected` keeps setting `app.core.converter`. It then sets `app.core.converter_checked = true` and returns `program::converter_changed(app)`.

- [ ] **Step 4: Branch in `load_next` for `Kind::Pptx`**

A path where `media::needs_converter` is false loads as today through `workers::deck_pptx`. For a path that needs a converter there are three cases. The check has not ended: leave the item as it is and go on to the next queued item. A converter exists: push the id on `render_queue`, call `render_next` and go on to the next queued item. The check ended with none: call `fail` with `strings.program_needs_converter` and go on. None of the three sets `loading`.

- [ ] **Step 5: Add `converter_changed` to `state/program.rs`**

`pub fn converter_changed(app: &mut App) -> Task<Msg>` walks the deck. For every `Kind::Pptx` item whose path needs a converter and that has no slides it clears `error` and queues the item for `load_next`. With a converter now present it also pushes every other `Kind::Pptx` item that holds no `SlideContent::Bitmap` on `render_queue`. It returns the batch of `load_next` and `render_next`.

- [ ] **Step 6: Change the `Err` arm of `ProgramMsg::PptxRendered`**

An item that has slides keeps today's behavior and gets `note`. An item with no slides gets `error` set to `strings.program_convert_failed`. The log line keeps the text of the converter.

- [ ] **Step 7: Show the waiting text in `second_line`**

For a `Kind::Pptx` item with no slides, no error and a path that needs a converter the fact after the kind word is `strings.status_rendering` once a converter exists. Before the converter check has ended the line is the kind word alone.

- [ ] **Step 8: Add the Detect again button and the preview frame**

Follow the UX spec section PowerPoint row with no converter. A row whose `error` is `strings.program_needs_converter` gets a trailing button in the style of `locate_button` with the text of `detect_again`. It sends `Msg::Settings(SettingsMsg::DetectConverter)`. With that row selected the preview shows a frame laid out like `missing_frame`: the Presentation icon in the warning color, the file name, `program_needs_long` and under it `program_install_hint` in muted.

- [ ] **Step 9: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 10: Commit**

```bash
git add crates/sda-app
git commit -m "feat(program): ppt, pps and odp points load through the converter"
```

### Task 4: Hand check and docs

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CHANGELOG.md`
- Modify: `README.md` if it lists the file types of the program

- [ ] **Step 1: Check by hand on this Mac with real files**

Make a `.ppt`, a `.pps`, a `.ppsx` and an `.odp` with LibreOffice from `crates/sda-core/tests/fixtures/001.pptx`:

```bash
/Applications/LibreOffice.app/Contents/MacOS/soffice --headless --convert-to ppt --outdir /tmp/lumen-g crates/sda-core/tests/fixtures/001.pptx
```

Repeat with `pps`, `ppsx` and `odp`. Run `cargo run -p sda-app`. Drop the four files on the Program tab. Expected for each: the row shows the rendering text and then its page count, the preview shows true pages, Go Live works. If PowerPoint is the detected converter check that a `.ppsx` and a `.pps` do not start a show on screen. Write the result in the pull request.

- [ ] **Step 2: Check the no converter text**

Run with an empty `PATH` entry for soffice or on a machine with no converter. Expected: the `.ppt` row shows Needs LibreOffice or PowerPoint in the warning color with a Detect again button and Go Live does nothing. The preview frame explains what to install. The `.ppsx` row shows parsed text pages. Then install or point `PATH` at LibreOffice and press Detect again. Expected: the row loads its pages with no restart.

- [ ] **Step 3: Update the docs**

In `CLAUDE.md` under UI conventions extend the bullet about a pptx point: the five types, `media::needs_converter`, `Core.converter_checked` and `program::converter_changed`. In `CHANGELOG.md` add the change under the unreleased section. Add that section above `## v2.5.0` if it is not there.

- [ ] **Step 4: Run clippy and commit**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: no warnings.

```bash
git add CLAUDE.md CHANGELOG.md README.md
git commit -m "docs: slide file types of the program"
```
