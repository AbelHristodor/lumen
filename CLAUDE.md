# CLAUDE.md

This file guides Claude Code when working in this repository.

## What this is

Lumen 2.6.0 is a desktop app for projecting hymns and Bible verses. It is
written in Rust with Iced 0.14 and a wgpu renderer. There is one operator
window with five tabs: Program, Hymns, Bible, Themes, Settings. A Live strip
stays visible across tabs and shows what the projector shows. The projector is
one fullscreen Iced window per output display. The outputs are
one chosen display or the screens of a saved preset.

Hymns are `.txt` song files or `.pptx` files. A text file wins over a pptx
of the same name. Search matches number, title, filename, and lyrics. It
is fuzzy and ignores accents, so `plecati` finds *Plecaţi-vă*. Hymns come
from the hymnal catalog in the repo `AbelHristodor/lumen-assets`. A catalog
index lists the hymnals, the user downloads the ones they want, and each is
checked by ETag on boot. Bibles
come from the Bible library in the same repo, under `bibles/`. A hymn of a
downloaded hymnal can have an accompaniment that plays in the music slot.
The app also checks GitHub Releases for new versions.

## Commands

```sh
cargo build --release -p sda-app      # -> target/release/lumen
cargo run -p sda-app                  # run in debug
cargo test --workspace                # everything
cargo test -p sda-core                # core tests
cargo test -p sda-core search         # one test file
cargo test -p sda-core -- matches_by_number   # one test by name
cargo test -p sda-render              # headless goldens, skip without a GPU
UPDATE_GOLDENS=1 cargo test -p sda-render     # rewrite the golden PNGs
cargo test -p sda-app                 # iced_test simulator tests
cargo test -p sda-media -- --test-threads=1   # video player, unix only
cargo clippy --workspace --all-targets -- -D warnings
RUST_LOG=warn,sda_app=debug,sda_core=debug,sda_render=debug cargo run -p sda-app
```

Log targets are `sda_app`, `sda_core`, and `sda_render`. The default filter
is `info` for all three and `warn` for every other crate. `RUST_LOG` replaces
the whole filter. Logs go to stderr and to rotating files in
`library::log_dir()`. The current file is `lumen_rCURRENT.log` and launches
append to it. It rotates at 5 MB and five rotated files are kept, about 30 MB
at most. A panic is logged with a backtrace. Release builds strip only
debuginfo so the backtrace keeps its symbol names.
Rust 1.88 or newer. `sda-app` and `sda-render` use
edition 2024 and let chains.

### Releases and distribution

- Releases are built by `.github/workflows/release.yml` by manual trigger only.
  It takes a `version` input like `v2.0.1` and a `publish` flag. Off means a
  dry run that keeps the packages as workflow artifacts. A `test` job runs
  `cargo test --workspace` and clippy on `macos-15`, `windows-latest`, and
  `ubuntu-latest`, and fails when the tag is not the Cargo version. Release
  builds use fat LTO and opt-level "s" for size. Packaging jobs:
  - `macos`: builds both Apple targets, then `packaging/macos/package.sh`
    makes `lumen-<v>-macos-universal.dmg` with an ad hoc signed Lumen.app
    and `lumen-<v>-macos-universal.tar.gz` with the same app for self update.
  - `windows`: WiX 5 builds `lumen-<v>-windows-x64.msi` from
    `packaging/windows/lumen.wxs`, a per user install in
    `%LOCALAPPDATA%\Programs\Lumen`, plus `lumen-<v>-windows-x64-portable.zip`
    and `lumen-<v>-windows-x64.tar.gz` for self update.
  - `linux` on x86_64 and aarch64: `.deb` by cargo-deb, `.rpm` by
    cargo-generate-rpm, both from `[package.metadata.*]` in
    `crates/sda-app/Cargo.toml`, an `.AppImage` by appimagetool, and a flat
    `.tar.gz`. `packaging/linux/lumen.desktop` is the menu entry.
  - `release` signs every `.tar.gz` with `zipsign` and the secret
    `UPDATE_SIGNING_KEY`, the base64 of the private key. It then checks each
    one against `crates/sda-core/update.pub` and fails when the two keys do
    not match. It adds `SHA256SUMS.txt` and takes the notes from the matching
    `CHANGELOG.md` section.
- `.github/workflows/ci.yml` runs the tests and clippy on every pull request
  and on every push to `main`. A push to another branch starts no run, so a
  branch is tested once it has a pull request. A newer commit cancels the
  older run of the same pull request or branch. Release runs go one at a
  time. A second one waits and never cancels the first.
- Self update in `update.rs` downloads the signed `.tar.gz` of its
  platform, matched by `portable_asset`, and refuses one that the key in
  `update.pub` did not sign. Linux and Windows replace the executable. An
  msi install does too, since its folder needs no admin rights. macOS
  swaps the whole Lumen.app. `stage` does the work and `Plan` lets a test
  point it at a stub server and a temp folder. `UpdateOutcome::Updated`
  turns the chip into a Restart button that sends `Msg::RestartForUpdate`.
  It is off while the projector is on. The app never restarts on its own.
  An AppImage, a deb, an rpm, a folder it cannot write, an app run from
  the dmg and a dev build on macOS report `UpdateOutcome::Available` and
  the chip opens the release page. A major version bump does the same.
  With a newer major release out, a newer minor release is not installed.
- The macOS tar.gz must be built with `COPYFILE_DISABLE=1 tar --no-xattrs
  --no-mac-metadata`. Without them tar adds `._` files and the updated app
  fails its signature check. Versions up to 2.4.4 cannot swap the macOS
  app, so those users reinstall once. They still read the portable zip on
  Windows, so keep it.
- The private signing key is not in the repo. Losing it means no install
  can update again without a manual reinstall. `verifying_keys` takes
  more than one key, so a key change ships the new public key first.
- Linux CI installs `libxkbcommon-dev libwayland-dev libxcb-render0-dev
  libxcb-shape0-dev libxcb-xfixes0-dev libgtk-3-dev libasound2-dev`.
- `install.sh` for macOS and Linux and `install.ps1` for Windows are one line
  installers. `install.sh` copies Lumen.app from the dmg on macOS and the
  portable binary plus a menu entry on Linux. `install.ps1` runs the msi.
- The hymnals are not in this repo and not in its releases. They live in
  `AbelHristodor/lumen-assets` under `hymnals/`. Every push to its `main`
  runs its Publish catalog workflow. That runs `hymnal_test.rs` of this repo
  over the catalog, then replaces the files of its release `catalog` with
  `hymnals.json`, a copy of `hymnals/index.json`, and one `<code>.zip` per
  folder. `DEFAULT_HYMNALS_URL` points at that release. The app downloads a
  hymnal on a first run or from the Hymnals dialog, and again whenever its
  ETag changes. So a push to lumen-assets reaches every app at its next
  start, with no app release.
- The accompaniments are not in git. The mp3 files of a hymnal are the files
  of the release `audio-<code>` of lumen-assets. Its `index.json` comes last
  in an upload, so the app never sees a name the release lacks. Git there
  holds only the index as `audio/<code>.json` and ignores `audio/*/`.
  `tools/accompaniments.py index <code>` and `upload <code>` of lumen-assets
  build and publish them. See `docs/adr/0001-accompaniments-are-release-files.md`.
- The entry of a hymnal in `hymnals/index.json` of lumen-assets has an
  `accompaniments` count. The app does not read it.
  `accompaniment_catalog_test.rs` checks that each `audio/<code>.json` names
  its own code, is sorted, names only hymns of `hymnals/<code>` and matches
  the count. It checks that a hymnal with a count has an index. With the
  mp3 folder on disk it also checks each file against the index. Run it
  with `LUMEN_ASSETS=<path to lumen-assets> cargo test -p sda-core --test
  accompaniment_catalog_test`. With no checkout it skips.
- `hymnals/ro_ic920` in lumen-assets holds text songs.
  `crates/sda-core/examples/convert_hymnal.rs` made them from the pptx files
  in the git history of this repo. They were fixed by hand after that run,
  so the text files are the source now. Do not run the tool over them again.
- v1.x shipped the binary `hymnal-gui` from the repo `sda_manager`. GitHub
  redirects the old repo. v1.x cannot self update to 2.x, so users reinstall
  once. The installers remove the v1.x binary, folder, and PATH entry. Config
  paths and the themes dir are unchanged from 1.x.

## Architecture

Four crates. Logic lives in the core. The renderer knows nothing about Iced.
The app stays thin.

- **`crates/sda-core`**: no UI, no GPU, unit tested. Modules: `accompaniment`, `asis`, `bible`
  with `names` and `reference`, `deck`, `downloader`, `edits`, `fit`, `fold`,
  `history`, `hymnal`, `i18n`, `index`, `library`, `media`, `model`,
  `overrides`, `pptx`, `present`, `program`, `refresh`, `resolve`, `richtext`,
  `search`, `songtxt`,
  `store`, `sync`, `theme`, `update`.
- **`crates/sda-render`**: wgpu scene renderer, tested headless with golden
  PNGs. Modules: `background`, `composite`, `fonts`, `headless`, `layer`,
  `scene`, `text`, `video`. `Renderer` owns every pipeline. `prepare` uploads
  one scene under a caller chosen key and `render` draws it into a viewport
  with a scissor. Iced shares the renderer across windows and runs `trim`
  once per window draw. It drops scenes not prepared in the last eight
  window draws.
  Scene backgrounds are one pipeline. `shaders/scene/common.wgsl`, one file
  per scene and `main.wgsl` are joined into one shader and the `kind` field
  of the uniform picks the scene.
- **`crates/sda-media`**: video and sound playback for presenting. `Player`
  runs two `ffmpeg` children per file, raw RGBA frames and f32 PCM, both
  from the same `-ss`. Frames are paced against the audio clock, a
  `SampleClock` fed by the rodio source, or a `WallClock` when there is no
  sound. Seek restarts both children. `tick` runs once per rendered frame
  from `Msg::Tick`. A file of `Kind::Audio` runs sound only, picked by its
  extension because mp3 cover art probes as a video stream. It starts no
  picture child and its frame source stays black. An `audio::Feeder`
  thread feeds the sink, so the sound plays on while no window draws.
  `tick` then only checks the end. `thumb` grabs one frame of a file for a
  deck row. Tests run
  a fake ffmpeg shell script and never open a device, so they are unix
  only.
- **`crates/sda-app`**: the Iced daemon, binary `lumen`. `build.rs`
  embeds `assets/icon.ico` on Windows. `#![windows_subsystem = "windows"]`
  hides the console on Windows. Modules:

```
main.rs          calls sda_app::run
lib.rs           run: flexi_logger file logs, panic hook, iced::daemon, bundled fonts
app.rs           App, boot, update, view(window_id), subscription, theme
msg.rs           Msg, Tab, Handoff, BgTarget, BackgroundAsset
msg/             bible.rs, downloads.rs, editor.rs, explorer.rs, hymnals.rs,
                 present.rs, program.rs, settings.rs, themes.rs, tour.rs
state/           core.rs, live.rs, present.rs, bible.rs, hymnals.rs,
                 program.rs, downloads.rs, editor.rs, explorer.rs, themes.rs,
                 settings.rs, projector.rs, tour.rs
view/            shell.rs, live_strip.rs, present.rs, bible.rs, hymnals.rs,
                 program.rs, downloads.rs, editor.rs, explorer.rs, themes.rs,
                 theme_form.rs, settings.rs,
                 screen_picker.rs, projector.rs, placeholder.rs, tour.rs
widgets/         scene_view.rs, card.rs, segmented.rs, color_picker.rs
ui_theme.rs      palette, container and button styles
shortcuts.rs     event filter
displays.rs      display-info wrapper and `resolve` for saved screens
workers.rs       Task builders for boot, sync, reindex, editor_save,
                 editor_reset, update, gpu probe,
                 backgrounds, converter detect, fonts list, open_video,
                 live_video, deck loaders load_image, video_meta,
                 audio_meta, deck_pptx, deck_pptx_render, explorer_start,
                 explorer_list, explorer_picture, accompaniments,
                 accompaniment_fetch, accompaniments_download. `searcher`
                 builds the `Handoff<Searcher>` the index builders end in
```

`Core` in `state/core.rs` holds config, strings, searcher, themes, history,
overrides, download records, the detected converter and the accompaniment
sets. `Paths` lists the
small JSON state files: `history.json`, `overrides.json`, `downloads.json`,
`window.json`, the `bibles` dir, the `hymnals` dir, the `edits` dir, the
`accompaniments` dir, the `programs` dir, and the `asis` cache
dir. Config is loaded once in `Core::load` and written only by
`Core::save_cfg`. The other files are written by `save_history`, `save_overrides`, and `save_downloads`.

### Data flow and threading

Workers never touch the UI. Every function in `workers.rs` returns an
`iced::Task` that runs the blocking core call on a tokio blocking thread and
ends in exactly one `Msg`. A panic inside becomes an `Err` string. Results
that are not `Clone`, like `Searcher`, travel in `Handoff<T>` and `update`
takes them out once.

Top level messages in `msg.rs` include `Indexed`, `Synced`, `Reindexed`,
`UpdateChecked`, `GpuProbed`, `BackgroundReady`, `AsIsRendered`,
`DisplaysListed`, `FontsListed`, `Tick`, `ProjectorClosed`, `WindowMoved`,
`WindowResized`, `SaveWindow`, `LiveVideoOpened`, `FileDropped`, and
`FilesHover`. Tab messages live in sub enums:
`PresentMsg`, `HymnalsMsg`, `BibleMsg`, `ProgramMsg`, `ExplorerMsg`,
`DownloadsMsg`, `ThemesMsg`,
`SettingsMsg`.

- Boot, `workers::boot`: index from disk, then sync every downloaded hymnal
  through `refresh::sync_installed`, then check for updates. `Ok(None)` in
  `Msg::Synced` means no hymnal changed. A first run has no `hymnals`
  folder. It installs the catalog default for the app language through
  `refresh::first_run` and ends in `HymnalsMsg::Seeded`.
  Past a first run `workers::hymnal_news` runs beside that chain and ends
  in `HymnalsMsg::News`. `workers::accompaniments` runs beside it too and
  ends in `HymnalsMsg::Accompaniments`.
- Force sync, `workers::force_sync`: deletes the downloaded hymnals and the
  index cache through `refresh::force_clean_installed`, downloads them
  again and ends in `Msg::Synced`. It never touches a user folder.
- Library folder edits, `workers::reindex`: ends in `Msg::Reindexed`.
- `workers::searcher` is the one way a worker builds a `Searcher`. Boot,
  sync, force sync and reindex all use it. It runs `edits::overlay` on the
  hymns after the index cache is written, so the cache keeps the hymnal
  text and a Reset brings it back. `install_searcher` runs
  `present::refresh_live` only for the reindex in `PresentState.live_swap`.
- `workers::gpu_probe` calls `sda_render::headless::device()` and ends in
  `Msg::GpuProbed(false)` when there is no wgpu adapter. The app shows a
  fallback banner.
- `workers::background` decodes an image or starts an ffmpeg decoder for a
  video background and ends in `Msg::BackgroundReady` for either the live
  state or the Themes tab preview.
- Downloads, Bible index and version downloads, and as-is conversion send
  their own tab messages.

`App::subscription` listens to `shortcuts::route`, window geometry events,
file drop and file hover events of the operator window, and
`window::close_events` and `window::close_requests`. It adds `window::frames` as `Msg::Tick` only while
`live.animating()` is true or the Program preview needs it. The preview needs
it while its video plays or while it waits for its first frame. Idle frames
cost nothing.

### UI conventions

- Search runs only when the query changed.
- While the selected hymn is the live hymn the Hymns preview follows the
  live slide through `present::follow_live` and a thumbnail click jumps the
  live slide. A hymn live from a program point counts. A click on a hymn
  that is not live only previews. Go Live on the live slide does nothing.
  In that mode the live tile and the Preview head carry the LIVE tag and
  the head shows `hymn_live_hint` and the live slide number.
- The Hymnals dialog follows the Bibles dialog and reuses its Download,
  Remove and license strings.
- `scene_view` is the only widget that draws a slide. The Hymns preview, the Program preview,
  the thumbnails, the Live strip, the Themes preview, and the projector all
  call it with a `Scene` from `sda-render`. Every call site on one screen
  passes a different stable key, because Iced prepares all scenes before it
  renders any.
- A slide is resolved by `sda_core::resolve` from a `Theme` plus a
  `SlideContent`. `SlideContent` is `Styled` for parsed hymns, text songs
  and pptx, `Verses` for Bible verses, `Bitmap` for as-is pages, `Image`
  for a picture of the program, `Video` for a video file, or `Text` for a
  text point. Theme properties are `Prop<T>`.
  `Set` wins, `Inherit` takes the pptx value when the file has one, and the
  fallback otherwise.
- A preset is a name plus a list of saved screens. A saved screen is a
  `ScreenRef` with a display name and a rectangle in logical points.
  `Display` has a `name` because a display index changes after a replug.
  The name drops the trailing number in parentheses that macOS adds to
  equal monitors.
  `displays::resolve` matches saved screens in two passes. Same name and
  same rectangle wins first. Then same name and same size takes the first
  free display. One display goes to one saved screen at most. Settings
  Display has a Presets group. It shows with three or more displays or once
  a preset exists. Its messages are `SettingsMsg::PresetAdd`, `PresetName`,
  `PresetScreen` and `PresetRemove`. An edit moves open windows at once.
- Auto text size uses `sda_core::fit`. Text is rasterized by `sda-render::text`
  with cosmic-text at the target size, so size is part of the texture key.
- `LiveState` holds the `Presentation`, the theme, the outgoing slide, and the
  transition clock. The Live strip and the projector both build their `Scene`
  from it.
- `LiveState.own` is the theme of a live text point. It wins over `theme`
  while set. `shown_theme` gives `own`, else `theme`, and every drawing
  place and the background worker read it. `LiveState.look` keeps the
  `Look` of the live text point apart from its row. So a removed or
  cleared live text point still follows a change of the active theme
  through `program::restyle_live`. `go`, `go_deck` and `stop` drop both,
  so the background cuts hard. `set_own` keeps the video decoder of the
  active theme running under a picture. `video_for` names the background
  the decoder belongs to. The next hymn then shows its video with no black
  frame. A text point whose own theme has a video swaps the decoder.
- The projector is one Iced window per output display with no decorations.
  `App.projectors` lists each window id and its display index.
  `state/projector.rs` holds `outputs`, `retarget`, `choose_display`,
  `choose_preset`, `display_of`, `Target`, `targets` and `active_target`.
  A close request only comes from the OS and `Msg::ProjectorClosed` forgets
  that window. The others stay open. Stop closes every window. A projector
  keeps the default `exit_on_close_request`, so Iced closes it itself.
- The operator window and the editor window set `exit_on_close_request`
  off. Their close button sends `Msg::CloseRequested`. On the operator
  window a changed editor holds the quit. The editor asks Quit Lumen
  without saving and gets the focus. Otherwise `App::quit` releases the
  media and ends Lumen. On the editor window it asks first when the text
  changed.
- The place of the operator window is saved in `window.json`. Windows
  reports a minimized window with no size at `-32000`, so
  `Msg::SaveWindow` writes nothing while the size is zero. `App::boot`
  drops a saved place that `WindowGeom::on_a_display` finds on no
  connected display and opens centered.
- Each projector window draws the scene under its own key and at the size of
  its own display. `program::projector_size` is the largest output.
- App palettes live in `ui_theme.rs` as `AppTheme` variants: Graphite,
  Lumen, Ember, Dawn. The active one is a process wide atomic read through
  `ui_theme::palette()`, saved as `Config.app_theme`, picked in Settings
  under App theme. A new palette is one `Palette` const plus one variant.
- `i18n::Strings` has every UI string. Tabs take their label from it.
- The Themes editor shows a Hymn or Bible sample. Verse and reference edits
  switch it to Bible.
- Every color in the Themes editor is drawn by `color_field` in
  `theme_form.rs`: a hex field and a swatch. A click on the swatch opens the
  color picker, a card over the tab built by `picker_card` in
  `view/themes.rs`. `ThemesState.picker` holds the field and its hue,
  saturation and value. `widgets/color_picker.rs` is the canvas with the
  square and the hue strip. It keeps no color and sends each drag as
  `ThemesMsg::PickerHsv`. The picker keeps the alpha the field had. Escape
  or a click outside closes it.
- The Program tab runs a service from one saved list. A program is a named
  ordered list of points. A point is a hymn, a Bible selection, a file or a
  text slide. A file is an image, a video, a pptx or a sound. `sda_core::program` holds the saved
  model: `Program`, `Point`, `Screen` and `Look`. Each program is one JSON file in
  the `programs` dir, named by its id and written only by `program::save`.
  A file that does not parse is skipped and left on disk. There is always
  one program. `Config.program` names the open one.
- `ProgramState` in `state/program.rs` holds `programs`, `open` and the
  deck, `sda_core::deck::Deck`, the runtime rows of the open program. A
  `deck::Item` has an id, its `Point`, its loaded slides, `error`, `note`
  and `missing`. Item ids never repeat in one run, so a late loader result
  for another program finds no row. Every edit goes through
  `program::edit`, which ends in `save_open`. `save_open` writes only when
  the points changed.
- Each point goes live as its own `Presentation`. `Presentation.point` is
  the item id that put it live, so content from the Hymns or Bible tab has
  none. A file point uses `Source::Program`, a hymn point `Source::Hymn`
  and a Bible point `Source::Bible`. Right on the last slide stays on the
  point. A Bible point reads on past its verses instead. The Program
  preview stays on the pages of the point and `live_of_page` maps a page
  to the live slide. A page the live slides no longer show, as after a
  theme change, only previews. `live_page` places the LIVE tag. `place` is the last point that went live. `NextPoint` and
  `PrevPoint` walk from it, skip a point that is not ready and work on
  every tab. A point that went live before is in `done` and its row is
  dimmed. An edit never changes what the projector shows, and the live
  point can be removed.
- A new point goes after the selected row and becomes the selected row.
  With no selection it goes to the end. Points come from the add box, a
  file drop, Add files, the plus and the Add to program button of the
  Hymns tab, the Add to program button of the Bible tab and the download
  history in Settings.
- The add box is `AddBox`. `add_hits` gives one flat list in groups: up
  to two Bible references, the range and then its whole chapter, up to six
  hymns, up to five verses whose text holds the query, then up to three
  files of the download folder. A hymn of the current hymnal comes first.
  Verse text needs three letters and a query that is not a reference.
  `AddHit::NewText` comes last after a divider when there are other
  results. With no match the no match card offers it. A blank query
  offers nothing. Its pick opens the text editor with the trimmed query
  as title.
  Bible results use the main version. Typing opens the results. Escape
  closes them or the no match card and keeps the text, a second Escape
  clears it. Up or Down
  opens them again. Arrows move the highlight and stop at the ends. Enter
  adds it. The preview draws the highlighted hit from a slide stored when
  the highlight changes.
- The add box shares the current hymnal with the Hymns tab.
  `ProgramMsg::AddHymnal` picks it by name, `NextHymnal` moves to the next
  one, and the highlight goes to the first hymn row.
- An image is `SlideContent::Image`, drawn contained on black. A video is
  `SlideContent::Video`. A pptx is one `Styled` slide per page, or one
  `Bitmap` per page once the as-is converter rendered it. `LiveState` keeps
  one `Player`. `video_pending` names the video slide that needs one and
  `workers::live_video` opens it, the same pattern as `background_pending`.
  Files load one at a time through `load_next`. Pptx renders run one at a
  time through `render_next`. Two rows of one file then never write the
  same cache folder together. A tile render of the explorer holds the
  same converter gate. `render_next` waits while `explorer.converting`
  is set and runs again when the tile ends.
- A slide point is a `.pptx`, `.ppsx`, `.ppt`, `.pps` or `.odp` file, all
  `Kind::Pptx`. `media::needs_converter` is true for ppt, pps and odp.
  `load_next` sends those to the render queue and never to the pptx
  reader. `Core.converter_checked` turns true once the first converter
  check ends. Before that such a row shows only its kind word. With no
  converter found the row warns in the warning color.
  `program::waits_on_converter` finds that state from the item and not
  from its error text. The preview frame then says what to install and
  has a Detect again button. Each check ends in
  `program::converter_changed`. It queues the waiting rows again and
  renders the parsed pptx rows once a converter exists. It skips the
  live point, so the projector never jumps to other pages. A failed
  render of a row with no pages sets its error.
- A hymn point holds path, number, title and library. `refresh_hymns`
  fills its slides from the index and relinks a moved file by number and
  title. With no index it marks nothing missing. A Bible point holds
  version, book, chapter and verses. An empty verse list is the whole
  chapter. `refresh_bibles` loads the version when it is not the main one,
  packs the slides under the live theme and runs again on a theme change.
  `refresh_files` checks file points when a program opens and when the
  Program tab opens, never on an add. A missing point warns in its row,
  cannot go live and has a Locate button. Locate on a file opens the file
  dialog. Locate on a hymn or Bible point sets `AddBox.replace` and the
  pick replaces the point in place.
- A text point is `Point::Text` with a title, a body and a `Look`. Title
  and body are `richtext::Block`: the text plus spans of bold and color.
  Offsets count characters, not bytes. Spans never overlap, are sorted, are
  never empty and never reach past the text. `Block::retext` moves them
  around a typed change. `Block.text` and `spans` have a serde default, so
  a block with no text field loads as empty. `load_all` repairs the spans
  of a hand edited file.
- `refresh_texts` gives a text point one `SlideContent::Text` slide, or
  none while title and body are blank. A point with no slide cannot go
  live. It runs on load, a program switch, an add, Undo, a theme list
  change, a save of the editor, the open of the Program tab and a
  language switch. It stores what is wrong with each look in
  `ProgramState.issues`, so no view reads the disk. `resolve` makes the
  title the first line, bold and `TEXT_TITLE_SCALE` times the body. A text
  slide is always centered. A span wins over the
  bold and the color of the theme. Font, shadow, outline and opacity
  come from the theme. Long lines wrap under the `VERSE_MAX_PT` cap and a
  typed line break is kept.
- `Look` is `LiveTheme`, `Theme` by name or `Picture` over the live
  theme. `look_theme` gives the theme to draw under and checks the disk,
  so only events call it. Views call `look_theme_as` with the stored
  answer. The previews decode the picture of a look through
  `workers::load_picture` into `ProgramState.images` when a text row is
  selected, the editor opens or a picture or theme is chosen. `Config.active_theme`
  never changes because of a text point. A picture that is gone warns on
  the row with `picture_missing_row`. A named theme that was deleted warns
  with `theme_missing_row`. Both still go live on the live theme. Locate
  for a missing picture sits in the action row under the Preview, not on
  the row. It takes only a file whose kind is Image.
- A sound point has no slide. Selecting it loads nothing. Go Live opens it
  in the one music slot, `ProgramState.music`, and plays it. Its `Screen`
  says what the projector shows meanwhile: `Black`, `Keep` or `Theme`.
  The slot outlives its row. Removing the row, Clear and a program switch
  keep the music. Only `MusicClose` unloads it. A sound row whose open
  failed never loads.
- The slot also holds a sound that no row owns. Today that is an accompaniment.
  `program::play_sound` loads it with `Music.id` at `None` and its id from
  `Deck::take_id`, so no row ever gets that id. `Music.opened` is the id
  `MusicOpened` matches. `Music.name` is the name the strip shows. A sound
  point keeps `None` and the strip shows its file name. A second
  `play_sound` of the same path with an open player seeks to zero with no
  new open. A sound point whose row is gone has no name, so it counts as
  another sound. `play_sound` never touches `LiveState`. A failed open of
  such a sound goes to `ProgramState.music_error` as the path and the
  reason, never to a row.
- The program menu is `Menu`. It switches, creates, renames and deletes
  programs. A switch never touches the live state or the music. Delete
  asks first. Removing a point keeps one level of Undo and shows a toast
  in the list footer. An add from another tab shows a toast chip in the
  top bar. `Toast.kind` tells the two apart.
- The YouTube downloader lives in Settings under Downloads:
  `state/downloads.rs`, `msg/downloads.rs` and `view/downloads.rs`.
- The Program tab has three columns: the list, the Preview and a right
  column. `view::program::columns` turns the page size into `Columns`.
  The right column is 300 wide from a page width of 1128 and 240 below
  it. It holds the Live pane on top and the explorer below. The Live
  pane shows only on a wide page that leaves the explorer 180 of height.
  It draws the live scene under the key `program_live` and takes no
  input. It says when nothing is live, shows the Blank chip while blank,
  tags Projector off and shows the title and counter with no GPU.
- The media explorer lists one folder in the right column.
  `state/explorer.rs` holds `ExplorerState` and `view/explorer.rs` draws
  it. `workers::explorer_list` runs `media::list_dir`, which gives a
  `Listing` of folders, media files, a count of other files and the
  modification times. Hidden names are skipped as in the crawl. A folder
  it cannot read shows a text and never shows as empty. The first open
  runs `workers::explorer_start`. It takes `media::start_dir` of
  `Config.media_dir`, else `library::home_dir`, lists that folder and
  ends in `ExplorerMsg::Started` with the folder, the home folder and the
  listing. Until then the explorer shows the opening state with no path,
  so a saved folder on a share that went offline never blocks the UI
  thread. A saved folder that is gone opens its nearest parent with a
  notice and is not saved. A click on a folder row, Up and every other
  move save the folder. The folder is read again when the Program tab
  opens and on Refresh.
- Each folder request bumps `ExplorerState.seq` and a listing with an
  older number is dropped. A click on a file tile adds it through
  `program::add` after the selected point. A second click on the same
  file within `DOUBLE_CLICK`, 400 ms, adds nothing. A file that vanished
  is not added and the folder is read again. At most `MAX_TILES`, 200,
  entries are built. `explorer::shown` gives the folder rows first and
  the file tiles in the room left. A count line tells how many entries
  are shown and how many the folder has. A file of the open program
  carries a check badge.
- Tile pictures load one at a time through `workers::explorer_picture`,
  in list order and only for the drawn tiles. Only pictures of the open
  folder are kept and a late one of another folder is dropped. A file
  whose modification time changed loads again. A sound gets no picture.
  A video tile needs an ffmpeg already on disk and never downloads one.
  The picture worker looks for it and with none the tile keeps its icon.
  A slide tile reads the as-is cache first, then renders with the
  converter, then falls back to its parsed first page. Only LibreOffice
  renders a tile, since PowerPoint opens each deck in its window on the
  operator's screen. With PowerPoint or no converter a pptx tile keeps
  its parsed first page and a ppt, pps or odp tile keeps its icon. A
  converter run starts only when no deck render runs or waits, no other
  tile converts and no live video plays. `explorer::resume` runs after every message
  and starts a waiting tile once that holds.
- The Live strip is one row: the thumbnail, the live info, a divider and a
  fixed control deck 420 wide. The deck holds Prev, Next and Next point,
  then Blank and Stop, then the display picker and the Projector button.
  The strip has one height in every state and the deck never moves. It
  shows the place of the live point, such as point 2 of 7.
- The display picker lists every display and then every preset with a
  connected screen. A preset label is the name then found and total. A
  change of the pick while the projector is on closes and opens only the
  windows that differ. With no connected screen of the active preset the
  app falls back to the single display.
- The Live strip draws the music slot as a small player under the live
  title, on every tab, once its player is open. Its X sends
  `ProgramMsg::MusicClose`, which unloads the slot and keeps the row. Go
  Live on the row loads it again. Slide controls and tab changes never
  touch the music. While it plays, `App::subscription` adds a 250 ms timer
  as `ProgramMsg::MusicTick`. It never adds `window::frames` for the music.
- One sound at a time. `program::one_sound` runs after every `App::update`
  and pauses the music when the preview video or the live video plays. Play
  on the music pauses those two first. A video background of a theme and
  the Themes preview do not count. Music and video share one volume.

### Hymn editor

- A right click on a thumbnail of the Hymns tab or the Edit button opens
  the editor window on the selected hymn, as `Msg::EditHymn`. It opens next
  to the operator window, never centered, so it never lands on a
  projector. One editor at a time lives in `App.editor`. A second open of a
  clean editor loads the other hymn in the same window. A changed one loads
  nothing and shows `editor_busy`.
- The editor has one box per lyric slide. A title slide the reader made
  gets no box. It focuses the box of the chosen slide and scrolls to it
  through `scroll_y`. A title slide lands on the first box.
- The letters row comes from `state::editor::letters` for the language of
  the hymnal, the part of its code before `_`. A library with no code
  takes the app language. Romanian gets the comma below forms and the
  apostrophe. Italian gets its accented vowels. English gets no row. A
  letter goes in at the cursor of the box that had the focus last.
- The Hymns actions row wraps, so Go Live, Add to program and Edit show at
  the smallest window in every language. Below `ACTIONS_TOGGLE_W` the
  Original toggle wraps with the buttons.
- A worked save or reset closes the editor, shows a chip in the top bar
  and runs `workers::reindex`. It keeps that index generation and the
  hymn in `PresentState.live_swap`. When that searcher or a newer one
  lands, `present::refresh_live` swaps the live styled slides of that hymn
  at the same slide with no transition. Every other reindex and every sync
  leaves the live slides as they are. With Original on a save or a reset
  never swaps the live slides, loaded pages or not. A hymn whose slide
  count changed is not swapped either.
- `App::install_searcher` clears `PresentState.resolved`, the cache of
  drawn preview slides. Its key is the path and the mtime of the hymn
  file, and a fix changes neither.
- `EditorState` holds `Content::Hymn` or `Content::Text`. `EditorState::hymn` and
  `text` read them. Every `text_editor` uses `box_keys`, so a Cmd key
  types no letter. The title box also drops Enter.
- Known limit: on macOS Cmd+Q quits Lumen at once. It never asks about
  unsaved text in the editor. The default menu of winit 0.30 binds Quit to
  `terminate:`. No close request reaches the app. iced_winit 0.14 does not
  expose the menu. The close button of a window does ask. Do not try to
  fix it in code.
- A fixed hymn shows a pencil in its search row and the Edited tag in the
  Preview head and in the editor header.

### Text slide editor

- New text slide in the add box, Edit, or a right click on a text row or
  on its Preview opens the text editor in the editor window. A double
  click stays Go Live. The window is 860 by 620.
- The left column has the title box, a row with Bold, six colors and
  Plain, the letters row of the app language and the body box. A format
  button acts on the selection of the box with the cursor, or the whole
  box with no selection. `editor::selection` turns the byte columns of
  Iced into character offsets. A highlighter draws bold and color in the
  boxes.
- The right column has the Preview under the look and the Background
  choice: Live theme, Theme or Picture. `editor::preview_slide` keeps one
  resolved slide until the text, the look or the theme changes, so the
  renderer keeps its text on every redraw.
- Save of a new slide adds it after the selected row. Save of an existing
  slide goes through `program::set_text`. When the point is live, Save
  swaps its slide on the projector in place with no transition and gives
  it its new look. A point that is not live leaves the projector alone.
- `check_gone` runs after every update. Once the point left the deck the
  editor says so and Save is off.
- Known limits: no undo in the boxes, one slide per text point, no font
  choice and no text position.

### Accompaniments

- An accompaniment is the recording of one hymn. See `GLOSSARY.md`. It
  belongs to a hymn by the code of its hymnal and the stem of the hymn
  file, so `001.pptx` and `001.txt` both name `001.mp3`. The stem and not
  the hymn number names it: the number of `001.pptx` is `1`. A user folder
  has no code and so no accompaniments.
- `Config.accompaniments_url` defaults to `DEFAULT_ACCOMPANIMENTS_URL`, the
  release downloads of lumen-assets. The index of a hymnal is
  `<base>/audio-<code>/index.json` and a file is
  `<base>/audio-<code>/<name>.mp3`.
- The index is JSON with `code` and `files`, each file a `name` and its
  `bytes`. `accompaniment::parse_index` drops a name that is not safe as a
  file name. `Index::bytes` gives the size of one name.
- The core module `accompaniment`:
  - `index_url`, `file_url`, `dir`, `index_path` and `file_path` build the
    addresses and the paths.
  - `sync_index` keeps `index.json` current by ETag with a stamp beside it.
    A hymnal with no release answers 404 and it fails.
  - `load` reads the saved index and lists the folder once into a `Set`. A
    name is in `on_disk` only when its mp3 has the size of the index. A
    file of another size is stale. An index that names another code gives
    `None`.
  - `download` streams one file to a temp file of its own,
    `<name>.mp3.<pid>-<n>.part`, and renames it over the target only when
    its size is the size of the index. It calls `progress` with the bytes
    so far and ends with an error when `stop` is set. Every failure and
    every stop removes the temp file. A stale target stays until a good
    download replaces it. Two downloads of one file at once both end well.
  - `download_all` runs `download` over a list in order and calls `each`
    with each name that landed. A failed file goes into `Summary.failed`
    and the run goes on. A set stop ends the run and is no failure.
  - `missing` gives the files of a set that are not on disk, in index order.
  - `size_label` gives whole MB below 1 GB, else GB with one decimal.
  - `remove` deletes the folder of a code. `remove_files` deletes only its
    mp3 and temp files and keeps the index and its stamp.
  - `stem` gives the name of the accompaniment of a hymn file.
- The files live in `library::accompaniments_dir`, the `accompaniments`
  folder of the app data dir, in one folder per code. It is not under the
  hymnals folder, so sync, force sync and `refresh::remove` never touch it.
  Removing a hymnal in the dialog runs `accompaniment::remove` for its code.
  Remove accompaniments runs `remove_files`.
- `Core.accompaniments` maps a code to its `Set`. No view reads the disk.
  `workers::accompaniments` runs at boot and from
  `state::hymnals::libraries_changed`, so a first run that seeds a hymnal,
  a download and a remove reach it. For each library with a code it tries
  `sync_index`, logs a failure at debug level, then runs `load`. With no
  network the saved index still loads. `HymnalsMsg::Accompaniments`
  replaces the map and drops a code that no library has any more.
  Removing a hymnal drops its entry at once.
- `state::hymnals::accompaniment` answers for one hymn by its library name
  and path: `Absent`, `NotOnDisk` or `OnDisk` with the file. `fetching`
  gives the running fetch of that hymn and `failure` the reason of its last
  failed fetch or of the failed open of its own file in `music_error`.
- Play accompaniment is `accompaniment_button` in `view/present.rs`. The
  Hymns actions row shows it after Edit while a hymn is selected. The
  action row under the Program Preview shows it for a selected hymn point
  only. It sends `PresentMsg::PlayAccompaniment` or
  `ProgramMsg::PlayAccompaniment`. Both end in
  `state::hymnals::play_accompaniment`. Neither changes `LiveState`, the
  selection or the preview. Go Live never starts a sound.
- A hymn whose index lists an accompaniment shows a muted `Icon::Music` in
  its search row, on disk or not, in a container with
  `view::present::note_id`.
- The button states. `OnDisk` and `NotOnDisk` show Play accompaniment and
  are on. A running fetch of the hymn shows `accompaniment_progress_fmt`
  with the percent and a press cancels it. A failure shows
  `accompaniment_failed` in the warning style of the Locate button with the
  reason in its tooltip, and a press tries again. `Absent` is off with
  `accompaniment_none` in its tooltip.
- A press clears `HymnalsState.fetch_failed` and stops the running fetch.
  A press on the hymn of that fetch only stops it. `OnDisk` then plays
  through `play_sound` under the number, a space and the title, or the
  title alone. `NotOnDisk` starts `workers::accompaniment_fetch` with a new
  `fetch_seq` and a fresh stop flag in `HymnalsState.fetch`. So the last
  press wins.
- `HymnalsMsg::AccompanimentProgress` updates the fetch of its number. The
  worker sends one each time the whole percent changes.
  `HymnalsMsg::AccompanimentFetched` with `Ok` always puts the name on disk.
  With the running number it clears the fetch and plays under the stored
  name. An older `Ok` plays nothing. An `Err` with the running number is
  stored in `fetch_failed`. An older one is dropped.
- The Hymnals dialog shows the accompaniment controls on a line under the
  row of an installed hymnal with a set, in a container with
  `view::hymnals::accompaniments_id`. With files missing and no run of
  that row it shows Download accompaniments with the `size_label` of the
  missing files. During its run it shows done of total and Cancel. A run
  with failed files leaves the failed count in the warning color. With
  any file on disk it shows Remove accompaniments.
- One Download all runs at a time across all hymnals, `HymnalsState.run`.
  While it runs every Download button is off and
  `HymnalsMsg::AccompanimentsDownload` does nothing. Its total is the
  missing count at the start. `AccompanimentsLanded` always puts the name
  on disk and counts only with the running `run_seq`.
  `AccompanimentsDone` with that number clears the run and stores
  `run_failed` when files failed. `AccompanimentsCancel` stops and clears
  the run. A new run and a close of the dialog clear `run_failed`.
- Remove accompaniments asks first. `AccompanimentsRemoveAsk` sets
  `remove_ask` and the line shows the question with Cancel and a Remove
  accompaniments button in the danger style. `AccompanimentsRemove` stops a
  run of that code, runs `remove_files` and empties `on_disk`. The set and
  the hymnal stay. Removing the hymnal stops its fetch and its run.
- A play fetch and a run are apart. Play accompaniment works during a run.
- `accompaniment_fetch` and `accompaniments_download` send their messages
  through an `mpsc` channel and `Task::run`, as the YouTube downloader
  does. Each stream ends in exactly one final message, also after a panic,
  since the result comes through a `oneshot`. The download thread starts
  only when the task runs. Tests never run tasks, so a press in a test
  never reaches the network. Keep it that way.
- Known limits:
  - The size label uses a dot as the decimal sign in every language.
  - The texts with a count read "1 files failed" and "Remove 1
    accompaniments?" for one file.
  - A Download all that panics reports every file as failed.
  - A worker that started before a hymnal remove can write its
    `index.json` back. No library loads it.
  - The simulator cannot read a tooltip, so no test reads the reasons.

### Tour

- The tour is a card over the operator window. It walks every tab in 22
  steps and names the keys of each part. `App::boot` runs
  `App::first_run_tour`, which opens it once and sets `Config.tour_seen`.
  `App::for_test` never opens it. The Tour group in Settings General
  opens it again. Its button is off while a projector window is open.
- `STEPS` in `state/tour.rs` is the step table. A step names its tab, a
  Settings section, its `Target`, the `Dock` of the card and up to six
  shortcuts. `TourState` holds the step and the tab to go back to.
  `TourMsg::Open` does nothing while a projector window is open. It
  takes the focus from any text field through
  `iced::advanced::widget::operate`. It closes the Bibles dialog, the
  program menu and the add results. Close goes back to that tab. A file
  drop does nothing while the tour is open.
- The text of each step lives in `TourStrings` in `i18n.rs`. To add a
  step, add a field to `TourStrings` and to `texts`, give it a `TourText`
  in all three languages, bump `TOUR_LEN` and add a row to `STEPS`. A new target gets a `Target`
  variant and a `ring` call around its widget.
- `shortcuts::route` runs instead of `filter` while the tour is open.
  Right, Enter and Space go to the next step, Left goes back and Escape
  leaves. Every other key does nothing, even with a focused field. The
  editor window keeps its own keys.
- `view::tour::layer` draws a scrim and the card over the whole window,
  so a click on the page under it does nothing. `view::tour::ring` draws
  an accent ring around the widget of the open step.
- The tour never sends a message that changes `LiveState`.

### Keyboard

`shortcuts::TABLE` is the one list of shortcuts. `filter` matches key
presses against it, `hint` gives a button its key pill through
`widgets::hint::labeled`, and the sheet in `shell.rs` renders it. Add a
shortcut by adding a row plus an `sc_*` string. `filter` runs on every event
the widgets did not capture, so nothing fires while a text field has focus.
Escape, modifier changes, and left button releases are forwarded before the
captured check, Escape so it clears while the Bible bar has focus.
Cmd/Ctrl+L is forwarded too on the Program tab. `widgets::cmd_key` keeps it
from the add box, since a macOS text field types the letter of a Cmd key.

`filter` takes the editor window id. Every event of that window stops
there and never reaches the table, so nothing typed in the editor moves
the projector. Modifier changes and left releases of that window are
dropped too. `editor_key` gives the editor its own keys, focused box or
not: Escape cancels, Tab and Shift+Tab move between the boxes,
Cmd/Ctrl+S saves, Cmd/Ctrl+W closes and Cmd/Ctrl+B sets bold in a text
slide.

| Key | Action |
|---|---|
| Cmd/Ctrl+1..5 | switch tab |
| Cmd/Ctrl+K, Cmd/Ctrl+F | focus the search of the current tab, the add box on Program |
| Cmd/Ctrl+O | toggle projector |
| Enter | present the preview, Program, Hymns, and Bible |
| Cmd/Ctrl+Enter | add to the program, Hymns and Bible |
| Esc | clear search or selection, close a dialog, the menu or the sheet, cancel a row drag |
| Cmd/Ctrl+. | stop live |
| Left / Right | live prev / next slide, reads on for a Bible presentation |
| Cmd/Ctrl+Left / Right | previous or next point of the program |
| Space | pause a live video, else next slide, reads on for a Bible presentation |
| B | blank toggle |
| 1..9 | live jump to slide N |
| Up / Down | move the selection, Program and Hymns |
| Cmd/Ctrl+Up / Down | move the selected point, Program only |
| Delete / Backspace | remove the selected point, Program only |
| Cmd/Ctrl+Z | bring back the last removed point, Program only |
| Cmd/Ctrl+Backspace | clear the program, asks first, Program only |
| Cmd/Ctrl+L | next hymnal in the add box, Program only |
| Cmd/Ctrl+I | add files to the program, Program only |
| Cmd/Ctrl+P | open the program menu, Program only |
| Cmd/Ctrl+N | new program, Program only |
| F2 | rename the open program, Program only |
| [ / ] | step the Bible preview, seek the video 10 s on Program |
| Cmd/Ctrl+/ | shortcut sheet |

A drag on a row of the program reorders it. `shortcuts::filter` sends
`ProgramMsg::Release` for a left release on the Program tab and
`BibleMsg::Release` elsewhere.

Icons come from `widgets::icon`, a Lucide font subset in `fonts/`. Add a
glyph by subsetting it in and listing its codepoint in `Icon`.

In the Bible tab a plain click on a verse of the live chapter puts it live
on release. Elsewhere a click toggles a verse. Cmd/Ctrl click toggles a
verse everywhere. Shift click selects from the last clicked verse and
dragging selects a range. A press that is canceled never presents. `shortcuts::filter` forwards
`ModifiersChanged` as `Msg::Modifiers` so views know about Shift.

### Conventions

- A pptx hymn takes its number from the filename stem, not slide text. A
  text song takes it from the `Number` header, else from the stem. The
  number is an `Option<String>` because some hymns have a letter suffix like
  `664b`. `search::number_sort_key` sorts `664` before `664a` before `665`.
- The pptx reader makes one line per paragraph. A soft line break in a
  paragraph starts a new line with the same alignment. For the title it
  counts as a space.
- Text songs are read by `songtxt`. One song per file, an optional `Title`
  and `Number` header, `[Label]` lines for sections, a blank line between
  slides. The reader also takes
  chords, colon labels, `x2` repeats and a CCLI footer. `write` gives the
  strict form. A text slide has no style, so the theme decides the look,
  and `SONG_MAX_PT` caps its auto size.
- The crawl skips names that start with `._` or `~$`. A header key may
  hold spaces and digits once the block has a known key. Line ends may be
  LF, CRLF or CR. The `.gitattributes` of lumen-assets keeps `hymnals` on LF
  so the hymnal test passes on Windows.
- `Slide.label` is the section name of a text song. The Hymns thumbnails
  show it after the slide number. It is never drawn on the projector.
- The Original toggle exists only for pptx hymns.
  `state::present::as_is_available` decides it. It needs a converter and a
  pptx file.
- Accent folding in `fold.rs` runs on both indexed text and the query. Add new
  characters to its table.
- Ranking in `search.rs` adds fuzzy score with bonuses for exact, prefix, and
  substring matches, plus a small field weight. Number beats title, then
  filename, then body.
- The index cache in `index.rs` is bincode with a `CACHE_VERSION`. Bump it when
  the parser or entry layout changes. Unchanged files are reused by path and
  mtime. The rest parse in parallel.
- Themes in `theme.rs` are JSON files in the themes dir. A theme has a name,
  `TextStyle`, `Background`, `background_opacity`, `Transition`, `footer`,
  `VerseLayout`, a second `TextStyle` for the Bible reference, and `favorite`. Backgrounds are `Solid`, `Gradient`,
  `Particles`, `Scene`, `Image`, or `Video`. A `Scene` is one of seven
  shader scenes in `SceneKind`: Rays, Bokeh, Silk, Aurora, Mist, Water,
  Stars. It has four color slots, a speed and an intensity. Transitions are `None`, `Fade`, `Slide`,
  `Scale`, or `Blur` with an easing. Fonts are Inter, Noto Serif, Lora,
  Roboto Slab, Playfair Display, Literata, Jost, Nunito Sans, and Cinzel.
  Roboto Slab is Apache 2.0 and the others are OFL. Literata, Jost and
  Nunito Sans ship a SemiBold as their bold face. The Jost files name their
  family `Jost*`. `BundledFont::family` returns that name for the text
  engine and `label` returns `Jost` for people. A dir seeded by version 2
  gets only the themes new in version 3, so a bundled theme the user
  deleted stays deleted. A theme can also name a system font.
  `theme::bundled` holds the twenty four shipped themes and
  `seed` writes them plus the photos under `themes/backgrounds/` once, guarded
  by a `themes/.bundled` marker with a version. Existing files are never
  overwritten, so edits and deletions stick. Bump `VERSION` to seed again.
  The photos are CC0 and credited in `assets/backgrounds/CREDITS.md`.
  `list_themes` returns Default first, then by name.
- `history.rs` keeps the last 50 opened hymns, newest first, one entry per
  path, and the last 50 presented verse selections in `verse_history.json`,
  one entry per selection. When an index is installed,
  `state::present::relink_history` points hymn rows whose file is gone, as
  after the move to downloaded hymnals, at the indexed hymn with the same
  number and title and saves the list. Rows that land on one path merge.
  A hymn row shows number and title only. The trash button of each
  History card asks first, then empties the list and saves the file. `store.rs` loads small JSON files without failing and saves through a
  temp file and a rename.
- `overrides.rs` keeps per hymn choices outside the hymn files. Today that is
  the as-is flag per path.
- `edits.rs` keeps local fixes of hymn texts. A downloaded hymnal is
  replaced on every update, so a fix never goes into the hymn file. A fix
  is a text song under `library::edits_dir`, the `edits` folder of the
  app data dir. Each library has its own folder named by `edits::key`. A
  hymnal uses its code. A user folder uses `folder-` and a hash of its
  path. The fix keeps the path of its hymn under the library with a
  `.txt` extension. `save` reads the text back first and refuses it when
  the slides differ. It then writes through a temp file and a rename.
  `reset` deletes the fix. Sync, force sync and `refresh::remove` never
  touch the edits folder.
- `overlay` puts each fix over the slides of its hymn and gives the paths
  it fixed to `Searcher::with_edited`. `Searcher::is_edited` reads them. A
  fix with another slide count than its hymn is skipped. A fix whose hymn
  moved relinks by the number and the title of its own headers. The
  title must match exactly. A fix with no title header never relinks.
  Two fixes for one hymn leave it alone. A fix of a disabled library stays
  on disk.
- Limits of a fix. A pptx whose title slide has two lines cannot be fixed.
  Save refuses it. A fix of a pptx hymn is plain text with the look of the
  theme. Original still shows the pptx file. `edits::lossy` is true for a
  text song with chords, since the reader drops chords and the fix is
  written from what it read. Such a hymn opens no editor and the status
  line says why.
- A library is a downloaded hymnal or a user folder. A hymnal has a `code`
  such as `ro_ic920`, a language and an abbreviation. The part of the code
  before `_` is the language code. Library names are unique and a `Hymn`
  names its library by it.
- `library::current` gives the library the Hymns tab browses. An empty
  search box lists it. A query runs over every library through
  `Searcher::search_in`. A hit in the current library earns
  `CURRENT_BONUS`, and the scope switch limits search to it.
- `refresh::remove` and `force_clean_installed` never touch a library with
  no code.
- At start `refresh::new_hymnals` compares the live catalog with the saved
  copy in `hymnals/index.json`. A code the saved copy lacks is new, and the
  shell then shows the `hymnals_new` chip. The check never writes the saved
  copy. Only `refresh::fetch_index` and a first run do. With no saved copy
  or on any failure nothing is new. `HymnalsMsg::Open` clears the flag.
- To add a hymnal, put its text songs in `hymnals/<code>` of the
  lumen-assets repo, add an entry to its `hymnals/index.json` and push.
  `hymnal_test.rs` checks both.
- A config that saved the catalog address of 2.4.0 moves to
  `DEFAULT_HYMNALS_URL` when it loads. Any other saved address is kept.
- Config paths are unchanged from 1.x. Config is TOML in the OS config dir.
  `Config` has `hymnals_url`, `bibles_url`, `hymnal`, `hymnal_only`, `libraries`,
  `download_dir`, `language`, `active_theme`, `output_display`,
  `output_presets`, `output_preset`, `bible_version`, `bible_extra`,
  `bible_separator`, `program`, `media_dir`, `tour_seen` and
  `accompaniments_url`. `program` is the id of
  the open program. `media_dir` is the last folder of the explorer. `output_display` stays the single display choice.
  `output_presets` is the list of presets. `output_preset` is the index of
  the active one. A pick of a single display clears `output_preset`.
- `i18n.rs` has a `Strings` struct per language, En, It, and Ro. A new UI
  string fails to compile until all three languages have it.
- `downloader.rs` finds `yt-dlp` and `ffmpeg` on `PATH` or in the data
  `tools/` dir, else downloads them. `workers::boot` fetches a missing
  ffmpeg at start, so a video loads later with no network. One ffmpeg
  download runs at a time. Video backgrounds decode through the same
  `ffmpeg`.

### Bible data and license

- The Bible library is the `bibles` folder of lumen-assets. It holds
  `index.json` and one `<code>.zip` per version with one `<code>.json`
  inside. It has 1048 versions in more than 200 languages. They were
  converted once from `Beblia/Holy-Bible-XML-Format` and are committed
  there. The app reads them through `raw.githubusercontent.com` at
  `Config.bibles_url`, whose default is `DEFAULT_BIBLES_URL`. A push to
  `main` of lumen-assets reaches every app with no app release.
- A code is `<lang>_<version>` such as `ro_ntr`. The part before `_` is the
  ISO language code. The Bibles dialog lists the app language first and
  draws at most `MAX_ROWS` rows. It fetches the index once per session when
  it opens. Until the fetch ends it shows the copy on disk. A failed fetch
  keeps the shown index, shows the error and tries again at the next
  open. An installed file the index
  does not list gets a row with its code and a Remove button.
- `bible::parse_index` reads the index, a flat JSON list. An entry has
  `code`, `name`, `abbreviation`, `language`, `public_domain`, `copyright`,
  `coverage` and `source`. The app reads all but `copyright` and `source`.
  An entry whose code is not safe as a file name is dropped.
- `coverage` is `full`, `nt` or `partial`. The dialog shows a chip for `nt`
  and for `partial`.
- `public_domain` is true, false or null and comes only from the index. The
  copyright of each version belongs to its owner. The app only marks what
  the library knows. Do not present an unknown version as free.
- A Bible downloads only when the user asks, from the Bibles dialog.
  `sync::sync_bible` downloads the zip and keeps its one JSON file. Files
  live in the `bibles` dir as `<code>.json` with a `<code>.etag` stamp.
- A Bible file is an array of 66 books in canon order, each
  `{"chapters": [[verse, ...]]}`. A book the version lacks has no verse
  with text. A verse it lacks is an empty string. `has_book` tells if a
  book has text and the books pane lists only those. `first_book` gives the
  book to land on when the current one is missing. `verses` leaves out an
  empty verse. A chapter with no verse shows the empty state of the verses
  pane. The title and the footer name only the verses on the slides. A file that an older version of the app downloaded still
  loads.
- `bible/names.rs` has book names and aliases for en, it, and ro.
  `parse_reference` accepts `:`, `,`, or a space as in `mat 10 1` between
  chapter and verse and `-` for ranges, after folding. `search` folds both
  sides and scans all verses.
  `pack_verses` groups a selection into as few slides as fit under
  `fits_heuristic`, a character count estimate of the verse box at the larger
  of the theme's `min_size` and a fixed text size. Each slide carries its own
  reference range. `resolve_verses` flows a slide's verses into one
  `ResolvedLine` whose box has `wrap` set, numbers as `superscript` runs.
  A stacked slide gets one line per verse and per forced line break.
  Hymn boxes keep `wrap` off so the author's line breaks hold. The verse box
  carries `max_pt`, `VERSE_MAX_PT` at 40, the ceiling for an auto size.
- Up to `MAX_VERSIONS` versions share one slide. The main version drives the
  books, the search, and the history. It loads at start through
  `state::bible::opened`, so the add box has it before the Bible tab opens. `Config.bible_extra` lists the extra
  codes in order and `BibleState.extra` holds the loaded ones.
  `merge_versions` joins each verse with the same verse of every extra. Each
  version starts on its own line. `Config.bible_separator` is `None` for a
  plain new line. A chosen symbol leads the line of each following version.
  Merged slides set `stacked` on `SlideContent::Verses`. Then
  `fits_heuristic` counts each forced line break as a line of its own. The
  symbol counts as text of its line.
- `same_chapter_shape` decides if an extra fits the current chapter. It
  needs the same book count and the same verse count in that chapter as the
  main version. `state::bible::shown_extras` keeps only those. The slides,
  the Live strip subtitle, and the verses pane chips use it. Library files
  hold 66 books. A file of an older download may hold fewer. Versions also
  split verses in other ways. An extra
  version is left out of a chapter where its books or verse counts differ.
- While another version loads the old Bible stays on screen. Present does
  nothing until the loaded Bible is the chosen version.
- A live Bible presentation reads on. `LiveState.reading` holds a
  `Reading`: the Bible, the book and the chapter of each live slide.
  `LiveState::read` starts it after a present. `go`, `stop` and
  `replace_slides` drop it.
- `state::bible::read_on` runs on Next, Space and Prev. On the last live
  slide it adds the next verse alone through `LiveState::append`. On the
  first it adds the verse before through `prepend`. Steps come from
  `bible::next_verse` and `prev_verse`. They skip verses with no text,
  cross chapters and stop at the ends of the book. A step keeps the blank
  and writes no history. A hymn never reads on.
- `state::bible::after_live_move` runs after every live move. Once a step
  was taken the title and subtitle name the slide on screen.
  `LiveState::set_title` clears the resolve cache since the footer draws
  the title. An extra
  version that does not fit the new chapter drops out. When the tab shows
  the chapter the reading left, the pane moves to the new one. It snaps to
  the live verse by relative offset.
- `chapter_is_live` tells if the tab shows the live chapter and
  `live_verses` gives its live verses. The pane marks them with a bar. Its
  header keeps a tag slot that is always there and the hint
  `bible_live_hint_fmt`, so the rows never move.
- `follows_live` tells if the Preview card of the Bible tab shows the live
  picture. It needs the live chapter on the tab and a selection that is
  empty or equal to `Reading.picked`, the selection that went live. A
  chapter change of the reading clears `picked`. The card then draws
  `view::program::live_picture` under the key `bible_preview`, the same
  picture as the Live pane of the Program tab, in the live card style
  with the LIVE or Blank tag and the live slide number. Its pager shows
  the live position and sends `Msg::LivePrev` and `Msg::LiveNext`. Any
  other selection shows the packed selection as before.
- A plain press in the live chapter sets `pressed`. Its release shows the
  verse alone through `verse_slide`. A move to another verse turns it into
  a drag that only selects. Leaving the pressed verse cancels the click. `LiveState.shown` counts every output change.
  A release after a change, on another tab or after `end_press` shows
  nothing. Every path that cancels a gesture calls `end_press`.

### As-is pipeline

- `asis::detect` finds LibreOffice or PowerPoint on `PATH` or in well known
  install paths and returns a `Converter`. `workers::converter_detect` runs it
  and Settings shows the result.
- When a hymn has the as-is flag, the app converts the pptx to one PNG per
  slide and presents them as `SlideContent::Bitmap`. Output is cached in the
  `asis` cache dir under a content hash. The toggle is per hymn and lives in
  `overrides.json`. A converter run is killed after `asis::TIMEOUT`, 120
  seconds, since a PowerPoint dialog can keep it waiting forever.
- One converter run goes at a time across the deck renders and the
  explorer tiles. A tile never starts one while a live video plays.
  The Original toggle of the Hymns tab runs its conversion outside that
  gate. The exception is older than the explorer.
- Without a converter the toggle is off and the parser based rendering is
  used.
- A ppt, pps or odp point of the program has no parser. Only the
  converter shows it.

### Tests

- Core tests live in `crates/sda-core/tests/` and use real `.pptx` fixtures in
  `tests/fixtures/`: `001.pptx`, `150.pptx`, `356.pptx`, and `664b.pptx`. The
  last one covers letter suffixes. `bible_mini.json` is a small Bible fixture.
  `bible_nt.json` is a New Testament only Bible.
  `ytdlp_probe.json` is a saved `yt-dlp -J` output. `hymnal_test.rs` checks
  the catalog of lumen-assets. It reads the checkout that `LUMEN_ASSETS`
  names, else one beside this repo, and skips with a message when there is
  none. It checks that `hymnals/index.json` lists every folder of `hymnals`
  with its song count, and checks every song file: the strict form, a label
  on every slide, verses that count up from 1 and at most twelve lines on a
  slide. `bible_catalog_test.rs` checks the Bible library of lumen-assets
  the same way. It checks that `bibles/index.json` lists every zip, that
  every entry has a code, name, abbreviation and language, and that every
  zip loads with 66 books and the coverage the index says. The workflow
  `Check Bibles` of the repo lumen-assets runs it. Run it locally with
  `LUMEN_ASSETS=<path to lumen-assets> cargo test -p sda-core --test
  bible_catalog_test`. `sync` is tested against
  a local `TcpListener` stub. `asis::detect` is tested with a fake `PATH`.
  Self update is tested in `update_test.rs` against a `TcpListener` stub
  that answers like the GitHub API, with archives signed by a test key. The
  restart itself is not tested. A test must never send
  `Msg::RestartForUpdate` with the projector off, since it would exec the
  test binary.
- `crates/sda-app/tests/link_test.rs` checks the dynamic libraries of its
  own test binary, which links the same native code as `lumen`. On macOS
  every library must be under `/usr/lib` or `/System/Library`, on Linux it
  must be glibc, libgcc_s, libxcb or libasound, and on Windows the binary
  must not import VCRUNTIME140.dll. Native deps are therefore built in:
  `xz2` with `static`, `zip` with only `deflate`, and `.cargo/config.toml`
  sets `crt-static` for Windows.
- Render tests live in `crates/sda-render/tests/golden_test.rs`. Each test
  renders a 320 by 180 scene through `headless::render_to_image` and compares
  it to `tests/golden/<name>.png`. Tolerance is 2 per channel and one pixel
  per thousand. When `headless::device()` returns `None` the test prints
  `no GPU adapter, skipping` and returns, so Linux and Windows CI pass without
  a GPU. `UPDATE_GOLDENS=1` rewrites the PNGs. A missing PNG is written on
  first run.
- `crates/sda-render/tests/scene_test.rs` checks properties of each scene,
  not pixels, because sine and noise differ per GPU. It also holds every
  bundled scene theme to a 4.5 to 1 text contrast. `SCENE_FRAMES=1` saves
  the frames to `target/scene-frames`. `fonts_test.rs` checks that a bold
  request finds the heavy face of each new family and that Romanian
  letters do not fall back.
- App tests live in `crates/sda-app/tests/` and use the `iced_test`
  `Simulator` on `App::for_test()`. They click and type into views, collect
  the messages, and feed them back through `App::update`. Shortcuts are tested
  by feeding events to `shortcuts::filter`. `program_test.rs` covers the
  list of points, `program_live_test.rs` the lazy live player,
  `program_save_test.rs` the program files, `program_menu_test.rs` the
  program menu, `program_hymn_test.rs` and `program_bible_test.rs` hymn and
  Bible points, with a Bible point that reads on and the preview that
  stays on the point. `bible_test.rs` covers reading on, the live verse
  mark, the pane that follows and the click rule with every canceled
  press. `program_add_test.rs` covers the add box,
  `program_missing_test.rs` missing points and Locate,
  `program_undo_test.rs` Undo and the toasts, and `downloads_test.rs` the
  downloader in Settings. `explorer_test.rs` covers the media explorer:
  stale listings, the click that adds, the double click guard, the tile
  cap, the tile pictures and the converter gate. `views_test.rs` covers
  the Live pane and the narrow Program layout. `music_test.rs`
  covers the music slot, the one sound rule, the strip player and a sound
  that no row owns.
  `projector_test.rs` covers the windows of a preset, the pick list and the
  fallback. `settings_test.rs` covers the Presets group and its edits.
  `tour_test.rs` covers the tour: the steps, the key wall, the card at the
  smallest window, the rings and the Settings button.
  `hymnals_test.rs`
  covers the picker, the scope switch and the dialog. `editor_test.rs`
  covers the editor window: the key wall, the close questions of both
  windows, the letters row, save and reset, the live swap and the Edit
  button at the smallest window. `edits_test.rs` in the core covers the
  fix files, the overlay and the relink. `program_text_test.rs` covers the
  text point: its row and slide, the save, the look of a picture or a
  theme, the warnings, the fallback and the restyle on a theme change.
  `editor_text_test.rs` covers the text editor: the spans under typing,
  the selection offsets, the format buttons, Save in place and live, the
  gone point, Cmd/Ctrl+B, the right click and Locate. `richtext_test.rs`
  in the core covers the spans. `resolve_test.rs` and `program_test.rs`
  cover the resolve and the file of a text point. The goldens
  `text_slide_title_bold_and_color` and `text_slide_long_line_wraps` cover
  the drawing. `accompaniment_test.rs` covers the accompaniments: the
  button in both tabs, its states, the fetch that a newer press wins, the
  late results, the failure label, the note icon of the search row, the
  dialog controls, the one run rule, the question before Remove, the
  removal of a hymnal and every button at the smallest window. The core
  `accompaniment_test.rs` tests the index, `sync_index`, `load`,
  `download`, `download_all`, `missing`, `remove`, `remove_files` and
  `size_label` against a `TcpListener` stub that gives each connection a
  thread. It covers a cut body, a wrong size, a stop, two downloads of one
  file at once and that a hymnal clean keeps the accompaniments.
  The simulator does
  not see the text of a pick list and the Hymnals button is an icon, so
  those tests find them by container id.

## Agent skills

### Issue tracker

Issues live in the GitHub Issues of `AbelHristodor/lumen`. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels are used as they are. See `docs/agents/triage-labels.md`.

### Domain docs

Single context. One `GLOSSARY.md` at the repo root and ADRs in `docs/adr/`. See `docs/agents/domain.md`.
