<div align="center">

<img src="assets/icon.png" alt="Lumen logo" width="128">

# Lumen

[![Latest release](https://img.shields.io/github/v/release/AbelHristodor/lumen?label=release&color=F0C96E)](https://github.com/AbelHristodor/lumen/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/AbelHristodor/lumen/total?color=F59E4B)](https://github.com/AbelHristodor/lumen/releases)
[![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-98A1BF)](#install)
[![Languages](https://img.shields.io/badge/languages-EN%20%7C%20IT%20%7C%20RO-3DD68C)](#features)

**Find a hymn or a verse and put it on the screen in seconds.**

Lumen is a free desktop app for church projection. Search a hymn by number,
by title or by a line you half remember. Type a Bible reference. One key puts
it on the sanctuary screen in your own style.

It runs on macOS, Windows and Linux. The interface comes in English, Italian
and Romanian.

[Download](https://github.com/AbelHristodor/lumen/releases/latest) ·
[Install](#install) · [Features](#features) ·
[Under the hood](#under-the-hood) · [For developers](#for-developers)

</div>

## Why

Getting a hymn on the projector often means hunting through folders of
PowerPoint files while the congregation waits. Lumen replaces that with one
search box. Type `plecati`, press Enter, and *Plecaţi-vă* is on the wall.

## Features

### Hymns

- Search by number, title or any line of the lyrics. Accents do not matter.
  `plecati` finds *Plecaţi-vă*.
- Nine hymnals to download, eight Romanian and one Italian. The first start
  downloads the hymnal for your language when there is one. Add or remove
  hymnals in the Hymnals dialog of the Hymns tab.
- Pick the hymnal to browse above the search box. Search covers every
  hymnal, or only the current one.
- Hymnals keep themselves up to date. Lumen checks them at every start, and
  a chip tells you when new hymnals are available.
- Add any folder of `.txt` or `.pptx` songs as a library of your own.
- Look through every slide before you go live.
- Show a `.pptx` hymn exactly as the original file looks. This needs
  PowerPoint or LibreOffice on the computer. Lumen remembers the choice for
  each hymn.
- The last 50 hymns you opened stay in a history list.
- Fix a typo in a hymn on your own computer. The fix stays when a hymnal
  update keeps the number of slides of the hymn.
- Play the recording of a hymn under its slides. The first play downloads
  it. The Hymnals dialog downloads them all for a service with no internet.

### Bible verses

- Type a reference like `John 3:16` or `Ioan 3,16-18`. You can also browse by
  book and chapter or search the text.
- Click one verse or drag over a range. The verses go live in the same theme
  as the hymns.
- Download Bible versions in many languages and switch between them.
- Put up to three versions on one slide. Each version starts on its own line.
- The last 50 passages you presented stay in a history list.

### The program

- Build the whole service as one list on the Program tab: hymns, Bible
  verses, photos, videos, slide files and sound files. Every point is one
  click or one key away.
- Slide files are `.pptx`, `.ppsx`, `.ppt`, `.pps` and `.odp`. The `.ppt`,
  `.pps` and `.odp` files need LibreOffice or PowerPoint on the computer.
- Type a hymn number, a title, a Bible reference or a file name into the
  add box and press Enter. Drop files on the window. The Hymns and Bible
  tabs have an Add to program button.
- Programs are saved. Keep one for each service and switch between them.
- Next point puts the following point live from any tab.
- The Program tab shows the list, the Preview and a right column. On a
  wide window the right column shows what the projector shows. Below it
  a media explorer lists the photos, videos, sounds and slide files of a
  folder. Click a file to add it to the program. Lumen opens the same
  folder next time. On Windows the explorer stays on one drive. Use Add
  files to reach a file on another drive.
- The first time Lumen opens Desktop, Documents or Downloads, macOS asks
  for access.
- A sound point plays when it goes live. The screen goes black, stays as it
  is or shows the theme background. Its player sits in the Live strip on
  every tab.
- A point whose file is gone shows a warning. Point it at the new file.
- Type a notice as a text slide with bold and color words.
- Save a YouTube video to a folder in Settings. Paste the link and pick a
  quality. Then add it to the program.

### On the screen

- Lumen draws the slides itself on a second display. It needs no PowerPoint
  and looks the same on every system.
- The Live strip stays visible on every tab. It shows what the projector
  shows.
- Show the slides on several screens at once. Save a set of screens as a
  preset and pick it next to the Projector button.
- Every live action has a key.

### Themes

- Twenty four themes come with the app. Ten of them have a moving scene
  behind the text: light rays, bokeh, silk, aurora, mist, water or stars.
- Make your own with a solid color, a gradient, particles, a scene, a photo
  or a looping video behind the text.
- Pick one of nine bundled fonts or any font on your computer. Set the size,
  alignment, spacing, shadow and outline.
- Click a color square to pick the color by eye.
- A theme can keep the look of the original slide or replace it.
- Move between slides with a fade, slide, scale or blur.
- The operator window has four color themes of its own. One of them is light.

## Screenshots

![Hymns tab](docs/screenshots/present.png)

![Bible tab](docs/screenshots/bible.png)

![Themes tab](docs/screenshots/themes.png)

![Settings tab](docs/screenshots/settings.png)

## Install

Download the file for your system from the
[latest release](https://github.com/AbelHristodor/lumen/releases/latest):

| System | File |
|---|---|
| macOS, Apple Silicon or Intel | `lumen-<version>-macos-universal.dmg` |
| Windows x64 | `lumen-<version>-windows-x64.msi` |
| Debian, Ubuntu | `lumen-<version>-linux-<arch>.deb` |
| Fedora, openSUSE | `lumen-<version>-linux-<arch>.rpm` |
| Any Linux | `lumen-<version>-linux-<arch>.AppImage` |

`<arch>` is `x86_64` or `aarch64`. The release page also has portable files
for Windows and Linux.

The apps are unsigned. On macOS, right click Lumen and choose **Open** the
first time. On Windows, choose **More info** and then **Run anyway**.

You can also install with one command. On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/AbelHristodor/lumen/main/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/AbelHristodor/lumen/main/install.ps1 | iex
```

The Windows command installs for your user only and needs no admin rights.

The macOS app, the Windows msi and the portable files update themselves. A
Restart to update button shows once the new version is installed. The deb,
the rpm and the AppImage tell you when a new version is out and open the
release page.

## Using it

1. Open the Hymns tab. The first start downloads the hymnal for your
   language when there is one. To get another, click the cog above the
   search box and download it in the Hymnals dialog.
2. Type in the search box. Up and Down move the selection.
3. Press Enter or click **Go Live**. The slide goes to the Live strip and to
   the projector.
4. Press Cmd/Ctrl+O to turn the projector on and pick a display.
5. For a verse, open the Bible tab. The first time, download a version
   there. Type a reference like `Ps 23`, select the verses and click
   **Present**.
6. For a whole service, open the Program tab. Add each point in order.
   On the day press Cmd/Ctrl+Right to put the next point live.

These keys cover most of a service. They do nothing while a text field has
focus.

| Key | Action |
|---|---|
| Enter | go live with the preview |
| Left / Right | previous or next slide |
| Cmd/Ctrl+Left / Right | previous or next point of the program |
| 1..9 | jump to slide N |
| B | blank the screen |
| Space | pause a live video, else next slide |
| Cmd/Ctrl+. | stop live |
| Cmd/Ctrl+O | projector on or off |
| Cmd/Ctrl+K | focus search |
| Cmd/Ctrl+/ | show every shortcut |

## Fixing a hymn text

Right click a slide in the Hymns tab, or click **Edit**. An editor window
opens on that slide. It has one box per slide. A Romanian or Italian hymnal
gets a row of buttons for its letters. Press Cmd/Ctrl+S to save. Escape
closes the editor and asks first when you changed something. Keys you type
there never move the projector.

A saved fix shows everywhere at once. A live hymn changes on the projector
too. With Original on the projector keeps the pages of the file. The hymn
gets a pencil in the list and an Edited tag. Search finds the new words.
**Reset** in the editor brings back the hymnal text.

The fix is a text file in the `edits` folder of the app data folder. The
hymnal files stay as they are. A hymnal update keeps your fix when the hymn
keeps its number of slides. An update that adds or removes a slide leaves
your fix unused. The hymn then shows the new hymnal text. Some limits:

- A hymn with chords cannot be fixed. The fix would drop them.
- A fixed `.pptx` hymn turns into plain text with the look of your theme.
  Original still shows the file.
- A `.pptx` whose title slide has two lines cannot be saved.
- When a hymnal update renames a hymn file, the fix follows it only when
  the number and the title stay the same.
- On macOS Cmd+Q quits Lumen at once. It does not ask about unsaved text in
  the editor. Close the window with its button to be asked first.

## Text slides

A text slide shows a notice or any words you type. Type a title in the add
box of the Program tab and pick **New text slide**. An editor window opens.
It has a box for the title and a box for the text. Select a few words and
press **Bold** or pick a color. Press Cmd/Ctrl+B for bold. The title shows
larger and in bold. Long lines wrap on the screen.

Pick what shows behind the words: the live theme, another theme or a
picture. The next point shows under your active theme again. Press
**Add to program** to save. Edit or a right click on the row opens it again.
A save while the slide is live changes the projector at once.

A slide whose picture or theme is gone warns on its row. It still goes live
on the live theme. **Locate** under the Preview picks a new picture.

The boxes have no undo. A text slide is one slide. It has no font choice
and no text position.

## Song files

A song is a plain text file. It has an optional header, a `[Label]` line
for each section, and a blank line between slides.

```
Title: Cerul, pământul
Number: 150

[Verse 1]
Cerul, pământul se vor topi!
În veci Cuvântul, în veci Cuvântul,
În veci Cuvântul nu va pieri!
```

The format follows the plain text song format that FreeShow and ProPresenter import and export.

The hymnals Lumen downloads use the same format. So does a folder of your
own songs that you add as a library.

## Bible versions and copyright

Bible text comes from the Lumen Bible library in the
[lumen-assets](https://github.com/AbelHristodor/lumen-assets) repository. It
holds over a thousand versions in more than 200 languages. They were
converted from the
[Beblia/Holy-Bible-XML-Format](https://github.com/Beblia/Holy-Bible-XML-Format)
repository. The copyright of each version belongs to its owner. The app marks
what the library knows. It marks the versions known to be public domain, such
as `en_kjv`. It also marks the ones known to be restricted, such as `en_niv`.
An unmarked version is not known to be free. Check the license before you use
a version in public.

## Under the hood

Lumen is a native app written in Rust. There is no browser inside and no
Electron. It is about 34,000 lines in four crates, and the Windows installer
is 11 MB.

- Every slide is drawn on the GPU by Lumen's own renderer. It is built on
  wgpu and runs on Metal, Direct3D 12 and Vulkan. The previews, the Live
  strip and the projector all use it, so what you check is what the room
  sees.
- The seven Scene backgrounds are WGSL shaders. Light rays, Bokeh, Silk,
  Aurora, Mist, Water and Stars are computed on the GPU frame by frame. They
  are code, so they add no media files to the download.
- Search runs on nucleo, the fuzzy matcher of the Helix editor. It looks at
  the number, the title, the file name and every line of the lyrics. It
  ignores accents and forgives letters you leave out.
- Lumen reads `.pptx` files with its own parser and lays the text out again
  under your theme. It needs no Office install for that.
- Text is shaped by cosmic-text and rasterized at the exact size of the
  output, so it stays sharp on any projector.
- Video is decoded by ffmpeg into raw frames and paced against the audio
  clock, so picture and sound stay together.
- The app draws a frame only while something moves. A still slide costs
  nothing.
- The test suite runs on macOS, Windows and Linux before every
  release. The renderer runs headless in it and its output is compared with
  golden images.

Some numbers, with all nine hymnals loaded:

| | |
|---|---|
| Hymns and slides in the index | 2,703 and 14,381 |
| Index built from scratch | 150 ms |
| Index loaded from its cache | 26 ms |
| One fuzzy search over everything | 6 to 38 ms |

Measured on an Apple M4 with a release build.

## For developers

Lumen is written in Rust with Iced 0.14 and wgpu. It reads plain text songs
and `.pptx` files and draws the slides itself.

```sh
cargo build --release -p sda-app      # binary at target/release/lumen
cargo run --release -p sda-app        # build and run
cargo test --workspace
```

You need Rust 1.88 or newer. On Linux install `libxkbcommon-dev
libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
libgtk-3-dev libasound2-dev` first.

[CLAUDE.md](CLAUDE.md) describes the architecture, the tests and the release
workflow.

### Hymnal catalog

The hymnals are not in this repo. They live in
[lumen-assets](https://github.com/AbelHristodor/lumen-assets), one folder of
text songs per hymnal plus an index that lists them.

- Every push to `main` of lumen-assets checks the catalog and publishes it.
  The files go to its release named `catalog`: `hymnals.json` and one
  `<code>.zip` per hymnal. There are no versions.
- Lumen reads that release. At every start it checks each downloaded hymnal
  and downloads it again when its file changed. So a change to a hymn
  reaches every app at its next start, with no app release.
- A hymnal that is new in the catalog is not downloaded by itself. A chip
  tells the user, and they pick it in the Hymnals dialog.
- To add or fix a hymnal, edit lumen-assets and push. Its README has the
  steps.

The catalog is checked by a test of this repo. It reads a lumen-assets
checkout beside this one, or the folder that `LUMEN_ASSETS` names, and skips
when there is none:

```sh
cargo test -p sda-core --test hymnal_test
```

### Configuration

Config is a TOML file in the OS config directory:

- macOS: `~/Library/Application Support/org.hymnal.HymnFinder/config.toml`
- Windows: `%APPDATA%\hymnal\HymnFinder\config\config.toml`
- Linux: `~/.config/HymnFinder/config.toml`

Point `hymnals_url` at your own hymnal catalog, pick a Bible version, or add
libraries directly. A catalog address holds `hymnals.json` and one
`<code>.zip` per hymnal. With no `hymnals_url`, Lumen reads the lumen-assets
catalog. Point `bibles_url` at your own Bible library. It holds `index.json`
and one `<code>.zip` per version. With no `bibles_url`, Lumen reads the
Bibles of lumen-assets:

```toml
hymnals_url = "https://example.com/hymnals"
bibles_url = "https://example.com/bibles"
bible_version = "en_kjv"

[[libraries]]
name = "My hymns"
path = "/path/to/hymns"
enabled = true
managed_by_git = false
```

Logs are kept in a `logs` folder inside the app data folder. A crash is
written there with a backtrace.

### Fonts

Inter, Noto Serif, Lora, Playfair Display, Literata, Jost, Nunito Sans, and Cinzel
use the SIL Open Font License. Roboto Slab uses the Apache 2.0 license.

The Silk and Water scenes follow math from Paper Shaders, Apache 2.0.
