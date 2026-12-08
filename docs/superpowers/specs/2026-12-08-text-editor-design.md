# Text editor design

Covers plan F of issue 17: items 3 and 10. The requirements are in
`2026-12-08-issue-17-requirements.md` section Plan F. The look, the states and
every string are in `2026-12-08-issue-17-ux.md` sections Editor window for a
hymn and Editor window for a text slide. This document adds the decisions on
storage, data and wiring that a plan needs. Where this document says "my
call" the agent decided it and the user has not confirmed it.

## Why

Hymn texts carry typos and the operator sees them minutes before a service.
The hymnal comes from a shared catalog and a fix there takes a push and a
sync. The operator needs to fix the text on the spot and keep the fix.

A service also has text that is no hymn and no verse: announcements, a
welcome line, a notice. Today the operator makes a picture or a PowerPoint
file for that. A typed slide inside the program is faster.

Both need a place to type text. So they share one editor window.

## Goals

1. A right click on a hymn slide opens an editor in its own system window.
   An Edit button does the same.
2. The operator fixes text slide by slide and saves. The fix stays on this
   computer and wins over the hymnal even after a hymnal update.
3. An edited hymn carries a mark. Reset brings back the hymnal text.
4. A row of buttons types the special letters of the hymn language.
5. A new kind of program point holds a typed slide with a title and a body.
6. Bold and color work on the whole text and on single words of that slide.
7. Its background is the live theme, another existing theme or a picture.
8. A saved change of something that is live shows on the projector at once,
   on the same slide and with no transition.

## Non-goals

1. Adding, removing or reordering the slides of a hymn.
2. Sending a hymn fix back to the catalog.
3. Font choice, text position and several slides in one text point.
4. Bold and color inside a hymn. The theme styles a hymn.
5. Undo inside a text box. No text field of Lumen has it since Iced gives
   none. Cancel drops every change of the window.
6. Copying the picture of a text point into the program. A program opened on
   another computer may miss the picture and then says so.
7. Writing a pptx file.

## Anti-goals

These make the feature a failure even if it works:

1. A key typed in the editor changes the projector. B blanks. Space moves a
   slide. Escape clears a search in the main window.
2. The editor window opens on the projector display in front of the hall.
3. A hymnal update or a force sync deletes a fix.
4. Lumen writes into a hymn file of a user folder or of a downloaded hymnal.
5. A save changes how many slides a hymn has.
6. Unsaved text is lost with no question when a window closes.
7. A broken edit file or a text point with a missing picture stops a hymn
   or a program from loading or from going live.

## Constraints

1. Iced 0.14. Its `text_editor` holds plain text. It has no rich text model
   and no undo. A highlighter can draw color and weight over the text.
2. The renderer needs no change. It already draws runs with their own bold
   and color. The resolver does not let a run win today: in
   `resolve.rs` a theme property that is `Set` beats the value of the run,
   and every shipped theme sets bold, color and size. So a text point cannot
   be a plain `SlideContent::Styled` slide. It needs its own path in the
   resolver. See The slide below.
3. `LiveState` holds one theme for what is live.
4. The index cache holds the parse of the source files and is reused by path
   and mtime. A fix must not force a parse of the whole library.
5. A program file with a point kind an older Lumen does not know is skipped
   whole by that older Lumen and left on disk.
6. `shortcuts::filter` gets the window id of an event and ignores it today.
7. The rule of the repo: logic in `sda-core` with unit tests, a thin app,
   workers end in one message, every UI string in three languages.

## Part 1. The editor window

Decided by the user: a real separate window.

My calls:

1. One editor window at a time. `App` holds `editor: Option<EditorState>`
   with its window id. `App::view` and `App::title` route that id to
   `view/editor.rs`. The state lives in `state/editor.rs` and the messages in
   `msg/editor.rs` as `Msg::Editor(EditorMsg)`.
2. The window opens at the position of the operator window plus 40 by 40 and
   never centered. Sizes are in the UX spec.
3. Events of the editor window never become app shortcuts. The editor has
   its own keys: save, cancel, close, next box, previous box and bold.
4. The window does not close by itself on a close request. A close request
   with changes asks in the editor footer. The same holds when the operator
   closes the main window: the editor comes to the front and asks, and the
   app quits only after Discard or after a save that worked. With no changes
   both close as today.
5. A second Edit while the editor has changes brings it to the front with a
   notice and loads nothing. With no changes it loads the new content.
6. Save runs off the UI thread and ends in one message. While it runs the
   buttons are off. A failed save keeps the text and shows the error.

Left to the builder: how `filter` learns the editor window id, since it is a
plain function today. A test must prove that a key event with the editor
window id gives no app message.

## Part 2. The hymn fix

### What the editor shows

One text box per lyric slide of the hymn, in order, with the section label
as its caption. The box holds the lines of that slide as plain text.

The thumbnails of the Hymns tab may start with a title slide that the reader
makes from the title. That slide is no box. A right click on it opens the
editor at the first box. The builder maps a thumbnail to its box with the
same rule the reader uses, and a test pins the mapping for a text song and
for a pptx hymn.

The title of the hymn is not editable. The user was asked and answered go, which the agent took as yes to this default. The title is how history rows and program points find a hymn again.

### What Save writes

One strict text song per edited hymn, made by `songtxt::write`. For a text
song the fix starts from the parsed source, so its headers and labels stay
and only the lines of the slides change. For a pptx hymn the fix is built
from the plain text of its slides.

Rules at save:

1. Empty lines inside a box are dropped.
2. A box with no text blocks Save.
3. The text is written and read back in memory before it touches the disk.
   If the read gives other slides or other lines than the boxes show, Save
   stops with a plain message. This catches a typed line that the song
   format reads as a label, a header or a repeat mark.
4. The file is written through a temp file and a rename like every state
   file of Lumen.

### Where it lives

My calls:

1. A new folder `edits` in the app data folder beside `hymnals`. `Paths`
   gains it. No sync, force sync or hymnal removal touches it.
2. One sub folder per library. A downloaded hymnal uses its code. A user
   folder uses a key made from its folder path. Inside it the fix has the
   path of the hymn relative to its library with the extension `txt`.
3. The fix is found again by that relative path. When the hymn moved, a fix
   links to the one hymn of the same library with the same number and title.
   With none or with several the fix stays on disk unused.
4. A fix of a removed hymnal stays on disk and applies again when the
   hymnal comes back.

### How it reaches the index

1. After a library is indexed and before its hymns join the searcher, a core
   function overlays the fixes of that library. It replaces the slides of
   the hymn and marks it as edited. The mark is not part of the cache, so
   the cache version stays.
2. `Hymn.path` stays the path of the source file. So program points, the
   history and the Original toggle keep working.
3. A fix file that does not parse is skipped with a log line. The hymn shows
   its hymnal text.
4. Search finds the fixed text since the overlay runs before the searcher
   is built.

### After Save and after Reset

1. The app runs the existing reindex worker. Unchanged files come from the
   cache, so it is quick.
2. When the result lands the slides of a matching live hymn are swapped in
   place through `LiveState::replace_slides` at the same slide number. This
   covers a hymn that went live from the Hymns tab and one that went live
   from a program point. With Original on the projector shows the pages of
   the pptx and nothing is swapped.
3. Reset deletes the fix file and runs the same two steps.
4. The main window shows a chip for a few seconds as the UX spec says.

### Letters

The row follows the language of the hymnal, taken from its code. A user
folder follows the app language. The letters per language are in the UX
spec. A click types the letter at the cursor of the box that had the focus
last and gives the focus back to it.

## Part 3. The text point

### Data

Decided by the user: a title and a body. Bold and color on the whole text
and on single words. A background that is a picture or an existing theme.

My calls:

1. `Point` gains a fourth kind with the tag `text`. It holds a title block,
   a body block and a look.
2. A block is plain text plus a list of spans. A span has a start and an end
   counted in characters, a bold flag and an optional color. Spans do not
   overlap. This is my pick over marks typed into the text, because marks
   would show in the box and could be broken by a stray key.
3. The look is one of three: the live theme, a named theme or a picture
   path.
4. The point is saved inside the program file. A CHANGELOG line says that an
   older Lumen skips a program that holds a text slide.

### Editing spans

1. The box is a plain `text_editor`. After each edit a core function moves
   the spans. It finds the unchanged start and the unchanged end of the old
   and the new text and shifts, grows, shrinks or drops the spans around the
   changed middle. It is pure and unit tested: typing inside a bold word,
   typing at its edges, deleting across two spans, paste, replace all.
2. Bold and a color act on the selected characters, or on the whole block
   with the cursor when nothing is selected. Bold on a selection that is all
   bold turns it off. Plain removes bold and color.
3. The box draws bold and color through a highlighter fed from the spans. If
   that proves too slow the boxes stay plain and the preview alone shows the
   style. The builder decides after a spike and says which in the plan.
4. Text typed at the end of a span joins it. Text typed just before a span
   does not.

### The slide

1. The point makes one slide of a new content kind in `sda-core::resolve`
   next to `Styled` and `Verses`. Its resolver gives a span the last word:
   the bold and the color of a span win over the theme. Text outside a span
   takes the bold and the color of the theme. Font, shadow, outline and
   opacity always come from the theme.
2. The title is the first line. It is bold and larger than the body by a
   fixed factor. Each line of the body is one line of the slide.
3. Long lines wrap. My call: announcements are sentences, and a text song
   box does not wrap, so one long line would shrink the whole slide. The box
   is built like the verse box with `wrap` on and the cap of `VERSE_MAX_PT`.
   A line break the operator typed is kept.
4. The text is centered.
5. An empty title gives a slide with the body alone. An empty body gives the
   title alone. Both empty blocks Save.
6. The slide is built at once on the UI thread. It needs no worker.
7. Tests in `resolve_test.rs` pin it under a shipped theme: a bold span is
   bold while its neighbors are not, a colored span keeps its color, plain
   text has the theme color, the title is larger than the body, a long line
   wraps.

### The look of one point

1. `LiveState` gains an optional theme that belongs to the presentation that
   is live. Going live with a text point sets it from the look. Every other
   go live and Stop clear it. The scene uses it in place of the live theme
   while it is set. `Config.active_theme` never changes.
2. A named theme is read from the themes the app has loaded. A theme that is
   gone falls back to the live theme and the row warns.
3. A picture look is the live theme with its background replaced by that
   picture. The text style stays the one of the live theme. The picture
   loads through the existing background worker.
4. A picture that is gone falls back to the background of the live theme.
   The row warns and has Locate. The point can still go live.
5. The Program preview, the row thumbnail, the editor preview and the Live
   pane draw the same look as the projector.

### Where it starts and how it is opened again

1. The results of the add box end with a New text slide entry while results
   show, and the no match card has it too. It opens the editor with the
   query as the title. Save adds the point after the selected row. Cancel
   adds nothing.
2. A right click on the row or on its preview opens it again. So does the
   Edit button in the actions.
3. Save on a point that is live swaps its slide in place.
4. When the point is removed or the program is switched while its editor is
   open, the editor says so and Save is off.

## Plans

* `docs/superpowers/plans/2026-12-08-editor-window-and-hymn-fix.md` covers
  steps 1 to 3 below.
* `docs/superpowers/plans/2026-12-08-text-slide-point.md` covers steps 4 to 6.

## Order of work

1. The window: open, close, the two close questions, the key wall. No
   content yet beyond a title.
2. The hymn fix in the core: write, read back check, overlay, relink.
3. The hymn editor: boxes, letters, Save, Reset, the mark, the live swap.
4. The text point in the core: data, spans, the slide.
5. The look of one point in the live state.
6. The text editor view and the add box entry.

Each step ends in working software. Steps 1 to 3 can ship without 4 to 6.

## Risks

1. The close handling of the main window changes. A mistake there can leave
   Lumen unable to quit or quit with a projector window left open. It needs
   a hand check on macOS, Windows and Linux.
2. Focus and selection after a click on a letter or a format button are only
   known from reading the Iced source. A spike in step 1 must confirm them.
3. A text song with chords may lose them in a fix. The builder checks what
   the plain text of a slide drops and blocks Edit for such a hymn if the
   loss is real.
4. The theme of one point touches the scene path of every live slide. The
   golden tests of the renderer and the live tests must stay green.
5. The background changes with a hard cut when a text point with its own
   look goes live or leaves, while the text fades. A video background of the
   live theme starts over afterwards. The user was asked and answered go,
   which the agent took as yes to the hard cut for the first version. A
   crossfade of backgrounds needs renderer work and is left out.
