# Text Slide Point Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** The program gets a new kind of point: a typed slide with a title and a body. Bold and color work on the whole text and on single words. Its background is the live theme, another theme or a picture.

**Architecture:** The core gets a module `richtext` with a `Block`: plain text plus spans of bold and color counted in characters. A pure function keeps the spans in place when the text changes. `Point` gains the kind `text` and `SlideContent` gains the kind `Text` with its own resolver, where a span beats the theme and long lines wrap. `LiveState` gains a theme that belongs to the live presentation, so one point can show under another theme or over a picture while the active theme stays. The editor window of the plan `2026-12-08-editor-window-and-hymn-fix.md` gets a second content: two plain text boxes, a format row and a preview.

**Tech Stack:** Rust 1.88. Iced 0.14 `text_editor` with a highlighter. `iced_test` simulator tests. Headless render tests of `sda-render`.

**Spec:** `docs/superpowers/specs/2026-12-08-text-editor-design.md` part 3. The look, the states and every string are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` section Editor window for a text slide. Where this plan and the UX spec differ on a look or a text the UX spec wins.

**Needs first:** the plan `2026-12-08-editor-window-and-hymn-fix.md` tasks 3 to 5. They give the window, the key wall, the close questions and the letters row.

## Global Constraints

* One text point is one slide.
* The bold and the color of a span win over the theme. Text outside a span takes the bold and the color of the theme. Font, shadow, outline and opacity always come from the theme.
* The title is the first line, bold and `TEXT_TITLE_SCALE` 1.4 times the size of the body.
* Long lines wrap. A line break the operator typed is kept. The cap of the auto size is `VERSE_MAX_PT`.
* `Config.active_theme` never changes because of a text point. Every other go live and Stop drop the theme of the point.
* The background changes with a hard cut when a text point with its own look goes live or leaves. No renderer change.
* A missing picture or a deleted theme never stops the point from going live. It falls back to the live theme and the row warns.
* A program file with a text point loads in this version. A CHANGELOG line says that an older Lumen skips such a program file.
* Spans never overlap, are sorted, are never empty and never reach past the text. Two touching spans with the same style are one span.
* Offsets count characters, not bytes. Romanian letters must work.
* No undo in the boxes. No font choice, no text position, no second slide.
* New strings come in all three languages from the UX spec. Raise the count in `i18n_test.rs` by the number each task adds.
* Each new test must fail on the code of commit `ed26989` unless the step says it is a guard.
* Checks before each commit: `cargo test -p sda-core` and `cargo test -p sda-app` and `cargo test -p sda-render` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. Typing inside, before and after a bold word. Expected: the span grows only for text typed inside it or at its end. The tests are in task 1.
2. A paste that replaces a selection across two spans. Expected: the spans around the change keep their words. The test is in task 1.
3. Text with ș, ț and ’. Expected: a span set on a word covers that word on the projector. The tests are in tasks 1 and 3.
4. The active theme changes while a text point with a picture is live. Expected: the text takes the style of the new theme and the picture stays. The test is in task 5.
5. A live text point is followed by a hymn. Expected: the hymn shows under the active theme with its own background. The test is in task 5.
6. The program is opened on another computer and the picture is not there. Expected: the row warns, Locate picks a picture, Go Live works on the live theme background. The test is in task 6.
7. A program file with a text point and an unknown field. Expected: it loads. A point with spans past the end of its text loads with the spans cut. The test is in task 2.
8. One very long line with no space. Expected: the slide shrinks to its floor and nothing panics. The test is in task 3.

---

### Task 1: Blocks and spans in the core

**Files:**
- Create: `crates/sda-core/src/richtext.rs`
- Modify: `crates/sda-core/src/lib.rs`
- Create: `crates/sda-core/tests/richtext_test.rs`

**Interfaces:**
- Produces in `sda_core::richtext`:

```rust
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// First character of the span.
    pub start: usize,
    /// One past its last character.
    pub end: usize,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub color: Option<Rgba>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub text: String,
    #[serde(default)]
    pub spans: Vec<Span>,
}

impl Block {
    /// Replace the text and move the spans around the change.
    pub fn retext(&mut self, new: &str)
    pub fn set_bold(&mut self, range: Range<usize>, on: bool)
    pub fn set_color(&mut self, range: Range<usize>, color: Option<Rgba>)
    /// Remove bold and color.
    pub fn clear(&mut self, range: Range<usize>)
    /// True when every character of `range` is bold. False for an empty range.
    pub fn all_bold(&self, range: Range<usize>) -> bool
    /// Sort, cut to the text, drop empty spans, merge neighbors.
    pub fn normalize(&mut self)
    /// The text cut into pieces of one style, in order, covering all of it.
    pub fn runs(&self) -> Vec<(String, bool, Option<Rgba>)>
    pub fn is_empty(&self) -> bool
}
```

- Rule of `retext`: find the longest unchanged start and the longest unchanged end of the old and the new text, in characters. The middle is what changed. A span before the middle stays. A span after it shifts by the change in length. A span that holds the whole middle grows or shrinks with it. A span cut by the middle keeps its part outside the middle. Text put in at the very end of a span joins it. Text put in at the very start of a span does not.

- [ ] **Step 1: Write the failing tests in `richtext_test.rs`**

```rust
fn bold(text: &str, start: usize, end: usize) -> Block {
    Block { text: text.into(), spans: vec![Span { start, end, bold: true, color: None }] }
}

fn ranges(b: &Block) -> Vec<(usize, usize)> {
    b.spans.iter().map(|s| (s.start, s.end)).collect()
}

#[test]
fn typing_inside_a_bold_word_grows_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora zeXce azi");
    assert_eq!(ranges(&b), [(4, 9)]);
}

#[test]
fn typing_at_the_end_of_a_bold_word_joins_it_and_at_its_start_does_not() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora zeceX azi");
    assert_eq!(ranges(&b), [(4, 9)]);
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora Xzece azi");
    assert_eq!(ranges(&b), [(5, 9)]);
}

#[test]
fn typing_before_a_span_shifts_it_and_after_it_leaves_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("La ora zece azi");
    assert_eq!(ranges(&b), [(7, 11)]);
    b.retext("La ora zece azi!");
    assert_eq!(ranges(&b), [(7, 11)]);
}

#[test]
fn deleting_a_whole_span_drops_it_and_half_of_it_shrinks_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora  azi");
    assert!(b.spans.is_empty());
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora ze azi");
    assert_eq!(ranges(&b), [(4, 6)]);
}

#[test]
fn a_change_across_two_spans_keeps_what_is_outside_it() {
    let mut b = Block {
        text: "unu doi trei".into(),
        spans: vec![
            Span { start: 0, end: 3, bold: true, color: None },
            Span { start: 8, end: 12, bold: true, color: None },
        ],
    };
    // "nu doi tr" becomes "X".
    b.retext("uXei");
    assert_eq!(ranges(&b), [(0, 1), (2, 4)]);
    assert_eq!(b.runs().iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["u", "X", "ei"]);
}

#[test]
fn replacing_everything_drops_every_span() {
    let mut b = bold("ora zece", 4, 8);
    b.retext("altceva");
    assert!(b.spans.is_empty());
    b.retext("");
    assert!(b.spans.is_empty() && b.is_empty());
}

#[test]
fn offsets_count_characters_so_romanian_letters_work() {
    let mut b = Block { text: "Școala de Sabat".into(), spans: vec![] };
    b.set_bold(0..6, true);
    assert_eq!(b.runs()[0], ("Școala".to_string(), true, None));
    b.retext("Școala ’de Sabat");
    assert_eq!(b.runs()[0].0, "Școala");
    b.retext("ȘȘcoala ’de Sabat");
    assert_eq!(b.runs()[0].0, "ȘȘcoala");
}

#[test]
fn bold_on_a_range_splits_and_merges_spans() {
    let mut b = Block { text: "unu doi trei".into(), spans: vec![] };
    b.set_bold(4..7, true);
    b.set_bold(0..4, true);
    assert_eq!(ranges(&b), [(0, 7)], "touching spans of one style are one");
    b.set_bold(2..5, false);
    assert_eq!(ranges(&b), [(0, 2), (5, 7)]);
    assert!(b.all_bold(5..7));
    assert!(!b.all_bold(4..7));
    assert!(!b.all_bold(3..3));
}

#[test]
fn color_and_bold_live_on_the_same_characters_and_clear_removes_both() {
    let red = Rgba { r: 255, g: 0, b: 0, a: 255 };
    let mut b = Block { text: "unu doi trei".into(), spans: vec![] };
    b.set_bold(0..7, true);
    b.set_color(4..12, Some(red));
    assert_eq!(
        b.runs(),
        [
            ("unu ".to_string(), true, None),
            ("doi".to_string(), true, Some(red)),
            (" trei".to_string(), false, Some(red)),
        ]
    );
    b.clear(0..12);
    assert!(b.spans.is_empty());
}

#[test]
fn normalize_repairs_spans_from_a_bad_file() {
    let mut b = Block {
        text: "abc".into(),
        spans: vec![
            Span { start: 2, end: 99, bold: true, color: None },
            Span { start: 1, end: 1, bold: true, color: None },
            Span { start: 0, end: 2, bold: true, color: None },
        ],
    };
    b.normalize();
    assert_eq!(ranges(&b), [(0, 3)]);
}

#[test]
fn runs_cover_the_whole_text_in_order() {
    let b = bold("ora zece azi", 4, 8);
    let joined: String = b.runs().iter().map(|r| r.0.as_str()).collect();
    assert_eq!(joined, b.text);
    assert_eq!(Block::default().runs(), []);
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test richtext_test`
Expected: no compile until the module exists.

- [ ] **Step 3: Write `richtext.rs`**

- [ ] **Step 4: Run and see them pass. Commit.**

```bash
git add crates/sda-core
git commit -m "feat(core): text blocks with spans of bold and color"
```

### Task 2: The text point in the program file

**Files:**
- Modify: `crates/sda-core/src/program.rs:19-66` the `Point` enum and its helpers
- Test: `crates/sda-core/tests/program_test.rs`

**Interfaces:**
- Consumes: `richtext::Block` from task 1.
- Produces in `sda_core::program`:

```rust
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Look {
    /// The theme that is live.
    #[default]
    LiveTheme,
    /// A theme by name.
    Theme { name: String },
    /// The live theme over this picture.
    Picture { path: PathBuf },
}

// A new variant of `Point`, tag `text`:
Text {
    #[serde(default)]
    title: Block,
    #[serde(default)]
    body: Block,
    #[serde(default)]
    look: Look,
}

impl Point {
    pub fn text(title: &str) -> Point
    /// The title, else the first line of the body, else `None`.
    pub fn text_title(&self) -> Option<&str>
}
```

- Rules: `Point::path` gives `None` for a text point. Loading a program runs `Block::normalize` on both blocks of every text point.

- [ ] **Step 1: Write the failing tests in `program_test.rs`**

```rust
#[test]
fn a_text_point_survives_a_save_and_a_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut body = Block { text: "Ora 10\nSala mare".into(), spans: vec![] };
    body.set_bold(0..6, true);
    let p = Point::Text {
        title: Block { text: "Anunț".into(), spans: vec![] },
        body,
        look: Look::Picture { path: "/p/a.jpg".into() },
    };
    let prog = Program { id: "a".into(), name: "A".into(), points: vec![p.clone()] };
    program::save(dir.path(), &prog).unwrap();
    let back = program::load_all(dir.path());
    assert_eq!(back[0].points, [p]);
}

#[test]
fn a_text_point_in_a_file_reads_with_defaults_and_repaired_spans() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("a.json"),
        r#"{"name":"A","points":[
            {"type":"text","title":{"text":"T"},"extra":1},
            {"type":"text","body":{"text":"abc","spans":[{"start":1,"end":50,"bold":true}]}}
        ]}"#,
    )
    .unwrap();
    let back = program::load_all(dir.path());
    assert_eq!(back.len(), 1);
    match &back[0].points[0] {
        Point::Text { title, body, look } => {
            assert_eq!(title.text, "T");
            assert!(body.is_empty());
            assert_eq!(*look, Look::LiveTheme);
        }
        other => panic!("{other:?}"),
    }
    match &back[0].points[1] {
        Point::Text { body, .. } => assert_eq!((body.spans[0].start, body.spans[0].end), (1, 3)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_title_of_a_text_point_falls_back_to_its_first_body_line() {
    assert_eq!(Point::text("Anunț").text_title(), Some("Anunț"));
    let p = Point::Text {
        title: Block::default(),
        body: Block { text: "Prima linie\nA doua".into(), spans: vec![] },
        look: Look::LiveTheme,
    };
    assert_eq!(p.text_title(), Some("Prima linie"));
    assert_eq!(Point::text("").text_title(), None);
    assert!(Point::text("x").path().is_none());
}
```

Match the field names of `Program` and the shape of the JSON to what `program_test.rs` uses today.

- [ ] **Step 2: Run and see them fail. Write the variant. Run and see them pass.**

Run: `cargo test -p sda-core --test program_test`

- [ ] **Step 3: Fix every `match` on `Point` that the compiler names**

Run: `cargo build --workspace`. In the app give each new arm the smallest honest answer for now: no path, no kind, not missing, no slides. Tasks 4 to 6 fill them.

- [ ] **Step 4: Commit**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(core): a text point in the program file"
```

### Task 3: The slide of a text point

**Files:**
- Modify: `crates/sda-core/src/resolve.rs` the `SlideContent` enum at line 12 and `resolve` at line 99
- Test: `crates/sda-core/tests/resolve_test.rs`
- Test: `crates/sda-render/tests/golden_test.rs`

**Interfaces:**
- Consumes: `Block::runs` from task 1. `Theme`, `ResolvedBox`, `ResolvedLine`, `ResolvedRun`, `VERSE_MAX_PT`.
- Produces: `SlideContent::Text { title: Block, body: Block }`. `pub const TEXT_TITLE_SCALE: f32 = 1.4`. `resolve` handles the new kind: one box with `wrap` on and `max_pt` of `VERSE_MAX_PT`, centered. The title is its first line when it has text. Each line of the body is one line of the box.

- [ ] **Step 1: Write the failing tests in `resolve_test.rs`**

Use a shipped theme from `theme::bundled()` so the test fails if the theme wins over a span.

```rust
fn text_slide(title: &str, body: Block) -> SlideContent {
    SlideContent::Text { title: Block { text: title.into(), spans: vec![] }, body }
}

fn lines(r: &ResolvedSlide) -> &[ResolvedLine] {
    &r.boxes[0].lines
}

#[test]
fn a_bold_span_is_bold_and_its_neighbors_follow_the_theme() {
    let mut theme = theme::bundled().remove(0);
    theme.text.bold = Prop::Set(false);
    let mut body = Block { text: "unu doi trei".into(), spans: vec![] };
    body.set_bold(4..7, true);
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let runs = &lines(&r)[0].runs;
    let got: Vec<(&str, bool)> = runs.iter().map(|x| (x.text.as_str(), x.bold)).collect();
    assert_eq!(got, [("unu ", false), ("doi", true), (" trei", false)]);
}

#[test]
fn a_colored_span_keeps_its_color_and_plain_text_has_the_theme_color() {
    let red = Rgba { r: 255, g: 0, b: 0, a: 255 };
    let white = Rgba { r: 255, g: 255, b: 255, a: 255 };
    let mut theme = theme::bundled().remove(0);
    theme.text.color = Prop::Set(white);
    let mut body = Block { text: "unu doi".into(), spans: vec![] };
    body.set_color(4..7, Some(red));
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let runs = &lines(&r)[0].runs;
    assert_eq!((runs[0].color, runs[1].color), (white, red));
}

#[test]
fn the_title_is_the_first_line_bold_and_larger_than_the_body() {
    let theme = theme::bundled().remove(0);
    let body = Block { text: "prima\na doua".into(), spans: vec![] };
    let r = resolve(&theme, &text_slide("Anunț", body), None).unwrap();
    let l = lines(&r);
    assert_eq!(l.len(), 3);
    assert_eq!(l[0].runs[0].text, "Anunț");
    assert!(l[0].runs[0].bold);
    assert!(title_scale(&l[0]) > title_scale(&l[1]));
}

#[test]
fn a_text_slide_wraps_and_has_the_verse_cap() {
    let theme = theme::bundled().remove(0);
    let body = Block { text: "o propoziție lungă ".repeat(20), spans: vec![] };
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    assert!(r.boxes[0].wrap);
    assert_eq!(r.boxes[0].max_pt, Some(VERSE_MAX_PT));
}

#[test]
fn an_empty_title_or_an_empty_body_gives_the_other_alone() {
    let theme = theme::bundled().remove(0);
    let r = resolve(&theme, &text_slide("Doar titlu", Block::default()), None).unwrap();
    assert_eq!(lines(&r).len(), 1);
    let r = resolve(&theme, &text_slide("", Block { text: "doar text".into(), spans: vec![] }), None).unwrap();
    assert_eq!(lines(&r).len(), 1);
    assert!(!lines(&r)[0].runs[0].bold || matches!(theme.text.bold, Prop::Set(true)));
}

#[test]
fn a_span_across_a_line_break_styles_both_lines() {
    let theme = theme::bundled().remove(0);
    let mut body = Block { text: "ab\ncd".into(), spans: vec![] };
    body.set_bold(1..4, true);
    let r = resolve(&theme, &text_slide("", body), None).unwrap();
    let l = lines(&r);
    assert!(l[0].runs.last().unwrap().bold && l[1].runs[0].bold);
    assert_eq!(l[0].runs.last().unwrap().text, "b");
    assert_eq!(l[1].runs[0].text, "c");
}
```

`title_scale` reads how the resolved line says its size against the body. The resolved model may have no per line size today. Then add the smallest field that carries it, such as a scale on `ResolvedLine` with a default of 1, and let `sda-render::text` honor it. That is the one renderer touch this plan allows. Say so in the commit.

- [ ] **Step 2: Add a golden test in `golden_test.rs`**

`text_slide_title_bold_and_color`: a title, a body of two lines with one bold word and one red word, under a solid theme. And `text_slide_long_line_wraps`: one long sentence with Romanian letters, plus one word of 80 characters with no space. Both skip with no GPU like the other goldens.

- [ ] **Step 3: Run and see them fail. Write the resolver. Run and see them pass.**

Run: `cargo test -p sda-core --test resolve_test` and `UPDATE_GOLDENS=1 cargo test -p sda-render -- text_slide` once, then `cargo test -p sda-render`. Open the two new PNG files and look at them: the bold word is bold, the red word is red, the title is larger, the long sentence wraps inside the frame.

- [ ] **Step 4: Commit**

```bash
git add crates/sda-core crates/sda-render
git commit -m "feat(core): resolve a text slide where a span beats the theme"
```

### Task 4: A text point in the program list

**Files:**
- Modify: `crates/sda-app/src/state/program.rs` `add_points` at line 982, `kind_word` at line 830, `go_live` at line 1467, the open and switch path of a program
- Modify: `crates/sda-app/src/view/program.rs` `kind_icon` at line 485, `second_line` at line 1058, `actions` at line 1197
- Modify: `crates/sda-app/src/widgets/icon.rs` and `crates/sda-app/fonts/lucide-subset.ttf`
- Modify: `crates/sda-core/src/i18n.rs` and `crates/sda-core/tests/i18n_test.rs:60`
- Create: `crates/sda-app/tests/program_text_test.rs`

**Interfaces:**
- Consumes: `Point::Text`, `Point::text`, `text_title`, `SlideContent::Text`.
- Produces: `pub fn refresh_texts(app: &mut App)` in `state/program.rs`. It fills the one slide of every text point and sets its row warning. `Icon::Type`, `Icon::Bold`. The strings of the UX spec section Editor window for a text slide that the row needs: `program_kind_text`, `text_editor_title`, `bg_live_theme`, `bg_picture`, `picture_missing_row`, `edit`.
- Rules: a text point is ready when title or body has text. `go_live` gives it `Source::Program` and its one slide. The row title is `text_title`, else `text_editor_title`. The second line is the kind word and the look.

- [ ] **Step 1: Write the failing tests in `program_text_test.rs`**

```rust
fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn text_point(title: &str, body: &str, look: Look) -> Point {
    Point::Text {
        title: Block { text: title.into(), spans: vec![] },
        body: Block { text: body.into(), spans: vec![] },
        look,
    }
}

fn with(points: Vec<Point>) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    for p in points {
        let _ = app.update(v(ProgramMsg::AddPoint(p)));
    }
    app
}

#[test]
fn a_text_point_has_one_slide_a_row_and_goes_live() {
    let mut app = with(vec![text_point("Anunț", "Ora 10", Look::LiveTheme)]);
    let item = &app.program.deck.items()[0];
    assert!(matches!(item.slides[..], [SlideContent::Text { .. }]));
    assert!(program::ready(&app.program.deck, 0));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Anunț").is_ok());
    let line = format!("{} · {}", s.program_kind_text, s.bg_live_theme);
    assert!(ui.find(line.as_str()).is_ok());
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert_eq!(app.live.present.title, "Anunț");
    assert_eq!(app.live.present.slides.len(), 1);
}

#[test]
fn an_empty_text_point_cannot_go_live() {
    let mut app = with(vec![text_point("", "", Look::LiveTheme)]);
    assert!(!program::ready(&app.program.deck, 0));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(!app.live.present.is_loaded());
}

#[test]
fn a_text_point_is_saved_with_the_program_and_is_back_after_a_restart() {
    // With the helpers of program_save_test.rs: add a text point, build a
    // second App on the same programs dir, assert the point and its slide.
}

#[test]
fn next_point_walks_over_text_points_like_any_other() {
    let mut app = with(vec![
        text_point("Unu", "", Look::LiveTheme),
        text_point("Doi", "", Look::LiveTheme),
    ]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.title, "Doi");
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test program_text_test`
Expected: FAIL. After task 2 a text point has no slides.

- [ ] **Step 3: Add the glyphs `type` and `bold`, the strings, `refresh_texts` and the row**

`refresh_texts` runs in `add_points`, when a program opens and after an editor save. Follow the UX spec part In the program for the row and the actions. The Edit button of the actions sends the open message of task 6.

- [ ] **Step 4: Run and see them pass. Commit.**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(program): a text point with a row and one slide"
```

### Task 5: The look of one point

**Files:**
- Modify: `crates/sda-app/src/state/live.rs`
- Modify: `crates/sda-app/src/state/program.rs` `go_live`, `refresh_texts` and the preview scene functions
- Modify: `crates/sda-app/src/app.rs` where the active theme changes
- Test: `crates/sda-app/tests/program_text_test.rs`

**Interfaces:**
- Consumes: `Look` from task 2. `LiveState::set_theme`, `go`, `go_deck`, `stop`. The loaded themes of `Core`. `Background::Image`.
- Produces in `state/live.rs`: `pub own: Option<Theme>` on `LiveState`. `pub fn set_own(&mut self, theme: Option<Theme>)`. `pub fn shown_theme(&self) -> &Theme`, which is `own` when set and `theme` otherwise. Every place of `live.rs` that draws reads `shown_theme`. `go`, `go_deck` and `stop` clear `own`.
- Produces in `state/program.rs`:

```rust
pub enum LookIssue {
    PictureGone,
    ThemeGone,
}

/// The theme a text point shows under and what is wrong with its look.
/// `None` as theme means the live theme as it is.
pub fn look_theme(app: &App, look: &Look) -> (Option<Theme>, Option<LookIssue>)
```

- Rules: `Look::LiveTheme` gives `(None, None)`. `Look::Theme` gives that theme, or `(None, Some(ThemeGone))`. `Look::Picture` gives the live theme with `Background::Image` of the path, or `(None, Some(PictureGone))` when the file is gone. `go_live` of a text point calls `set_own` after `go_deck`. A change of the active theme while a text point is live calls `set_own` again with a fresh `look_theme`. The Program preview and the row thumbnail of a text point draw under the same theme.

- [ ] **Step 1: Write the failing tests**

```rust
fn picture(dir: &Path) -> PathBuf {
    let p = dir.join("bg.png");
    image::RgbaImage::new(16, 9).save(&p).unwrap();
    p
}

#[test]
fn a_text_point_with_a_picture_shows_over_it_and_keeps_the_active_theme() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point("Anunț", "", Look::Picture { path: pic.clone() })]);
    let active = app.core.cfg.active_theme.clone();
    let live_bg = app.live.theme.background.clone();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
    assert_eq!(app.live.theme.background, live_bg);
    assert_eq!(app.core.cfg.active_theme, active);
}

#[test]
fn a_text_point_with_a_named_theme_shows_under_it() {
    let mut app = with(vec![]);
    let other = other_theme_name(&app);
    let _ = app.update(v(ProgramMsg::AddPoint(text_point("A", "", Look::Theme { name: other.clone() }))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.shown_theme().name, other);
    assert_ne!(app.live.theme.name, other);
}

#[test]
fn the_point_after_a_text_point_shows_under_the_active_theme_again() {
    let d = tempfile::tempdir().unwrap();
    let mut app = with(vec![
        text_point("A", "", Look::Picture { path: picture(d.path()) }),
        text_point("B", "", Look::LiveTheme),
    ]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert!(app.live.own.is_none());
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    assert!(app.live.own.is_none(), "a hymn from the Hymns tab drops the look too");
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveStop);
    assert!(app.live.own.is_none());
}

#[test]
fn a_change_of_the_active_theme_restyles_a_live_text_point_and_keeps_its_picture() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point("A", "", Look::Picture { path: pic.clone() })]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    activate_theme(&mut app, &other_theme_name(&app));
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
}

#[test]
fn a_missing_picture_warns_and_still_goes_live_on_the_live_theme() {
    let mut app = with(vec![text_point("A", "", Look::Picture { path: "/gone/bg.png".into() })]);
    assert!(program::ready(&app.program.deck, 0));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(s.picture_missing_row.as_str()).is_ok());
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert!(app.live.own.is_none());
}

#[test]
fn a_deleted_theme_falls_back_to_the_live_theme() {
    let mut app = with(vec![text_point("A", "", Look::Theme { name: "No such theme".into() })]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert!(app.live.own.is_none());
}
```

`other_theme_name` gives the name of a loaded theme that is not the active one. `activate_theme` sends the message the Themes tab sends to make a theme active.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test program_text_test`
Expected: no compile until `own` and `shown_theme` exist.

- [ ] **Step 3: Write `own`, `set_own`, `shown_theme` and `look_theme`**

`set_own` does what `set_theme` does for a changed background: it drops the running background video and the load marks, clears the resolve cache and prunes the bitmaps. The background worker of `background_pending` must load the picture of `shown_theme`. Check `workers::background` and its caller and point them at `shown_theme`.

- [ ] **Step 4: Run and see them pass, with the render and live tests**

Run: `cargo test -p sda-app` and `cargo test -p sda-render`
Expected: PASS. No golden changes.

- [ ] **Step 5: Look at it**

Run the app with the projector on and a theme with a video background active. Put a hymn live, then a text point with a picture, then the hymn again. Expected: the picture shows at once with a hard cut and the text fades, the hymn comes back on the video background, nothing flashes black for longer than one frame. Write what was seen in the pull request.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app
git commit -m "feat(live): a text point shows under its own theme or picture"
```

### Task 6: The text editor and the add box entry

**Files:**
- Modify: `crates/sda-app/src/state/editor.rs`, `crates/sda-app/src/msg/editor.rs`, `crates/sda-app/src/view/editor.rs`
- Modify: `crates/sda-app/src/state/program.rs` the add box: `AddHit` at line 74, `Group`, `add_hits` and the pick of a hit
- Modify: `crates/sda-app/src/view/program.rs` `results_card`, the no match card, `deck_row` and `preview` for the right click
- Modify: `crates/sda-app/src/shortcuts.rs` the bold key of the editor window
- Create: `crates/sda-app/tests/editor_text_test.rs`
- Test: `crates/sda-app/tests/program_add_test.rs`

**Interfaces:**
- Consumes: `EditorState`, the window, the close questions, the letters row and `filter` of the hymn fix plan. `Block`, `Look`, `look_theme`, `refresh_texts`, `set_own`.
- Produces: `EditorState` holds one of two contents:

```rust
pub enum Content {
    Hymn(HymnEdit),
    Text(TextEdit),
}

pub struct TextEdit {
    /// The deck item this edits. `None` for a slide that is not added yet.
    pub item: Option<u64>,
    pub title: text_editor::Content,
    pub body: text_editor::Content,
    pub title_block: Block,
    pub body_block: Block,
    pub look: Look,
    /// The point as it was loaded, to tell if something changed.
    pub clean: Point,
    /// True when the cursor was last in the title.
    pub in_title: bool,
    /// The point left the open program while the editor was open.
    pub gone: bool,
}
```

  `HymnEdit` takes the hymn fields that `EditorState` had. New messages: `EditorMsg::NewText(String)`, `OpenText(u64)`, `TitleEdit(text_editor::Action)`, `BodyEdit(text_editor::Action)`, `Bold`, `Color(Rgba)`, `Plain`, `LookLive`, `LookTheme(String)`, `LookPicture`, `PictureChosen(Option<PathBuf>)`.
  `pub fn selection(c: &text_editor::Content) -> Option<Range<usize>>` in `state/editor.rs`: the selected characters as offsets into `c.text()`, `None` with no selection.
  `AddHit::NewText` and `Group::New`. The results end with it while results show and the no match card has it.
  `ProgramMsg::EditPoint(usize)`: the right click on a row or the preview and the Edit button.
- Rules: after each `TitleEdit` or `BodyEdit` the block gets `retext` with the new text. Enter in the title is dropped. `Bold`, `Color` and `Plain` act on `selection` of the box that had the cursor, or on the whole block with no selection. `Bold` turns bold off when `all_bold` holds. Save of a new slide adds the point after the selected row. Save of an existing one replaces the point through `program::edit`, runs `refresh_texts`, and when that point is live swaps its slide with `replace_slides` and sets `own` again.

- [ ] **Step 1: Write the failing tests in `editor_text_test.rs`**

```rust
fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

fn type_body(app: &mut App, s: &str) {
    for c in s.chars() {
        let a = if c == '\n' { text_editor::Edit::Enter } else { text_editor::Edit::Insert(c) };
        let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Edit(a))));
    }
}

fn text_edit(app: &App) -> &TextEdit {
    match &app.editor.as_ref().unwrap().content {
        Content::Text(t) => t,
        _ => panic!("not a text slide"),
    }
}

fn new_slide(title: &str) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(ed(EditorMsg::NewText(title.into())));
    app
}

#[test]
fn a_new_text_slide_opens_with_the_typed_title_and_adds_nothing_yet() {
    let app = new_slide("Anunț");
    let t = text_edit(&app);
    assert_eq!(t.title.text().trim_end(), "Anunț");
    assert!(t.item.is_none());
    assert_eq!(app.program.deck.len(), 0);
}

#[test]
fn save_adds_the_slide_after_the_selected_row_and_cancel_adds_nothing() {
    let mut app = new_slide("Anunț");
    type_body(&mut app, "Ora 10");
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.is_none());
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(app.program.deck.items()[0].point.text_title(), Some("Anunț"));
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    let _ = app.update(ed(EditorMsg::Discard));
    assert_eq!(app.program.deck.len(), 0);
}

#[test]
fn bold_with_nothing_selected_bolds_the_whole_body_and_again_turns_it_off() {
    let mut app = new_slide("");
    type_body(&mut app, "unu doi");
    let _ = app.update(ed(EditorMsg::Bold));
    assert!(text_edit(&app).body_block.all_bold(0..7));
    let _ = app.update(ed(EditorMsg::Bold));
    assert!(text_edit(&app).body_block.spans.is_empty());
}

#[test]
fn bold_acts_on_the_selected_word_only() {
    let mut app = new_slide("");
    type_body(&mut app, "unu doi");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Select(text_editor::Motion::WordLeft))));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(4..7));
    let _ = app.update(ed(EditorMsg::Bold));
    let b = &text_edit(&app).body_block;
    assert!(b.all_bold(4..7) && !b.all_bold(0..7));
}

#[test]
fn typing_after_a_bold_word_keeps_the_span_on_its_word() {
    let mut app = new_slide("");
    type_body(&mut app, "unu");
    let _ = app.update(ed(EditorMsg::Bold));
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Move(text_editor::Motion::DocumentStart))));
    type_body(&mut app, "X ");
    let b = &text_edit(&app).body_block;
    assert_eq!(b.runs(), [("X ".to_string(), false, None), ("unu".to_string(), true, None)]);
}

#[test]
fn a_color_and_plain_act_on_the_block_with_the_cursor() {
    let red = Rgba { r: 255, g: 0, b: 0, a: 255 };
    let mut app = new_slide("Titlu");
    type_body(&mut app, "text");
    let _ = app.update(ed(EditorMsg::Color(red)));
    assert_eq!(text_edit(&app).body_block.runs()[0].2, Some(red));
    assert!(text_edit(&app).title_block.spans.is_empty());
    let _ = app.update(ed(EditorMsg::Plain));
    assert!(text_edit(&app).body_block.spans.is_empty());
}

#[test]
fn selection_offsets_count_characters_across_lines_and_romanian_letters() {
    let mut app = new_slide("");
    type_body(&mut app, "Școală\nțară");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Select(text_editor::Motion::WordLeft))));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(7..11));
}

#[test]
fn enter_in_the_title_is_dropped() {
    let mut app = new_slide("A");
    let _ = app.update(ed(EditorMsg::TitleEdit(text_editor::Action::Edit(text_editor::Edit::Enter))));
    assert!(!text_edit(&app).title.text().trim_end().contains('\n'));
}

#[test]
fn save_is_off_while_title_and_body_are_empty() {
    let app = new_slide("");
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    let _ = ui.click(s.program_add_to.as_str());
    assert!(ui.into_messages().all(|m| !matches!(m, Msg::Editor(EditorMsg::Save))));
}

#[test]
fn saving_a_live_text_point_swaps_its_slide_in_place() {
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    app.live.started = None;
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    type_body(&mut app, "Ora 10");
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.live.started.is_none(), "no transition");
    match app.live.present.current() {
        Some(SlideContent::Text { body, .. }) => assert_eq!(body.text.trim_end(), "Ora 10"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_editor_whose_point_was_removed_says_so_and_cannot_save() {
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    remove_selected(&mut app);
    assert!(text_edit(&app).gone);
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(app.core.strings.text_point_gone.as_str()).is_ok());
}

#[test]
fn a_picked_picture_and_a_picked_theme_change_the_look() {
    let mut app = new_slide("A");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/p/a.jpg".into()))));
    assert_eq!(text_edit(&app).look, Look::Picture { path: "/p/a.jpg".into() });
    let _ = app.update(ed(EditorMsg::PictureChosen(None)));
    assert_eq!(text_edit(&app).look, Look::Picture { path: "/p/a.jpg".into() }, "a canceled dialog changes nothing");
    let _ = app.update(ed(EditorMsg::LookTheme("X".into())));
    assert_eq!(text_edit(&app).look, Look::Theme { name: "X".into() });
    let _ = app.update(ed(EditorMsg::LookLive));
    assert_eq!(text_edit(&app).look, Look::LiveTheme);
}
```

In `program_add_test.rs` add: with a query the results end with `AddHit::NewText`. With a query that matches nothing the no match card shows `text_new`. Picking it sends `EditorMsg::NewText` with the query. With an empty query no results show and so no entry. The arrow keys reach the entry and Enter picks it.

Add a test with the bold key through `shortcuts::filter` with the editor window id: Cmd B gives `EditorMsg::Bold` there and nothing in the operator window.

`remove_selected` sends the message the Delete key sends on the Program tab. If `text_editor::Motion::WordLeft` selects differently in this Iced version pick the motion that selects the last word and keep the asserts.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test editor_text_test --test program_add_test`
Expected: no compile until the new messages and `Content` exist.

- [ ] **Step 3: Split `EditorState` into `Content::Hymn` and `Content::Text`**

Move the hymn fields into `HymnEdit` with no behavior change. Run `cargo test -p sda-app --test editor_test` and see it still pass before going on.

- [ ] **Step 4: Spike the selection and the highlighter**

In a scratch test read `text_editor::Content::cursor` after a `Select` action and write `selection` from it. Then try a highlighter that draws bold and color from `Block::runs` in the body box. Type fast in a body of 30 lines. If typing stays smooth keep it. If not, leave the boxes plain and let the preview show the style. Write which one was chosen at the top of `view/editor.rs` and in the pull request.

- [ ] **Step 5: Write the text editor state and view**

Follow the UX spec section Editor window for a text slide: the two columns, the format row, the letters row from the app language, the preview under the key `editor_preview` drawn under `look_theme`, the Background part, the footer and every state of its states table. The window is 860 by 620 for a text slide.

- [ ] **Step 6: Write the add box entry and the ways back in**

`AddHit::NewText` and `Group::New`, the row in `results_card`, the entry on the no match card, `ProgramMsg::EditPoint`, `mouse_area` with `on_right_press` on the row and on the preview of a text point, the Locate button of a missing picture.

- [ ] **Step 7: Run and see them pass. Commit.**

Run: `cargo test -p sda-app`

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(editor): type a text slide with bold, color and a background"
```

### Task 7: Check by hand and update the docs

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CHANGELOG.md`
- Modify: `README.md`

- [ ] **Step 1: Check by hand with the projector on**

Run `cargo run -p sda-app`. Do each row and write the result in the pull request:

1. Type a title in the add box and pick New text slide. Expected: the editor opens with that title.
2. Type three lines. Select one word and press Bold. Select another and pick red. Expected: the preview shows both at once and the boxes show them if the highlighter was kept.
3. Type in front of, inside and after the bold word. Expected: the bold stays on its word.
4. Use the Romanian letters row with the app in Romanian. Expected: the letter lands at the cursor and typing goes on.
5. Save, go live. Expected: the slide on the projector matches the preview.
6. Edit it while it is live and save. Expected: the projector changes in place with no transition.
7. Pick a picture and then a theme as background and go live each time. Expected: the right background, then the next point shows under the active theme again.
8. One long sentence and one word of 80 letters. Expected: the sentence wraps and nothing leaves the screen.
9. Move the picture file away and start again. Expected: the row warns, Go Live works, Locate fixes it.
10. Remove the point with its editor open. Expected: the editor says the slide is gone and Save is off.
11. Open the program file in a text editor. Expected: readable JSON with the text and the spans.

- [ ] **Step 2: Update the docs**

In `CLAUDE.md`: `richtext` in the module list of the core, `Point::Text`, `SlideContent::Text`, `Look`, `LiveState.own` and `shown_theme`, the add box entry, the new shortcut of the editor window and the new test files. In `README.md` a short part on text slides. In `CHANGELOG.md` the feature and the line that an older Lumen skips a program file that holds a text slide.

- [ ] **Step 3: Run the full checks and commit**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS and no warnings.

```bash
git add CLAUDE.md CHANGELOG.md README.md
git commit -m "docs: text slides"
```
