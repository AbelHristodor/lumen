# Slide editor design

Date: 2026-12-14
Status: agreed with the owner on 2026-12-14. Nothing is built yet.

## What was asked

Replace the simple text slide editor with a real slide editor. Rich text
with fonts, sizes and colors. Images. Items that are moved and arranged
on a canvas. Built as a reusable component. Feature complete like a slide
editor.

## How this design was made

Three read only passes over the code: the data model, the renderer and
the editor with Iced 0.14. Then a council of three models judged a first
design and a fourth merged their answers. Where the council and the first
design differ, this document says which side won and why.

## Facts the design rests on

* A scene draws one slide layer that fills the frame. Three textured quad
  slots. No item list, no rotation, no shapes.
* Text is drawn on the CPU with cosmic-text 0.15 into one RGBA picture per
  slide and size. A resolved slide already holds several text boxes with
  frames. A run has font, size, bold, italic, color, shadow and outline.
  No underline.
* The slide space is 720 by 405 points, `SLIDE_PT` in `sda-render`.
* A text point is a title block and a body block with spans of bold and
  color. `Span.bold` is a plain bool. One point can hold many slides.
* Program files have no version field. An older app skips a whole program
  file that holds a point kind it does not know.
* The text point is not released. Its file format can still change.
* The Iced `text_editor` has one size for the whole editor. `rich_text`
  is read only.
* An Iced canvas cannot ask the system for text input. Checked in
  `iced_widget` 0.14.2. Only a custom widget can call
  `request_input_method`. The built in editor gets composed letters as a
  commit event.
* The Iced clipboard is text only. A file drop is a window event with no
  position.
* `tiny-skia` 0.11.4 is already compiled into the app through Iced.

## Decisions

### 1. The model

A new module `sda_core::slide`. No UI and no GPU.

* A document is a list of slides. A slide is a list of items in z order
  plus a background.
* An item has a stable id, a frame in points on the 720 by 405 canvas, a
  rotation in degrees about its center, an opacity, a locked flag and a
  kind.
* Kinds: text box, image, shape. An unknown kind in a file is skipped and
  kept. It never fails the program.
* A text box holds paragraphs. A paragraph is an object with its text,
  its spans, alignment, line spacing, bullet level and indent.
* A text box has a base style: font, size, bold, italic, underline,
  strikethrough and color. A new box copies it from the live theme once.
  After that a theme change never restyles the text.
* A span sets any of the same attributes. Every one is optional. Unset
  means the base style of its box.
* A text box has an overflow rule: shrink with a floor, clip or grow.
  Shrink is the default. The editor warns when text hits the floor.
* A text box has vertical alignment, padding, an optional fill, shadow
  and outline.
* An image holds an asset name, a fit of contain or cover, a crop
  rectangle and a corner radius.
* Images are copied into an assets folder beside the program file and
  named by content hash. A slide never breaks because a file moved.
* Font sizes are points on the 720 wide canvas. Never pixels.
* The slide is scaled evenly into each output and letterboxed on another
  aspect. Wrapping never changes between screens. The background still
  fills the output.
* The file carries a format version. A build older than the file opens
  that point read only, so it cannot wipe fields it does not know.
* The background stays a choice of the live theme, a named theme, a
  picture or a color, as `Look` is today.

### 2. Rendering: compose on the CPU

The first design drew items on the GPU into an offscreen texture. The
council chose CPU by two to one and this design follows it.

* Each item is drawn into its own cached image: text by the existing
  text code, images and shapes by `tiny-skia`.
* The cached images are painted in z order into one transparent straight
  alpha picture. That picture goes to the renderer as today's text layer.
* The projector, the previews, the transitions and the shaders do not
  change. The theme background is never baked in.
* The composed pictures can be tested as golden images with no GPU, so
  they run on every CI system.
* Rotation and shapes cost little on this path. No new shader.
* Cost: dragging an item composes again. The editor composes at preview
  size and repaints only the item that changed.
* The layer cache is keyed by content hash and budgeted by bytes. Today
  it is keyed by pointer and every edit would miss it.

### 3. Text editing in place

* The model is the one truth. Edits are explicit operations: insert at
  an offset, delete a range, set an attribute on a range. Each operation
  says how spans grow. No string diffing.
* The cursor is part of the editor state: an offset, an affinity and the
  preferred x for Up and Down. Moves and deletes go by grapheme.
* cosmic-text is used for layout only: hit test, caret rectangle and
  selection rectangles. One buffer per focused box is kept and reshaped
  after each operation. The same layout code draws the glyphs.
* The text box is a custom Iced widget. It asks for text input and takes
  letters from the commit event or from the text of a key press. It never
  builds a letter from physical keys.
* No preedit display in the first release. Romanian and Italian do not
  need it.

### 4. The editor

* The editor shows the real rendered slide. Handles, guides, caret and
  selection are drawn over it.
* It lives in the existing editor window, made larger.
* Left: the slide list. Center: the canvas. Right: the inspector. Top:
  the toolbar.
* An item list in the inspector works by keyboard, so dragging is never
  the only way to place something.
* Undo and redo keep a capped stack of whole documents. Typing bursts and
  drags merge into one step. Images are shared across steps.
* Nothing reaches the projector while editing. Save is the only way out,
  and Save of a live slide swaps it in place as it does today.

### 5. The reusable component

* `sda_core::slide` holds everything that can be a pure function: the
  model, the edit operations, hit testing, handle math, snapping and
  undo merging. All unit tested. This is the guard against silent breaks.
* `crates/sda-app/src/slide_editor/` holds the state, the messages, the
  update and the view. It never takes the app struct. A host hands it a
  document, the themes, the fonts, an asset store and the strings, and
  gets events back.
* The first host is the text point of the program.

## Phases

Each phase gets its own plan. Each one ends in working software.

| Phase | What it gives | Size |
|---|---|---|
| 0. Spike | Throwaway. Proves text input, the caret and compose speed. Gates the rest. | Small |
| 1. Format and compositor | The frozen model, resolve, the CPU compositor with goldens, the pure geometry functions. Nothing visible yet. | Large |
| 2. Rich text in place | Today's text points move to the new format. Type on the slide itself. Font, size, bold, italic, underline, strikethrough, color, alignment, line spacing. Undo and redo. Shrink to fit. | Large |
| 3. Canvas | Select, move, resize, snap, nudge. Add, delete, duplicate and copy text boxes and images. Z order. Item list. Inspector with place, size, fill, padding and opacity. | Large |
| 4. Slides | Several slides per point. Slide list with thumbnails. Add, duplicate, delete, reorder. Starting layouts. Warnings for a missing image or font. | Medium |
| 5. Extras | Rotation. Shapes: rectangle, rounded, ellipse, line. Align and distribute. Lock. Groups. Image crop and corner radius. Bullets and numbered lists. Border and shadow. | Medium |

The spike must show:

1. ă â î ș ț typed on macOS with the Romanian layout and with dead keys,
   through both the commit path and the key text path.
2. The caret on the right glyph after a wrap at two display scales.
3. The time of a compose and an upload at 1080p and at 4K.
4. The editor key wall still holds.

Windows input cannot be tested on this Mac. It is checked on a Windows
machine before phase 2 ships.

## Out of scope

Tables. Charts. Animations and builds. Video items on a slide. Pptx
export. Pptx import into editable slides. Pasting an image from the
clipboard. Preedit display. Speaker notes.

## Risks

| Risk | Guard |
|---|---|
| Romanian letters fail on one system | The spike, a test of commit handling, a Windows check |
| The format locks in a mistake, or an old build wipes new fields | Version, ids, read only for a newer file, unknown items kept |
| The caret drifts off the glyph after a wrap | Lay out once in points and only scale the result |
| A hitch on the projector at 4K or with two screens | Content hash keys, a byte budget, prepare the next slide ahead |
| A slide breaks on another computer | Copied images, a warning for a missing font |
| Keys collide: Tab, Escape, Cmd+B, inspector fields | One routing table with tests |
| Agents break the editor unseen | Pure functions in the core with unit tests |

## Calls of the planner. The owner can change each one.

1. CPU compose over GPU compose.
2. Rotation and shapes are kept and come last. The council wanted them
   cut. They are cheap on the CPU path and the request names a canvas.
3. Save stays the one way to the projector. The council asked for a
   separate Update live button because it believed each key reached the
   projector. That is not so today.
4. Old text points are upgraded one way on load. They were never
   released.
5. Fonts are the bundled ones plus system fonts, as in Themes.
6. Phase 1 ships nothing visible.

## Answers of the owner, 2026-12-14

1. Text looks the way the user set it. It does not follow the theme. So
   the model has no inherit from the theme and no box role.
2. The component is used only for text points of the program for now.
3. The phase 5 list is right. Nothing on the out of scope list is needed.

## Not verified

* Whether macOS puts a composed letter in the key press text.
* How the Windows Romanian layouts deliver ș and ț.
* The time of a `tiny-skia` compose at 4K.
* Whether the pixel floor in `text.rs` changes line breaks. Checked in
  phase 1.

Checked since: fixed text does shrink as one block down to 20 percent,
`text.rs` near line 181.
