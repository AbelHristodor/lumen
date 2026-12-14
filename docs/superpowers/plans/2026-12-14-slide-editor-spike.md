# Slide editor spike

Throwaway. Not a plan with tasks. No review. Nothing from it is merged.

**Spec:** `docs/superpowers/specs/2026-12-14-slide-editor-design.md`

**Branch:** `spike/slide-editor` cut from `main`. Deleted after the answers
are written down.

## What it must answer

1. Do ă â î ș ț reach a custom Iced widget on macOS, and by which path:
   the input method commit event or the text of the key press. Typed
   with the Romanian layout and with the US layout and dead keys.
2. Does a caret drawn from the cosmic-text layout sit on the right glyph
   after a line wraps, at display scale 1 and 2.
3. How long does a `tiny-skia` compose of one slide take at 1920 by 1080
   and at 3840 by 2160. How long does the texture upload take.
4. Does the key wall of the editor window still hold with the custom
   widget focused.

## What to build

One example binary, `crates/sda-app/examples/slide_spike.rs`. It may be
ugly.

* An Iced window with one custom `iced::advanced` widget. The widget
  calls `shell.request_input_method` while focused, as `text_editor`
  does in `iced_widget` 0.14.2 near line 928.
* It prints every `KeyPressed` with its `text` field and every
  `Event::InputMethod` to stdout, with a tag that names the path.
* It keeps a plain string and a caret offset. Typing inserts. Backspace
  deletes. Left and Right move.
* It draws the text through `sda_render::text::TextRaster` into an image
  at the size of the widget times the scale factor, with a wrap width
  that forces three lines.
* It draws the caret as a rectangle from a cosmic-text buffer laid out
  with the same font, size and width.
* A key prints the compose timings: a slide with two text boxes, three
  photos of 4000 by 3000 scaled and one rotated, and one rounded
  rectangle, composed with `tiny-skia` at both sizes, ten runs each,
  median and worst. Then one upload of each picture to a headless wgpu
  device from `sda_render::headless`.

## What needs a person

The agent cannot type on a keyboard layout. The owner runs
`cargo run -p sda-app --example slide_spike`, types ă â î ș ț with the
Romanian layout and with Option dead keys on the US layout, looks at the
caret after a wrap on the laptop screen and on the external screen, and
pastes the stdout back.

## What to write down

Add a section "Spike results" to the spec with the four answers and the
numbers. Then delete the branch.

## What each answer changes

* No path delivers the letters: the editor cannot be built on Iced 0.14
  as designed. Stop and rethink.
* Only the commit path works: the widget must always ask for the input
  method. This is the expected case.
* The caret is off after a wrap: lay out in points and scale the result,
  never lay out twice. Phase 2 plans for that.
* A 4K compose over about 50 ms: phase 1 keeps the plan and adds a
  prepare of the next slide ahead of go live. Over about 200 ms: go back
  to the GPU compose of the first design.
