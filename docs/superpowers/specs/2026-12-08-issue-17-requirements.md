# Issue 17 requirements

Settled answers for the plans of issue 17. One section per plan. Each plan
file is written from its section.

## Files

| What | File |
|---|---|
| UX spec for every new surface with states and strings | `docs/superpowers/specs/2026-12-08-issue-17-ux.md` |
| Plan A | `docs/superpowers/plans/2026-12-08-hymns-live-control.md` |
| Plan B | `docs/superpowers/plans/2026-12-08-continuous-bible-reading.md` |
| Plan G | `docs/superpowers/plans/2026-12-08-powerpoint-file-types.md` |
| Plans E and D | `docs/superpowers/plans/2026-12-08-program-live-pane-and-media-explorer.md` |
| Plan F design | `docs/superpowers/specs/2026-12-08-text-editor-design.md` |
| Plan F part 1 | `docs/superpowers/plans/2026-12-08-editor-window-and-hymn-fix.md` |
| Plan F part 2 | `docs/superpowers/plans/2026-12-08-text-slide-point.md` |

Build order: A, B, G, then E and D, then F part 1, then F part 2. G goes before E and D since the
explorer shows the new slide file types.

## Calls made after the UX pass

The user asked for a smooth experience in every case. A UX pass then added
these calls. The user has not confirmed them one by one.

1. Hymns: the live slide carries a LIVE tag and the Preview head says that a
   click shows the slide. Go Live and Enter on the live slide do nothing. A
   hymn whose live slide count differs from its thumbnails is not live.
2. Bible: a click that presents makes that verse the selection. Cmd or Ctrl
   click selects without presenting. The pane header says which mode a click
   is in.
3. Program: the Live pane hides under 1128 wide or when the explorer would
   get under 180 high. It shows a Blank tag and a Projector off tag.
4. Explorer: at most 200 tiles, a double click adds once, one converter run
   at a time and none while a live video plays.
5. PowerPoint: the row has a Detect again button and the preview explains
   what to install. A converter found later loads the waiting rows.
6. Editor: an Edit button beside the right click. The window never opens on
   the projector display. Its keys never reach the projector. Closing with
   changes asks first.

## Split and order

| Plan | Items | Size |
|---|---|---|
| A. Hymns live control | 1 and 2 | Small |
| B. Continuous Bible reading | 5 and 8 then 4 | Medium |
| C. Versions everywhere | 6 | Dropped |
| E. Live pane on the Program tab | 9 | Medium |
| D. Media explorer | 11 and part of issue 13 | Medium |
| F. Text editor | 3 and 10 | Large. Design first. |
| G. PowerPoint files | 7 | Small |

## Plan A. Hymns live control

Status: settled.

Decided by the user:

1. While the hymn selected on the Hymns tab is the live hymn the thumbnail
   highlight and the preview follow the live slide.
2. A click on a thumbnail of the live hymn jumps the projector to that slide.
3. A click on a thumbnail of a hymn that is not live only previews it. Enter
   or Go Live starts it.

Calls made by the agent:

1. A hymn that went live from a program point counts as live on the Hymns tab
   when the same hymn is selected there. The match is by `Source::Hymn` path.
2. With another hymn selected the preview does not move and the projector is
   not touched.

Code facts checked at `ed26989`:

* `Msg::PreviewSlide` in `app.rs` only sets `present.preview_slide`.
* `App::after_live_move` calls only `program::follow_live`.
* `ProgramMsg::PreviewPage` in `state/program.rs` is the pattern to copy. It
  jumps the live slide when the selected point is the live point.

Tests to write. Each must fail on today's code:

* Right on a live hymn moves `present.preview_slide`.
* A thumbnail click on the live hymn moves `live.present.index`.
* A thumbnail click on a hymn that is not live leaves the live state as it was.

## Plan B. Continuous Bible reading

Status: settled.

Decided by the user:

1. Next on the last live verse shows the following verse. One verse per press
   and alone on the slide.
2. Past the last verse of a chapter it goes to verse 1 of the next chapter.
3. A click selects as today while nothing from the chapter is live. Once a
   verse of the chapter is live a plain click on another verse puts it live.
   Shift click and drag still pick a range and Enter presents it.

Calls made by the agent. The user saw them and did not object:

1. Stepping stops at the last verse of the book.
2. Prev on the first verse steps back one verse. It stops at the first verse
   of the book.
3. The stepping is built once in the live state. It works on the Bible tab
   and for a Bible point of a program. The user confirmed both. The saved point is not changed. Next point still
   jumps to the next point.
4. The Live strip title and the slide footer name the verse on screen.
5. Extra versions stay on the slide while stepping under the rules of today.
6. The verses pane marks the live verse. It moves to the next chapter with it
   only while the operator still looks at the live chapter.
7. A press that turns into a drag never presents. The click presents on
   release.

Code facts checked at `ed26989`:

* `Presentation::next` in `sda-core/src/present.rs` clamps at the last slide.
* `BibleMsg::Press` in `state/bible.rs` toggles the verse and starts a drag.
* `BibleMsg::Present` puts the selection live.

Build order: stepping first for items 5 and 8. Then the click for item 4.

## Plan C. Versions everywhere

Status: dropped by the user. No complaint stands behind item 6.

Found while checking. Not planned:

* A Bible point takes the extra versions picked on the Bible tab at that
  moment through `slides_for`. It does not store its own set.
* `same_chapter_shape` drops an extra version with no notice.

## Plans E and D. Program tab layout and media explorer

Status: settled. Build E first and D second. The mockup the user picked is
option C in `.superpowers/brainstorm/49200-1796722762/content/program-layout.html`.
No separate design document.

Decided by the user:

1. The Program tab has three columns. The list is on the left. The Preview is
   in the middle. The right column holds Live on top and the media explorer
   below.
2. The bottom Live strip stays on every tab.
3. The explorer is a widget of Lumen. It is not the file window of the system.
   It opens at the last folder the operator used and at the home folder the
   first time.
4. A click on a file adds it to the program. A click on a folder opens it.
5. Each file tile shows a small picture and the name.

Calls made by the agent. The user saw them and did not object:

1. The Live pane is a picture only. All controls stay in the strip.
2. The explorer lists folders first and then only the files `media::kind_of`
   accepts. It has an up button and shows the path.
3. The last folder is saved in the config.
4. The folder is read again when the Program tab opens and on a refresh
   button. No file watcher.
5. A pptx tile shows the true first page when a converter exists. With none
   it shows the parsed text of the first page.
6. Tile pictures load in the background through workers.
7. The Add files button and the three files in the add box stay.
8. An added file goes after the selected point as every other add does.
9. This closes the folder listing part of issue 13. The share link and the
   Dropbox guide stay in issue 13.

Code facts checked at `ed26989`:

* `view/program.rs` `show` is `row![deck(app), preview(app)]`.
* `view/shell.rs` `show` puts `live_strip::show` under every tab.
* `media::list_media` lists the media files of one folder.
* `program::add` in `state/program.rs` turns paths into file points.
* The Live pane needs its own `scene_view` key.

## Plan F. Text editor

Status: settled.
Large. Gets a design document before its plan.

### Hymn text edit

Why: hymn texts have typos and the operator wants to fix them on the spot.

Decided by the user:

1. A right click on a slide of a hymn opens an editor in its own system
   window. Not a card over the main window.
2. The editor lists the slides one under the other. Each slide is a text box.
3. A row of buttons gives the special letters of the hymn language. A click
   puts the letter at the cursor.
4. Save keeps the fix on this computer. The local copy wins over the hymnal
   even after a hymnal update.
5. An edited hymn carries a mark and Reset brings back the hymnal text.

Calls made by the agent. The user saw them and did not object:

1. The right click works on the slide thumbnails of the Hymns tab. The window
   opens scrolled to that slide.
2. The editor changes text only. It does not add or remove or reorder slides.
3. Each edited hymn is one text song file in a new edits folder of the app
   data. Sync and force sync never touch it.
4. A hymn in a user folder is stored the same way. Lumen never writes into the
   user's own files.
5. A saved fix shows at once in search and on the projector if that hymn is
   live.
6. The letters come from the hymnal language. Romanian and Italian get a row.
   English gets none.
7. One editor window at a time with Save and Cancel and Reset.
8. A pptx hymn can be edited too. The saved copy is a text song so the hymn
   then takes the look of the theme. The Original toggle still shows the
   untouched pptx.

Code facts checked at `ed26989`:

* `songtxt::write` gives the strict text form of a song.
* No view uses a right click today.
* The projector windows show that the Iced daemon can open more windows.

### Custom text slide

Why: announcements and similar text that is no hymn and no verse.

Decided by the user:

1. A new kind of point holds typed text.
2. It has a title and a body.
3. Bold and color work on the whole text and on single words.
4. The background is a picture the operator picks or one of the existing
   themes.

Calls made by the agent. The user saw them and did not object:

1. One text point is one slide.
2. It opens in the same editor window as the hymn edit with the same row of
   special letters. The row follows the app language.
3. The operator selects words and presses a Bold button or a color swatch. A
   small preview of the slide in the window shows the result.
4. Single word bold and color exist only for text points. Hymn edits stay
   plain text.
5. With no pick the point uses the live theme. A picked theme or picture
   applies to that point only.
6. The text is centered and sized to fit the way hymn text is.
7. The point is saved inside the program file. It is made from a New text
   slide entry of the add box. A right click on its row or its preview opens
   it again.
8. Font choice and text position and several slides per point are left out.

## Plan G. PowerPoint files

Status: settled.

From the user: the operator added a PowerPoint file and Lumen answered with
the skipped message of `media_skipped_fmt`. So `media::kind_of` gave `None`
and the file was not a `.pptx`.

Calls made by the agent. The user saw them and did not object:

1. Lumen accepts `.ppsx` and `.ppt` and `.pps` and `.odp` next to `.pptx`.
2. A `.ppsx` file has the same inside as a `.pptx` and goes through the pptx
   reader.
3. `.ppt` and `.pps` and `.odp` need the as-is converter. With none the row
   says so and the point cannot go live.
4. The explorer of plan D lists these types too.
5. Pictures of a `.pptx` with no converter are left out.

Code facts checked at `ed26989`:

* `media::kind_of` in `sda-core/src/media.rs` maps only `pptx` to `Kind::Pptx`.
* `program::add` counts a file with no kind in `skipped`.
* `asis.rs` converts through `soffice --convert-to pdf`.
