# Media deck

Status: built 2026-11-27. Plan in `docs/superpowers/plans/2026-11-27-media-deck.md`.

## Goal

The Videos tab becomes the Media tab. The operator builds an ordered deck of
images, videos and pptx files and presents it like a hymn. Files are added by
a picker or by dropping them on the window. Rows are reordered by dragging.
Every deck action has a key.

## What exists

- The tab holds one picked video. `VideosMsg::Present` hands its `Player` to
  `LiveState::go_video`, which builds a one slide `Presentation`.
- `LiveState::next` and `prev` seek 10 s while a player is live.
- `SlideContent::Bitmap` pages are drawn with `Fit::Cover` over the theme
  background. `Layer::Video` is drawn with `Fit::Contain` over black.
- `LiveState::prune_bitmaps` drops every decoded image the live presentation
  and the theme do not use.
- The Bible tab drags across verse rows with `mouse_area` press and enter.
  `shortcuts::filter` forwards every left button release.
- `asis::render` turns a pptx into one PNG per page when LibreOffice or
  PowerPoint is found. `pptx::extract` parses the text of a pptx.
- winit 0.30 reports `FileHovered`, `FileDropped` and `FilesHoveredLeft` on
  macOS, Windows and Linux X11. It has no file drop on Wayland.

## Decisions

Settled with the owner on 2026-11-27.

1. The deck is one normal `Presentation`. All live controls work on it.
2. Left and Right always change the slide. `[` and `]` seek a video.
3. The deck lives in memory only. It is gone when the app closes.
4. A pptx can be a deck item.
5. Dragging rows is the main way to reorder.
6. One video player is open at a time. It opens when its slide becomes
   current.

## Behavior

### Deck

- An item is an image, a video or a pptx. An image is one slide. A video is
  one slide. A pptx is one slide per page.
- Add files opens a picker with multi select. A drop anywhere on the operator
  window adds the files and switches to the Media tab.
- A dropped folder adds its media files sorted by name. Subfolders are
  skipped.
- New items go to the end. A file already in the deck is added again as a
  second item.
- A file with an unknown extension is skipped and the tab says how many were
  skipped.
- Each row shows a thumbnail, the file name and its slide number. A pptx row
  shows its first and last slide number.
- A video row also shows the duration.
- A file that fails to load keeps its row and shows the reason. It adds no
  slide.
- Selecting a row previews it in the middle card. A video gets the transport
  the tab has today.
- Clear asks once before it empties the deck.

### Reorder

- Press on a row and drag. Entering another row moves the dragged item to
  that place at once.
- The cursor is a grab hand over rows and a closed hand during a drag. The
  dragged row is highlighted.
- Release ends the drag. Esc cancels it and restores the order from before
  the press.
- A press and release on the same row with no move is a plain select.
- Double click presents the deck from that row.

### Live

- Present sends the whole deck live and starts at the selected item.
- A video starts from its beginning when its slide becomes current. It goes
  black at the end. It does not advance on its own.
- When the previewed video is the start item, its preview player goes live
  and keeps its position. This is what the tab does today.
- Leaving a video slide pauses and drops its player.
- A video slide shows black until its player is open.
- Images and videos are drawn inside the screen on black. No theme applies.
- pptx pages are drawn the way hymn pages are drawn today.
- The Live strip title is the file name of the current item.
- The row of the live item has a live marker. The selection follows the live
  slide.
- While the selected item is the live video, the transport in the middle
  card controls the live player.
- A change to a live deck applies at once. The slide on screen stays.
- The live item cannot be removed and Clear is disabled while the deck is
  live.

### pptx items

- With a converter the pages are rendered through the as is pipeline and its
  cache. The parsed text pages show until the render lands.
- Without a converter the parsed text pages stay, under the active theme.

### Formats

- Images: jpg, jpeg, png, gif, webp, bmp, tif, tiff. A gif shows its first
  frame.
- An image is rotated by its EXIF orientation and scaled down to fit the
  projector size when loaded.
- Videos: mp4, mkv, mov, webm, avi, m4v, mpg, mpeg, wmv, flv, ts, 3gp, ogv.
  ffmpeg decides what plays.
- Presentations: pptx.

### Keys on the Media tab

| Key | Action |
|---|---|
| Up / Down | move the selection |
| Cmd/Ctrl+Up / Cmd/Ctrl+Down | move the selected item |
| Delete / Backspace | remove the selected item |
| Cmd/Ctrl+I | add files |
| Enter | present from the selected item |
| Esc | cancel a drag |
| `[` / `]` | seek the video 10 s |

Left, Right, 1 to 9, Space, B and Cmd/Ctrl+. keep their meaning on every tab.
Space pauses a live video and is next slide otherwise.

### Layout

```
+----------------------+------------------------------+------------------+
| MEDIA   [Add] [Clear]| PREVIEW                      | DOWNLOAD         |
|  1  [thumb] a.jpg  x | [image, video or pptx page]  | unchanged        |
|  2  [thumb] b.mp4  x | transport for a video        |                  |
| 3-9 [thumb] c.pptx x | [Present]                    | HISTORY          |
|                      |                              | unchanged        |
| drop zone when empty |                              |                  |
+----------------------+------------------------------+------------------+
```

The deck card is highlighted while files hover over the window.

## Architecture

### `sda-core`

- `media.rs`: `Kind` with `Image`, `Video` and `Pptx`. `kind_of(path)` by
  extension in any case. `list_media(dir)` sorted by name without case. The
  video extension list grows. `is_video_file` and `list_videos` stay for
  their callers.
- `deck.rs`, new and pure: `Item` with `id`, `path`, `kind`, `slides` and an
  optional `error` and `note`. The `id` is a counter, so the same file can sit in the
  deck twice. `Deck` with `push`, `remove`, `move_item(from, to)`,
  `slides()` as one flat list, `item_of_slide(index)`,
  `first_slide_of(item)` and `slide_range(item)`.
- `resolve.rs`: `SlideContent::Image(PathBuf)`. `resolve` returns `None` for
  it, as for `Bitmap` and `Video`.
- `present.rs`: `Source::Deck`.

### `sda-render`

- `Layer::Image(Arc<RgbaImage>)`, drawn with `Fit::Contain`. `Layer::Bitmap`
  keeps `Fit::Cover` for as is pages.
- One golden test, `image_contain`, with a portrait image.

### `sda-media`

- `thumb.rs`: `thumb(ffmpeg, file, width)` grabs one frame near the start as
  an `RgbaImage`. No disk cache, the deck is session only.

### `sda-app`

`VideosState` gains

- `deck: Deck` and `selected: Option<usize>`.
- `images`: decoded full size images by path. The live state prunes its own
  map, so the deck keeps its own and hands `Arc` clones over on Present.
- `thumbs`: small images by item id for the rows.
- `drag`: the dragged item and the order from before the press.
- `hover`: files hover over the window.
- `confirm_clear`: Clear was pressed once.

`VideosMsg` gains

```
Add  FilesChosen(Vec<PathBuf>)  Select(usize)  MoveSelection(i32)
Press(usize)  Enter(usize)  Release  CancelDrag  MoveSelected(i32)
Remove(usize)  RemoveSelected  Clear  PresentFrom(usize)
ImageLoaded(id, Result<..>)  VideoProbed(id, Result<..>)
PptxParsed(id, Result<..>)  PptxRendered(id, Result<..>)
```

`OpenFile` and `FileChosen` go away. `Present` presents from the selected
item. Loader results carry the item id, so a file added twice is told
apart. A dropped file arrives as `Msg::FileDropped` and is added through
`FilesChosen`.

`LiveState`

- `go_deck(presentation, player)` replaces `go_video`. `player` is the
  preview player when the start slide is its video.
- `next`, `prev` and `jump` always change the slide. The seek branches go.
- A slide change pauses and drops a player whose slide is no longer current.
- `video_pending()` returns the path of the current video slide when no
  player is open, none is opening and the last open did not fail for it.
  This mirrors `background_pending`.
- `install_player(path, player)` plays it when the current slide is still
  that path. A late result for another slide is dropped.
- `layer` maps `SlideContent::Image` to `Layer::Image` from `bitmaps`.
- `scene` uses a black background at full opacity for image slides, as it
  does for video slides.
- `prune_bitmaps` keeps the paths of `Image` slides.

`app.rs`

- `Msg::LiveVideoOpened(PathBuf, Result<Arc<Player>, String>)`.
- After `LiveNext`, `LivePrev`, `LiveJump`, `LiveSpace` and Present the app
  returns `workers::live_video`, which starts an open when
  `video_pending()` says so. This is the `pending_load` pattern of the
  Present tab.
- After every live move on a deck, `videos::follow_live` sets the selection
  and the Live strip title from the current slide.
- Every deck edit goes through `videos::edit_deck`. While `Source::Deck`
  is live it rebuilds the slides and keeps the current slide by item and
  page. It starts no transition.
- The window event listener also maps `FileDropped`, `FileHovered` and
  `FilesHoveredLeft` to `Msg::FileDropped` and `Msg::FilesHover`. Only the
  operator window acts on them.
- `release_media` needs no change. It already drops both players.

Workers

- `workers::load_image(id, path, max)`: decode, apply the EXIF orientation, scale
  to fit `max`, make the row thumbnail from the same decode.
- `workers::video_meta(id, path)`: probe for the duration and grab one
  frame.
- `workers::deck_pptx(id, path)` parses. `workers::deck_pptx_render` renders
  through `asis` when a converter exists and decodes the pages.
- Each added batch loads one file at a time, so 200 dropped photos never
  decode at once.

Shortcuts

- `Scope::Media` covers the Media tab.
- `Action::Up` and `Down` on the Media tab send `VideosMsg::MoveSelection`.
- New actions `ItemUp`, `ItemDown`, `Remove` and `AddFiles` with their rows
  and `sc_*` strings in three languages.
- `PreviewPrev` and `PreviewNext` cover the Media tab too and send
  `VideosMsg::Step`.
- `Msg::Clear` on the Media tab sends `CancelDrag`.

Strings

- `tab_videos` reads Media in English, Italian and Romanian.
- New strings for the drop hint, Add files, Clear, the confirm line, the
  skipped count and the load errors.
- `Tab::Videos`, `VideosMsg` and the `videos` modules keep their names.

## Failure handling

- An image that cannot be decoded: the row shows the decoder error. No
  slide.
- A video ffmpeg cannot open: the row shows ffmpeg's last line. No slide.
- A video that opened for the row but fails to open when its slide becomes
  current: the slide stays black, the row shows the error and the open is
  not retried until the slide is entered again.
- A pptx that cannot be parsed: the row shows the error. No slides.
- A pptx whose render fails: the parsed pages stay and the row shows a
  warning.
- An image file that disappears after it was added still shows. It was
  decoded when it was added.
- No ffmpeg yet: `ensure_ffmpeg` runs as it does today. Video rows show
  their type icon until it lands.

## Limits

- Every image stays decoded at projector size for the life of the deck.
  That is about 8 MB each at 1080p. Decode on demand when decks reach
  hundreds of photos.
- Files dropped from the system land at the end of the deck. iced gives no
  pointer position for a file drop.
- No file drop on Linux Wayland. The Add files button and Cmd/Ctrl+I work
  there.
- Switching to a video slide shows black for the time ffmpeg needs to
  start.

## Not in this version

- Saved or named decks.
- HEIC and AVIF images.
- Animated gif playback.
- Auto advance and slide timers.
- Dropping system files between two rows.

## Testing

- `sda-core`: `kind_of` for every extension and case, `list_media` order,
  `Deck` flattening, `item_of_slide`, `slide_range`, `move_item` at both
  ends.
- `sda-render`: the `image_contain` golden.
- `sda-media`: `thumb` against the fake ffmpeg script the player tests use.
- `sda-app` simulator tests:
  - files chosen become rows in order and unknown files are counted.
  - press, enter and release reorder. Esc restores the order.
  - Cmd+Down moves the selected item. Delete removes it.
  - a `FileDropped` event adds a row and switches the tab.
  - Present builds one slide per image and video and one per pptx page.
  - Right on a live video slide moves to the next slide.
  - leaving a video slide drops the live player.
  - a deck edit while live keeps the current slide.
  - the live item cannot be removed.
- The existing downloader tests stay as they are. The two file picker tests
  are rewritten for the deck.

## Phases

1. Core and renderer: kinds, `Deck`, `SlideContent::Image`, `Source::Deck`,
   `Layer::Image`.
2. Live state: `go_deck`, slide changes with one lazy player,
   `LiveVideoOpened`.
3. Tab: the deck list, Add files, select, preview, Present, thumbnails,
   errors, the keys.
4. Drag reorder, file drop, hover highlight, live sync.
5. pptx items.
6. The Media label, the shortcut sheet, the docs and the changelog.
