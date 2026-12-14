# Slide Editor Phase 1 Implementation Plan: Format and Compositor

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** The file format of a free form slide, its edit rules and a CPU compositor that draws it, all tested and not yet wired into the app.

**Architecture:** A new module `sda_core::slide` holds the model, the text operations, the geometry and the undo stack as pure functions. `sda_render::canvas` composes the items of one slide with `tiny-skia` into one transparent straight alpha picture, the same kind of picture the text layer uploads today. A new `Layer::Canvas` hands that picture to the existing pipeline, so transitions, previews and the projector do not change.

**Tech Stack:** Rust 2024, serde, cosmic-text 0.15, tiny-skia 0.11, unicode-segmentation 1, wgpu 27.

**Spec:** `docs/superpowers/specs/2026-12-14-slide-editor-design.md`. Read it first. This plan argues from it.

## Global Constraints

* Work on a new branch `feat/slide-core` cut from `main`.
* No new crate in `Cargo.lock`. `tiny-skia` 0.11 and `unicode-segmentation` 1 are in it already and become direct dependencies.
* `crates/sda-app/tests/link_test.rs` must still pass.
* Nothing is wired into the app. `Point::Text`, `SlideContent`, the editor and every view stay as they are. Phase 2 does the wiring.
* `sda_core::slide` has no UI, no GPU and no file dialog.
* All places and sizes are points on a 720 by 405 canvas. Font sizes are points. Never pixels and never fractions.
* Text offsets count characters, not bytes, and always sit on a grapheme boundary.
* Text does not follow the theme. A box holds its own base style.
* Each test must fail when the behavior is missing. A test never restates the code under test.
* No function in this plan may panic on a zero size, a negative size, a NaN or an offset past the end.
* Code comments are one line of why. Plain short sentences.
* Do not run `cargo fmt --all`. Format only the files you touch with `rustfmt --edition 2024 <file>`.
* Run `git add` on new files before a commit.
* Test commands: `cargo test -p sda-core`, `cargo test -p sda-render`. Lint: `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. A letter made of two code points, such as s with a combining comma, or an emoji. No operation may split it. Pinned in Task 2 by `no_operation_splits_a_grapheme`.
2. A file written by a newer build, or an item kind this build does not know. It must load, keep the unknown part and refuse to save over it. Pinned in Task 1 by `an_unknown_item_survives_a_round_trip` and `a_newer_format_is_read_only`.
3. A zero or negative size, a NaN rotation, a font size of 0 or 5000. Pinned in Task 3 by `resize_never_goes_under_the_minimum` and in Task 6 by `a_broken_item_draws_nothing_and_the_rest_still_draws`.
4. An output that is not 16 by 9. The slide must be letterboxed and never stretched. Pinned in Task 6 by `a_4_by_3_output_letterboxes_the_slide`.
5. An image file that is gone or cannot be decoded. The item draws nothing and the rest draws. Pinned in Task 6 by the same broken item test.

---

## File Structure

| File | Role |
|---|---|
| `crates/sda-core/src/slide/mod.rs` | Module root and exports |
| `crates/sda-core/src/slide/model.rs` | The document, serde, ids, version |
| `crates/sda-core/src/slide/text.rs` | Insert, delete, restyle, cursor steps |
| `crates/sda-core/src/slide/geom.rs` | Hit test, handles, resize, rotate, snap, align, z order |
| `crates/sda-core/src/slide/undo.rs` | The undo stack |
| `crates/sda-core/src/slide/resolve.rs` | Slide to `ResolvedCanvas`, and the upgrade of a text point |
| `crates/sda-core/src/resolve.rs` | `ResolvedRun` gains underline and strike |
| `crates/sda-render/src/text.rs` | `rasterize_box`, underline and strike |
| `crates/sda-render/src/canvas.rs` | The compositor. New file. |
| `crates/sda-render/src/scene.rs`, `lib.rs` | `Layer::Canvas` |
| `crates/sda-core/tests/slide_*_test.rs` | Five test files, one per core task |
| `crates/sda-render/tests/canvas_test.rs` | Compositor tests that need no GPU |

---

### Task 1: The model and the file format

**Files:**
- Create: `crates/sda-core/src/slide/mod.rs`, `crates/sda-core/src/slide/model.rs`
- Modify: `crates/sda-core/src/lib.rs`
- Test: `crates/sda-core/tests/slide_model_test.rs`

**Interfaces:**
- Produces, all in `sda_core::slide`, all `Debug, Clone, PartialEq, Serialize, Deserialize`:

```rust
pub const FORMAT: u32 = 1;
pub const CANVAS: (f32, f32) = (720.0, 405.0);

pub struct Document { pub format: u32, pub slides: Vec<Slide> }
pub struct Slide { pub id: u32, pub background: Background, pub items: Vec<Entry> }

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Background { LiveTheme, Theme { name: String }, Picture { asset: String }, Color { color: Rgba } }

#[serde(untagged)]
pub enum Entry { Item(Item), Unknown(serde_json::Value) }

pub struct Item {
    pub id: u32,
    pub rect: Rect,
    pub rotation: f32,   // degrees about the center
    pub opacity: f32,    // 0 to 1
    pub locked: bool,
    pub group: Option<u32>,
    #[serde(flatten)] pub kind: Kind,
}
#[derive(Copy)] pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind { Text(TextBox), Image(Picture), Shape(Shape) }

pub struct TextBox {
    pub paragraphs: Vec<Paragraph>,
    pub style: CharStyle,
    pub v_align: VAlign,
    pub padding: f32,
    pub overflow: Overflow,
    pub fill: Option<Rgba>,
    pub shadow: Option<Shadow>,
    pub outline: Option<Outline>,
}
pub struct CharStyle { pub font: Font, pub size: f32, pub bold: bool, pub italic: bool, pub underline: bool, pub strike: bool, pub color: Rgba }
pub struct StylePatch { pub font: Option<Font>, pub size: Option<f32>, pub bold: Option<bool>, pub italic: Option<bool>, pub underline: Option<bool>, pub strike: Option<bool>, pub color: Option<Rgba> }
pub struct Paragraph { pub text: String, pub spans: Vec<Span>, pub align: HAlign, pub spacing: f32, pub bullet: Bullet, pub level: u8 }
pub struct Span { pub start: usize, pub end: usize, pub style: StylePatch }
pub enum Overflow { Shrink, Clip, Grow }      // default Shrink
pub enum Bullet { None, Dot, Number }         // default None
pub struct Picture { pub asset: String, pub fit: Fit, pub crop: Option<Rect>, pub radius: f32 }
pub enum Fit { Contain, Cover }               // default Contain
pub struct Shape { pub shape: ShapeKind, pub fill: Option<Rgba>, pub stroke: Option<Stroke>, pub radius: f32 }
pub enum ShapeKind { Rect, Ellipse, Line }
pub struct Stroke { pub color: Rgba, pub width: f32 }

impl Document {
    pub fn new() -> Document;                 // format FORMAT, one empty slide with id 1 and LiveTheme
    pub fn read_only(&self) -> bool;          // format > FORMAT
}
impl Slide {
    pub fn items(&self) -> impl Iterator<Item = &Item>;   // known items in z order
    pub fn item(&self, id: u32) -> Option<&Item>;
    pub fn item_mut(&mut self, id: u32) -> Option<&mut Item>;
    pub fn next_id(&self) -> u32;             // one above the highest id in use, at least 1
    pub fn add(&mut self, rect: Rect, kind: Kind) -> u32;  // on top, rotation 0, opacity 1
    pub fn remove(&mut self, id: u32) -> Option<Item>;
}
impl StylePatch { pub fn over(&self, base: &CharStyle) -> CharStyle; pub fn is_empty(&self) -> bool; }
```

`Rgba`, `Font`, `HAlign`, `VAlign`, `Shadow` and `Outline` come from `sda_core::theme`. Every field has a serde default so a short file loads. `rotation`, `locked`, `group`, `fill`, `shadow`, `outline`, `crop` and an empty `spans` are left out of the JSON when they hold their default. `opacity` defaults to 1, `spacing` to 1.1, `padding` to 8.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_document_round_trips_through_json() {
    // One slide with a text box, an image and a shape, every field set to a value
    // that is not its default. to_string then from_str gives an equal Document.
}

#[test]
fn a_short_file_loads_with_defaults() {
    // {"slides":[{"id":1,"items":[{"id":1,"type":"text","rect":{"x":0,"y":0,"w":100,"h":50}}]}]}
    // loads. format == 0, opacity == 1.0, overflow == Shrink,
    // background == LiveTheme, paragraphs is empty.
}

#[test]
fn an_unknown_item_survives_a_round_trip() {
    // A slide whose items hold a known text item and {"id":7,"type":"chart","series":[1,2]}.
    // items() yields only the text item. After to_value the chart object is equal to the input.
}

#[test]
fn a_newer_format_is_read_only() {
    // {"format": 2, "slides": []} gives read_only() == true. Document::new() gives false.
}

#[test]
fn ids_never_repeat_after_a_remove() {
    // add three items, remove the one with the highest id, add again:
    // the new id differs from every id still in the slide. An unknown entry with "id": 40
    // makes next_id() 41.
}

#[test]
fn a_patch_over_a_base_sets_only_what_it_holds() {
    // base size 30 bold false, patch bold Some(true): over() has size 30.0 and bold true.
}
```

A missing `format` loads as 0. That marks a file made before the format was frozen and is not read only.

- [ ] **Step 2: Run `cargo test -p sda-core --test slide_model_test`**

Expected: it does not compile since `sda_core::slide` does not exist.

- [ ] **Step 3: Write `model.rs` and export it from `slide/mod.rs` and `lib.rs`**

- [ ] **Step 4: Run the test of Step 2**

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(core): the model and the file format of a free form slide"
```

---

### Task 2: Text operations

**Files:**
- Create: `crates/sda-core/src/slide/text.rs`
- Modify: `crates/sda-core/Cargo.toml` to add `unicode-segmentation = "1"`
- Test: `crates/sda-core/tests/slide_text_test.rs`

**Interfaces:**
- Consumes: `TextBox`, `Paragraph`, `Span`, `StylePatch`, `CharStyle` of Task 1.
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos { pub para: usize, pub at: usize }   // at counts characters in the paragraph
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range { pub from: Pos, pub to: Pos }     // from <= to

impl Range { pub fn new(a: Pos, b: Pos) -> Range; pub fn is_empty(&self) -> bool; }

impl TextBox {
    pub fn end(&self) -> Pos;
    pub fn clamp(&self, p: Pos) -> Pos;              // into the text and back to a grapheme boundary
    pub fn next(&self, p: Pos) -> Pos;               // one grapheme on, across a paragraph end
    pub fn prev(&self, p: Pos) -> Pos;
    pub fn word(&self, p: Pos) -> Range;             // the word around p
    pub fn insert(&mut self, at: Pos, text: &str, style: &StylePatch) -> Pos;
    pub fn delete(&mut self, r: Range) -> Pos;       // gives r.from
    pub fn restyle(&mut self, r: Range, patch: &StylePatch);
    pub fn plain(&mut self, r: Range);               // drops every span part inside r
    pub fn style_at(&self, p: Pos) -> CharStyle;     // of the character before p, else of the one after
    pub fn common(&self, r: Range) -> StylePatch;    // the attributes that are equal over all of r
    pub fn text_of(&self, r: Range) -> String;       // paragraphs joined by \n
}
```

Rules:

* A box always has at least one paragraph. Every operation repairs that.
* `insert` puts `text` at `at`. A `\n`, `\r\n` or `\r` splits the paragraph. The new paragraph copies alignment, spacing, bullet and level. The inserted characters get exactly `style`. An empty patch means the base style. Spans after the insert shift. A span that holds `at` in its inside is split around the new text when `style` differs from it and grows when `style` equals its patch.
* `delete` removes the range and joins the two paragraphs at its ends. The joined paragraph keeps the paragraph style of the first.
* `restyle` sets the fields of `patch` that are `Some` on every character of the range and leaves the other fields as they were.
* After every operation the spans of a paragraph are sorted, never overlap, are never empty, never reach past the text, and two neighbors with an equal patch are one span. A span whose patch is empty is dropped.
* Every `Pos` an operation takes is clamped first.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn typing_inside_a_bold_span_stays_bold_and_at_its_end_takes_the_given_style() {
    // "ab" with bold on 0..2. insert at 1 "X" with bold: one span 0..3.
    // insert at end "Y" with an empty patch: the span stays 0..3 and the text is "aXbY".
}

#[test]
fn an_insert_with_another_style_splits_the_span_it_lands_in() {
    // "abcd" bold 0..4. insert at 2 "X" with italic only:
    // spans are bold 0..2, italic 2..3, bold 3..5.
}

#[test]
fn a_line_break_splits_the_paragraph_and_keeps_its_style() {
    // One right aligned paragraph "hello world" with a red span on 6..11.
    // insert at 5 "\n": two paragraphs, both right aligned, "hello" and " world",
    // the red span is 1..6 in the second. The returned Pos is para 1, at 0.
}

#[test]
fn a_delete_across_two_paragraphs_joins_them() {
    // "one" and "two", delete from (0, 2) to (1, 1): one paragraph "onwo". Returns (0, 2).
}

#[test]
fn restyle_sets_only_the_given_fields() {
    // "abcdef" with color red on 0..6. restyle 2..4 with bold: the range 2..4 is red and bold,
    // 0..2 and 4..6 are red and not bold. common(0..6) has color Some(red) and bold None.
}

#[test]
fn plain_removes_the_style_of_the_range_only() {
    // "abcdef" bold 0..6. plain 2..4: spans are bold 0..2 and bold 4..6.
}

#[test]
fn no_operation_splits_a_grapheme() {
    // Text "s\u{0326}a" and a family emoji. next from 0 lands after the whole cluster.
    // clamp of a Pos inside the cluster moves it to a boundary. delete of a range that starts
    // inside it removes the whole cluster. The text is valid and holds no lone combining mark.
}

#[test]
fn positions_past_the_end_are_clamped_and_never_panic() {
    // insert, delete, restyle, style_at and word with para 99 and at 9999 on a one word box.
}

#[test]
fn word_gives_the_word_around_the_position() {
    // "Sfânt, sfânt" at 2 gives 0..5. At 6, on the space, gives an empty range at 6.
}

#[test]
fn style_at_reads_the_character_before() {
    // "ab" with bold on 0..1 and base size 30: style_at(1) is bold, style_at(2) is not,
    // style_at(0) is bold since nothing is before it.
}
```

- [ ] **Step 2: Run `cargo test -p sda-core --test slide_text_test`**

Expected: it does not compile since `Pos` does not exist.

- [ ] **Step 3: Write `text.rs`**

Find grapheme boundaries with `unicode_segmentation::UnicodeSegmentation::grapheme_indices` and word bounds with `split_word_bound_indices`. Keep one private `normalize` that every operation ends in.

- [ ] **Step 4: Run the test of Step 2**

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(core): text operations of a slide text box"
```

---

### Task 3: Geometry

**Files:**
- Create: `crates/sda-core/src/slide/geom.rs`
- Test: `crates/sda-core/tests/slide_geom_test.rs`

**Interfaces:**
- Consumes: `Rect`, `Slide`, `Item` of Task 1.
- Produces:

```rust
pub const MIN_SIZE: f32 = 8.0;          // points
pub const ROTATE_ARM: f32 = 24.0;       // the rotate handle sits this far above the top edge

#[derive(Debug, Clone, Copy, PartialEq)] pub struct Pt { pub x: f32, pub y: f32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Handle { N, NE, E, SE, S, SW, W, NW, Rotate }
#[derive(Debug, Clone, Copy, PartialEq)] pub enum Guide { V(f32), H(f32) }
#[derive(Debug, Clone, PartialEq)] pub struct Snap { pub dx: f32, pub dy: f32, pub guides: Vec<Guide> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Align { Left, Center, Right, Top, Middle, Bottom }

pub fn contains(rect: Rect, rotation: f32, p: Pt) -> bool;
pub fn bounds(rect: Rect, rotation: f32) -> Rect;                 // the upright box around a rotated rect
pub fn hit(slide: &Slide, p: Pt) -> Option<u32>;                  // the topmost item under p that is not locked
pub fn marquee(slide: &Slide, area: Rect) -> Vec<u32>;            // unlocked items whose bounds lie inside area
pub fn handles(rect: Rect, rotation: f32) -> [(Handle, Pt); 9];
pub fn handle_at(rect: Rect, rotation: f32, p: Pt, radius: f32) -> Option<Handle>;
pub fn resize(rect: Rect, rotation: f32, handle: Handle, to: Pt, keep_aspect: bool) -> Rect;
pub fn rotate(rect: Rect, to: Pt, step: bool) -> f32;             // degrees in 0..360, step snaps to 15
pub fn snap(moving: Rect, others: &[Rect], threshold: f32) -> Snap;
pub fn align(rects: &mut [Rect], how: Align);
pub fn distribute(rects: &mut [Rect], horizontal: bool);

impl Slide {
    pub fn raise(&mut self, id: u32);      // one step up
    pub fn lower(&mut self, id: u32);
    pub fn to_front(&mut self, id: u32);
    pub fn to_back(&mut self, id: u32);
}
```

Rules:

* `resize` keeps the side or the corner opposite the handle in place on the slide, also for a rotated item. No side goes under `MIN_SIZE`. A corner with `keep_aspect` keeps the ratio of `rect`. `Handle::Rotate` gives `rect` back.
* `snap` works on upright rectangles. It snaps the left edge, the center and the right edge of `moving` to the same three lines of every other rectangle and of the slide, and the same for top, middle and bottom. The nearest line inside `threshold` wins on each axis. `dx` and `dy` are what to add to `moving`. One guide per snapped axis at the line it snapped to.
* `align` with one rectangle aligns it to the slide. With more it aligns to the box around them all.
* `distribute` leaves the two outer rectangles and spaces the gaps between the others evenly. Under three rectangles it does nothing.
* The z order functions move an item past unknown entries too and do nothing for an id that is not there.
* A NaN or an infinite input is treated as 0.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_point_is_inside_a_rotated_item_only_where_it_is_drawn() {
    // rect 100,100,200,50 rotated 90. The point 200,200 is inside. The point 290,125,
    // which is inside the upright rect, is outside.
}

#[test]
fn hit_takes_the_topmost_item_and_skips_a_locked_one() {
    // Two overlapping items. hit in the overlap gives the later one. Lock it: gives the first.
    // A point on no item gives None.
}

#[test]
fn a_corner_resize_keeps_the_opposite_corner_in_place_when_rotated() {
    // rect 100,100,200,100 rotated 30. Take the slide position of the NW corner from handles().
    // resize with SE to a point 50 further out: the NW handle of the result is within 0.01
    // of where it was.
}

#[test]
fn resize_never_goes_under_the_minimum() {
    // Drag E far to the left of the west edge: w == MIN_SIZE and x is unchanged.
    // A rect with w 0, with w -5 and with NaN gives a finite rect with w >= MIN_SIZE.
}

#[test]
fn a_corner_resize_with_keep_aspect_keeps_the_ratio() {
    // 200 by 100, SE dragged to +100,+10: w / h is 2 within 0.01.
}

#[test]
fn rotate_points_the_top_at_the_cursor_and_snaps_in_steps() {
    // Cursor right of the center gives 90. Cursor at an angle of 97 degrees with step gives 90.
}

#[test]
fn snap_pulls_an_edge_to_the_slide_center_and_names_the_guide() {
    // A 100 wide rect whose center is at x 357. Threshold 5: dx == 3.0 and guides holds V(360.0).
    // At 350 with threshold 5: dx == 0.0 and no V guide.
}

#[test]
fn snap_pulls_to_the_edge_of_another_item() {
    // moving left edge at 203, another rect with right edge at 200: dx == -3.0, guide V(200.0).
}

#[test]
fn align_left_of_three_moves_them_to_the_leftmost_edge() { /* x of all three == the smallest x */ }

#[test]
fn distribute_makes_the_gaps_equal() {
    // x 0, 30, 200 with w 20 each: the middle one ends at x 100.
}

#[test]
fn to_front_and_lower_reorder_the_items() {
    // ids 1,2,3. to_front(1) gives 2,3,1. lower(1) gives 2,1,3. raise(9) changes nothing.
}

#[test]
fn marquee_takes_only_items_fully_inside() { /* one inside, one half inside: only the first id */ }
```

- [ ] **Step 2: Run `cargo test -p sda-core --test slide_geom_test`**

Expected: it does not compile since `geom` does not exist.

- [ ] **Step 3: Write `geom.rs`**

Do `contains` and `resize` in the frame of the item: rotate the point by the negative angle about the center, work upright, rotate back.

- [ ] **Step 4: Run the test of Step 2**

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(core): geometry of slide items"
```

---

### Task 4: The undo stack

**Files:**
- Create: `crates/sda-core/src/slide/undo.rs`
- Test: `crates/sda-core/tests/slide_undo_test.rs`

**Interfaces:**
- Consumes: `Document` of Task 1.
- Produces:

```rust
pub const UNDO_CAP: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Merge { None, Typing(u32), Drag(u32) }   // the id of the item

pub struct Undo { /* private */ }
impl Undo {
    pub fn new(doc: Document) -> Undo;
    pub fn doc(&self) -> &Document;
    pub fn commit(&mut self, doc: Document, merge: Merge);
    pub fn seal(&mut self);
    pub fn undo(&mut self) -> bool;
    pub fn redo(&mut self) -> bool;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn changed(&self) -> bool;               // doc() differs from the one given to new or to saved
    pub fn saved(&mut self);
}
```

Rules:

* `commit` with a document equal to `doc()` does nothing.
* `commit` with the same `Merge` as the last commit, and not `None`, replaces the top step. Any other commit adds a step.
* `seal` ends the run, so the next commit adds a step even with the same `Merge`.
* A commit drops every redo step.
* Over `UNDO_CAP` steps the oldest is dropped.
* Documents are held in `Arc`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_typing_burst_is_one_step() {
    // Commit three documents with Typing(1). One undo gives the document of new().
}

#[test]
fn seal_starts_a_new_step() {
    // Typing(1), seal, Typing(1): two undos are needed to reach the start.
}

#[test]
fn another_item_or_another_kind_starts_a_new_step() {
    // Typing(1), Typing(2), Drag(2): three undos.
}

#[test]
fn a_commit_after_an_undo_drops_the_redo() { /* undo, commit: can_redo() is false */ }

#[test]
fn an_equal_document_adds_no_step() { /* commit doc() again: can_undo() is false */ }

#[test]
fn the_cap_drops_the_oldest_step() {
    // UNDO_CAP + 5 commits with Merge::None. Undo until false: exactly UNDO_CAP undos,
    // and doc() is then the fifth commit, not the start.
}

#[test]
fn changed_follows_the_saved_mark() {
    // new: false. commit: true. saved(): false. undo: true. redo: false.
}
```

- [ ] **Step 2: Run `cargo test -p sda-core --test slide_undo_test`**

Expected: it does not compile since `Undo` does not exist.

- [ ] **Step 3: Write `undo.rs`**

- [ ] **Step 4: Run the test of Step 2**

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git commit -m "feat(core): the undo stack of the slide editor"
```

---

### Task 5: Resolve and the upgrade of a text point

**Files:**
- Create: `crates/sda-core/src/slide/resolve.rs`
- Modify: `crates/sda-core/src/resolve.rs` `ResolvedRun` near line 36, `crates/sda-render/src/text.rs` and `crates/sda-render/tests/golden_test.rs` where a `ResolvedRun` is built
- Test: `crates/sda-core/tests/slide_resolve_test.rs`

**Interfaces:**
- Consumes: the model of Task 1, `richtext::Block`, `theme::Theme`, `resolve::{ResolvedBox, ResolvedLine, ResolvedRun}`.
- Produces:

```rust
// resolve.rs, in ResolvedRun
pub underline: bool,
pub strike: bool,

// slide/resolve.rs
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCanvas { pub items: Vec<ResolvedItem> }      // z order
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedItem { pub id: u32, pub rect: Rect, pub rotation: f32, pub opacity: f32, pub kind: ResolvedKind }
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedKind {
    Text { text: ResolvedBox, fill: Option<Rgba>, padding: f32, overflow: Overflow },
    Image { path: PathBuf, fit: Fit, crop: Option<Rect>, radius: f32 },
    Shape(Shape),
}
impl ResolvedItem { pub fn key(&self) -> u64; }   // hash of what the picture of the item depends on

pub fn resolve(slide: &Slide, assets: &Path) -> ResolvedCanvas;
pub fn from_text_point(title: &Block, body: &Block, theme: &Theme) -> Slide;
```

Rules:

* `resolve` keeps the z order, drops unknown entries and drops a text box with no character.
* A text item gives a `ResolvedBox` whose frame is the whole box, 0 0 1 1, with `wrap` on and `max_pt` none. One `ResolvedLine` per paragraph with its alignment and spacing. One run per stretch of equal style, with `TextSize::Pt`. Shadow and outline of the box go on every run. `superscript` is false. Bullets and levels are not drawn in this phase.
* An image item gets `assets.join(asset)` as its path.
* `key` covers the kind and the size of the rect. It does not cover `x`, `y`, `rotation`, `opacity` or `id`, so a moved item keeps its picture.
* `from_text_point` gives one slide with a `LiveTheme` background. A title that is not blank becomes a text box across the top third. A body that is not blank becomes a text box under it. With only one of the two the box is centered and takes the middle. The frames stay inside the margin of the theme. The base style of each box is copied from the theme: font, color, bold, and a size in points. The title is bold and 1.4 times the body size. Bold and color spans of the block become spans of the paragraph. A line break in a block starts a new paragraph. Both boxes are centered.
* Every other place that builds a `ResolvedRun` sets `underline` and `strike` to false.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_text_item_resolves_to_one_line_per_paragraph_and_one_run_per_style() {
    // A box with base size 30 and two paragraphs. The first is "Hello world" with a span on 6..11
    // that sets underline and size 40. The result has two lines. The first has two runs:
    // "Hello " at Pt(30.0) with underline false, "world" at Pt(40.0) with underline true.
}

#[test]
fn unknown_entries_and_empty_boxes_are_left_out_and_the_order_is_kept() {
    // Items: shape id 1, unknown, empty text id 2, image id 3. The ids of the result are 1 and 3.
}

#[test]
fn the_key_ignores_place_and_rotation_and_follows_the_content() {
    // Two items equal but for x, y and rotation have one key.
    // Another w, another character or another color gives another key.
}

#[test]
fn an_image_path_sits_under_the_assets_folder() { /* path == assets.join("ab12.jpg") */ }

#[test]
fn an_old_text_point_becomes_a_title_box_over_a_body_box() {
    // title "Welcome" with bold on 0..7, body "line one\nline two" with a red span on 5..8.
    // Two text items. The first is above the second and both lie inside the canvas.
    // The first base style is bold and its size is 1.4 times the second within 0.01.
    // The second has two paragraphs and the red span is on 5..8 of its first paragraph.
}

#[test]
fn an_old_text_point_with_only_a_body_gives_one_centered_box() {
    // One text item whose center is the center of the canvas within 1 point.
}
```

- [ ] **Step 2: Run `cargo test -p sda-core --test slide_resolve_test`**

Expected: it does not compile since `slide::resolve` does not exist.

- [ ] **Step 3: Add the two fields to `ResolvedRun` and set them false at the six places that build one**

- [ ] **Step 4: Write `slide/resolve.rs`**

Hash the `Debug` text of the kind and the size for `key`, as `verse_scene` in `crates/sda-app/src/state/bible.rs` does for a slide.

- [ ] **Step 5: Run `cargo test -p sda-core` and `cargo test -p sda-render`**

Expected: PASS. No golden changed, since no run sets the new fields yet.

- [ ] **Step 6: Commit**

```bash
git commit -m "feat(core): resolve a free form slide and upgrade an old text point"
```

---

### Task 6: The compositor

**Files:**
- Create: `crates/sda-render/src/canvas.rs`
- Modify: `crates/sda-render/src/text.rs`, `crates/sda-render/src/lib.rs` for `pub mod canvas`, `crates/sda-render/Cargo.toml` to add `tiny-skia = "0.11"`
- Test: `crates/sda-render/tests/canvas_test.rs` with goldens in `crates/sda-render/tests/golden/`

**Interfaces:**
- Consumes: `ResolvedCanvas`, `ResolvedItem`, `ResolvedKind` of Task 5.
- Produces:

```rust
// text.rs
impl TextRaster {
    /// One box drawn alone into a picture of `px`. Gives the scale it shrank to, 1 for none.
    pub fn rasterize_box(&mut self, b: &ResolvedBox, px: (u32, u32), px_per_pt: f32, shrink: bool) -> (RgbaImage, f32);
}

// canvas.rs
pub const ITEM_CACHE_BYTES: usize = 256 * 1024 * 1024;
pub type Images = dyn Fn(&Path) -> Option<Arc<RgbaImage>>;

pub struct Composed {
    pub image: RgbaImage,              // straight alpha sRGB, the size asked for
    pub shrunk: Vec<(u32, f32)>,       // item id and scale, for each text box that shrank
}
pub struct Compositor { /* private */ }
impl Compositor {
    pub fn new() -> Compositor;
    pub fn compose(&mut self, text: &mut TextRaster, canvas: &ResolvedCanvas, images: &Images, size: (u32, u32)) -> Composed;
    pub fn rasters(&self) -> u64;      // how many item pictures were drawn since new
}
```

Rules:

* The 720 by 405 canvas is fitted inside `size` and centered. The scale is the smaller of the two ratios. Nothing is stretched. The picture outside the slide stays transparent.
* The picture starts fully transparent. The background of the theme is never drawn here.
* Each item is drawn once into its own picture at its size in pixels and kept under `item.key()` plus that pixel size. `compose` then paints the kept pictures in z order with the place, the rotation about the center and the opacity of each item. A moved or rotated item is not drawn again.
* Text: `rasterize_box` with `shrink` on for `Overflow::Shrink`. `Clip` and `Grow` do not shrink. `Clip` cuts at the box. `Grow` lets the text run past the bottom edge. The fill of the box is painted under the text. The padding insets the text.
* Underline and strike are lines of the color of the run, one fifteenth of the font size thick, under the baseline and through the middle of the x height.
* Image: scaled with `Fit::Contain` or `Fit::Cover` inside the rect, after the crop, with rounded corners of `radius` points. Scaling uses the bilinear filter of `tiny-skia`.
* Shape: rectangle with corner radius, ellipse inside the rect, line from the top left to the bottom right corner. Fill and stroke as given. A stroke is centered on the outline.
* `tiny-skia` works in premultiplied color. Convert going in and coming out so the result is straight alpha.
* An item under one pixel in either side, with a NaN, with a missing image or with an image that failed to decode draws nothing. The rest still draws.
* When the kept pictures pass `ITEM_CACHE_BYTES` the ones not used in this compose are dropped, oldest first.

- [ ] **Step 1: Write the failing tests**

`canvas_test.rs` needs no GPU. Copy the `check` of `golden_test.rs` so it compares a picture with a golden PNG under the same tolerance and writes it when `UPDATE_GOLDENS` is set or the file is missing. Build pictures at 320 by 180. Use only bundled fonts.

```rust
#[test] fn canvas_text_box() { /* golden: one centered text box with a fill */ }
#[test] fn canvas_underline_and_strike() { /* golden: one line with an underlined word and a struck word */ }
#[test] fn canvas_two_items_in_z_order() { /* golden: a red rectangle half under a blue ellipse */ }
#[test] fn canvas_rotated_image() { /* golden: a generated 4 by 2 checker image rotated 30 degrees with radius 6 */ }
#[test] fn canvas_cover_and_contain() { /* golden: the same wide image in two square items, one cover, one contain */ }

#[test]
fn nothing_is_drawn_where_no_item_is() {
    // One small shape in the middle. The alpha of pixel 0,0 and of 319,179 is 0.
}

#[test]
fn opacity_scales_the_alpha() {
    // A white rectangle with opacity 0.5: the alpha at its center is 127 or 128 and its color is still 255.
}

#[test]
fn a_4_by_3_output_letterboxes_the_slide() {
    // A shape that fills the whole canvas, composed at 400 by 300.
    // The slide is 400 by 225 and starts at row 37.5. Rows 0..36 and 264..300 are transparent.
    // Row 150 is opaque from column 0 to 399.
}

#[test]
fn a_moved_item_is_not_drawn_again() {
    // Compose, change x, y and rotation of the text item, compose again: rasters() is unchanged.
    // Change one character: rasters() grows by 1.
}

#[test]
fn shrink_reports_its_scale_and_clip_does_not_shrink() {
    // Ten long lines in a small box. Shrink: shrunk holds the id with a scale under 1.
    // Clip: shrunk is empty and no pixel under the bottom edge of the box is set.
}

#[test]
fn a_broken_item_draws_nothing_and_the_rest_still_draws() {
    // Items: an image whose path gives None, a rect with w 0, a rect with a NaN x,
    // a text box with size 0, one with size 5000, and a good red rectangle.
    // No panic. The center of the red rectangle is red.
}
```

- [ ] **Step 2: Run `cargo test -p sda-render --test canvas_test`**

Expected: it does not compile since `sda_render::canvas` does not exist.

- [ ] **Step 3: Add `rasterize_box` to `TextRaster`, with underline and strike**

It wraps the private `draw_box` so the box fills the picture. Read the scale from the fixed size search near line 181.

- [ ] **Step 4: Write `canvas.rs`**

- [ ] **Step 5: Run `UPDATE_GOLDENS=1 cargo test -p sda-render --test canvas_test`, look at the five new PNG files, then run it again without the variable**

Expected: PASS. Each PNG shows what its test names. Say in the report what each one shows.

- [ ] **Step 6: Run `cargo test -p sda-render` and `cargo test -p sda-app --test link_test`**

Expected: PASS. The older goldens did not change.

- [ ] **Step 7: Commit**

```bash
git commit -m "feat(render): compose the items of a slide on the CPU"
```

---

### Task 7: The canvas layer

**Files:**
- Modify: `crates/sda-render/src/scene.rs` `Layer` near line 31, `crates/sda-render/src/lib.rs` `queue_draw` and `texture` near line 458
- Test: `crates/sda-render/tests/golden_test.rs`, the unit tests at the end of `lib.rs`

**Interfaces:**
- Consumes: `Compositor`, `Composed` of Task 6, `ResolvedCanvas` of Task 5.
- Produces:

```rust
// scene.rs
pub struct CanvasLayer {
    pub canvas: Arc<ResolvedCanvas>,
    pub images: Arc<HashMap<PathBuf, Arc<RgbaImage>>>,   // decoded by the app
}
pub enum Layer { /* the four of today */ Canvas(Arc<CanvasLayer>) }
```

Rules:

* The renderer owns one `Compositor`. A canvas layer is composed at the output size and uploaded like a text layer. It fills the frame, since the compositor letterboxes inside it.
* The texture key of a canvas layer hashes the key, the place, the rotation and the opacity of every item, the paths of the images, and the output size. Never the pointer. Two layers with equal content share one texture.
* Transitions and the blank work on it as on a text layer.
* Every `match` on `Layer` in `sda-render` handles the new variant. `sda-app` does not build one yet.

- [ ] **Step 1: Write the failing tests**

`golden_test.rs`, skipped with no GPU as its other tests are:

```rust
#[test]
fn canvas_layer_over_a_color() {
    // A scene with a solid background 40,90,160 and a canvas layer with a white rounded rectangle
    // at opacity 0.5 and a text box. Golden "canvas_layer_over_a_color".
    // Also read the pixel at the center of the rectangle: each channel is between the background
    // value and 255 and none is darker than the background. A wrong alpha rule darkens it.
}
```

Unit test in `lib.rs`:

```rust
#[test]
fn two_equal_canvases_in_two_arcs_have_one_key_and_a_changed_one_has_another() {
    // Call the key function the texture cache uses on two Arcs of equal content: equal.
    // Move one item by 1 point: not equal.
}
```

Move the key into a small function so the test can call it without a device.

- [ ] **Step 2: Run `cargo test -p sda-render`**

Expected: it does not compile since `Layer::Canvas` does not exist.

- [ ] **Step 3: Add the variant, the compositor in the renderer and the key function**

- [ ] **Step 4: Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`**

Expected: both exit 0.

- [ ] **Step 5: Add a Slides section to `CLAUDE.md` and commit**

The section names the module `sda_core::slide`, the units, the unknown item rule, the read only rule, the text operation rules, the compositor and `Layer::Canvas`, and says that the app does not use them yet. Add the test files to the Tests section.

```bash
git commit -m "feat(render): a canvas layer the existing pipeline draws"
```
