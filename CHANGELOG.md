# Changelog

## Unreleased

Play the recording of a hymn under its slides.

### Accompaniments

- A hymn of a downloaded hymnal can have an accompaniment. It is a recording the congregation sings over. The Romanian hymnal `ro_ic920` has one for each hymn.
- Play accompaniment in the Hymns tab and under the Preview of a hymn point plays it in the music player of the Live strip. The strip shows the number and the title of the hymn.
- The hymn does not need to be live. Moving the slides, Stop and another live hymn never stop the sound. Go Live never starts it.
- A second press on a playing accompaniment starts it again from the beginning.
- The first play of a hymn downloads its file and then starts it. The button shows the progress. A second press cancels the download. A press on another hymn wins.
- A failed download says so on the button. The next press tries again. A downloaded file plays at once the next time, also with no internet.
- A hymn with an accompaniment shows a note in the search list. The button is off for a hymn with none.
- The Hymnals dialog downloads every accompaniment of a hymnal for a service with no internet. It shows the size first, then how many files are done. Cancel stops it and a second run skips the files already there.
- Remove accompaniments in the Hymnals dialog frees the disk and keeps the hymnal. It asks first.
- Hymnal updates keep the downloaded accompaniments. Removing a hymnal deletes them.

## v2.6.0

Fix a hymn text yourself. Write your own slides. Browse your media next to the program. Read on through the Bible one verse at a time.

### Hymn editor

- Fix the text of a hymn on your own computer. Right click a slide in the Hymns tab or click Edit.
- The editor opens in its own window on the chosen slide. It has one box per slide and a row of buttons for Romanian or Italian letters.
- A saved fix shows at once. A live hymn changes on the same slide with no transition. A hymn live with Original on keeps its pages.
- Keys typed in the editor never move the projector.
- A fixed hymn shows a pencil in the list and an Edited tag. Search finds the fixed words.
- A fix stays when the hymnal updates or syncs again. Reset brings back the hymnal text.
- A fix is not used when an update changes the number of slides of the hymn.
- Closing the editor or the main window with unsaved text asks first.

### Text slides

- A program can hold a text slide. Type a title in the add box and pick New text slide.
- The text slide editor has a title box and a body box. Bold and six colors work on the selected words.
- A text slide shows under the live theme, under a theme you pick or over a picture. The next point shows under the active theme again.
- Saving a live text slide changes the projector in place.
- A text slide whose picture or theme is gone warns on its row and still goes live on the live theme. Locate picks a new picture.
- An older Lumen skips a program file that holds a text slide.
- Known limits: the boxes have no undo. A text slide is one slide. It has no font choice and no text position.

### Program

- The Program tab has three columns. A Live pane on the right shows what the projector shows.
- A media explorer under the Live pane lists the photos, videos, sounds and slide files of a folder.
- A click on a file in the explorer adds it to the program after the selected point.
- The explorer tiles show a picture of each photo, video and slide file.
- The explorer opens the last folder again at the next start.
- Only LibreOffice draws the first page of a slide file in the explorer. Browsing never opens PowerPoint.
- A program takes `.ppsx`, `.ppt`, `.pps` and `.odp` slide files next to `.pptx`.
- A slide file that needs LibreOffice or PowerPoint says so. It loads once Detect again finds a converter, or at the next start.

### Bible

- Next and Prev read on past the live Bible verses one verse at a time.
- Reading on crosses into the next chapter and stops at the end of the book.
- A Bible point of a program reads on too. Next point still moves to the next point.
- The verses pane marks the live verse and follows the reading into the next chapter.
- A click on a verse of the live chapter puts it live. Cmd/Ctrl click selects it instead. Sliding off the verse before the release cancels the click.
- The Preview shows the live slide once a verse is live. It moves with Next and Prev. Picking other verses shows the selection again.

### Hymns

- The preview follows the live slide while the live hymn is selected.
- A click on a slide of the live hymn puts that slide live. A click on another hymn only previews it.
- The live slide of the live hymn carries a LIVE tag. The Preview head says that a click shows the slide.
- Turning Original off on the live hymn shows the parsed slides on the projector at once.
- The Go Live, Add to program and Edit buttons wrap so each one shows at the smallest window.

### Tour

- The first start shows a tour of every tab and its keys.
- Settings can show the tour again.

### Keyboard

- In the editor window: Cmd/Ctrl+S saves. Cmd/Ctrl+W closes. Escape cancels. Tab and Shift+Tab move between the boxes.
- In the text slide editor: Cmd/Ctrl+B sets bold.
- In the tour: Right, Enter and Space go to the next step. Left goes back. Escape leaves.

### Fixes

- A slide file with dots in its name converts with LibreOffice.
- A converter that hangs is stopped after two minutes. A PowerPoint dialog could keep it waiting forever.
- Lumen downloads ffmpeg at start when the computer has none. A video then loads later with no internet. Before, the first video on a computer with no internet failed with a network error.
- Lumen opens on screen again after it was closed while minimized on Windows. Before, the window opened out of sight until the Lumen data folder was deleted. A window saved on a screen that is unplugged now opens centered.

## v2.5.0

### Program

- A new Program tab holds the whole service as one list: hymns, Bible verses, images, videos, slides and sound. Each point is one click or one key away.
- Programs are saved on every edit. Create, rename and delete them and switch between them.
- Type a hymn number, a title, a Bible reference, a few words of a verse or a file name into the add box. Drop files on the tab. The Hymns and Bible tabs have an Add to program button. A finished download in Settings has one too.
- Next point puts the following point live from any tab. The Live strip shows where you are, such as point 2 of 7.
- A sound point plays on Go Live and can show black, keep the screen or show the theme background.
- A point whose file is gone shows a warning and can be pointed at a new file.
- A removed point comes back with Undo.

### Changed

- The Present tab is now called Hymns.
- The Media tab is gone. Its list is the Program tab. The YouTube download is in Settings under Downloads.
- The Program tab is the first tab. Cmd/Ctrl+1 opens it. Hymns is Cmd/Ctrl+2 and Bible is Cmd/Ctrl+3.
- The right arrow stops at the last slide of a point. Use Next point to move on.
- Selecting a sound file no longer loads it. Go Live plays it.
- The Hymns and Bible tabs have a new look that matches the Program tab.
- The hymn history and the verse history each have a Clear history button. It asks first.

### Keyboard

- Cmd/Ctrl+Left and Right go to the previous or next point.
- Cmd/Ctrl+Enter adds the hymn or the verses on screen to the program.
- On the Program tab: Cmd/Ctrl+Up and Down move the selected point. Delete removes it. Cmd/Ctrl+Z brings it back. Cmd/Ctrl+Backspace clears the list.
- On the Program tab: Cmd/Ctrl+P opens the program menu. Cmd/Ctrl+N makes a new program. F2 renames it. Cmd/Ctrl+L picks the next hymnal in the add box.

### Updates

- Lumen now updates itself on macOS. It downloads the new version at start and swaps the whole app. Before this the Mac app only opened the download page.
- A Restart to update button shows in the top bar and in Settings once the new version is installed. One click starts it. The button is off while the projector is on and the app never restarts on its own.
- Every update is checked against a signature before it is installed. A file that fails the check is refused.
- Mac users on 2.4.4 or older install this version by hand one last time.

## v2.4.4

### Media

- Music under hymns and verses. Add a sound file to the deck and select it. A small player then shows in the Live strip on every tab, with play, seek and volume. It takes mp3, wav, m4a, flac, ogg, aac and opus.
- The music keeps playing when a slide changes, when the tab changes and when every window is hidden.
- A deck video and the music never play together. The one you start last plays and the other pauses.
- The X on the music player puts it away. The file stays in the deck and a click on its row brings the player back.
- The Live strip has a new layout. The live controls, the display picker and the Projector button sit in one block on the right.

### Projector

- The projector can show on several screens at once. Each screen shows the same slide at its own size.
- Save a set of screens as a preset in Settings under Display. Pick the preset next to the Projector button.

### Bible

- Over a thousand Bible versions in more than 200 languages, from the Lumen Bible library. Versions in the app language come first in the Bibles dialog.
- A version with only the New Testament or with missing books is marked in the Bibles dialog.
- The book list shows only the books a version has.

## v2.4.3

### Fixes

- The quality buttons of a video download wrap onto a second line. A video with five or more qualities pushed them over the edge of the panel.

## v2.4.2

### Fixes

- The macOS app no longer quits at launch on a Mac without Homebrew. The Apple Silicon build needed Homebrew's liblzma, which now ships inside the app.
- History rows open again after the move to downloaded hymnals. A row from an older version finds its hymn by number and title. The rows no longer show a date, so long titles fit.
- The Linux tar.gz, AppImage and rpm no longer need the distro's libbz2 and liblzma. Fedora names libbz2 differently from Debian, so the app did not start there.
- The Windows app no longer needs the Visual C++ runtime. A clean Windows install was missing VCRUNTIME140.dll.

## v2.4.1

### Hymns

- The hymnals now come from their own repo, lumen-assets. A change to a hymnal reaches every app at its next start, with no app update.
- A chip tells you when new hymnals are available. Click it to open Hymnals.
- A long title no longer pushes the hymnal tag out of its search row.
- Version 2.4.0 reads the hymnals from the app release. It gets no more hymn updates from this release on. Update the app.

## v2.4.0

### Hymns

- Several hymnals side by side. Open Hymnals in the Present tab to download or remove one.
- Nine hymnals to choose from. Romanian: Imnuri Creștine 920, Imnuri Creștine 736, Imnuri Tineret, Imnuri Companioni, Imnuri Exploratori, Imnuri Licurici, Imnuri AMiCUS and Alte imnuri. Italian: Canti di Lode.
- Pick the hymnal to browse above the search box. Search covers every hymnal, or only the current one.
- A first run downloads the hymnal for the app language. Romanian gets Imnuri Creștine 920 and Italian gets Canti di Lode. In English, open Hymnals and pick one.
- Force sync downloads every hymnal you have again. It never touches your own folders.
- The library chip shows while the app checks the hymnals at startup.
- Hymns can be plain text files. One song per file, `[Verse 1]` and `[Chorus]` labels, a blank line between slides. The format follows the plain text song format that FreeShow and ProPresenter import and export.
- The hymnals are text. The active theme sets their whole look. A verse and its refrain are two slides.
- A `.txt` song wins over a `.pptx` of the same name in a library folder.
- The Original toggle shows only for pptx hymns.
- A soft line break inside a pptx paragraph now starts a new line.
- Versions up to 2.3.0 get no more hymn updates, and a fresh install of one finds no hymns. Update the app.

## v2.3.0

### Media

- The Videos tab is now Media. Build a deck of photos, videos and pptx files and present it like a hymn.
- Add files with the picker or drop them on the window. Drag rows to reorder them.
- Left and Right change the slide on every deck. `[` and `]` seek a video 10 s. Before, the arrows seeked a live video.
- New keys on the Media tab. Up and Down select. Cmd/Ctrl+Up and Cmd/Ctrl+Down move the item. Delete or Backspace removes it. Cmd/Ctrl+I adds files.
- A pptx in the deck shows its real pages when LibreOffice or PowerPoint is installed, else its text under the active theme.
- A selected video shows its first frame in the preview before Play is pressed.
- Long file names in the deck are cut in the middle with an ellipsis and keep their extension.

### Bible

- Show the same verses in up to three versions on one slide. Add a version next to the main picker and remove it with its X.
- Each verse starts on its own line and so does each version. Pick a symbol like `~` to lead the line of each following version.
- The Live strip names every version shown.
- An extra version is left out of a chapter where its books or verse counts differ from the main version.

### Themes

- New Scene backgrounds, drawn live: Light rays, Bokeh, Silk, Aurora, Mist, Water and Stars. Each has its own colors, speed and intensity in the theme editor.
- Ten new themes use them: Glory, Nave, Vespers, Advent, Grace, Covenant, Northern Lights, Still Waters, Morning Mist and Firmament.
- Five new fonts: Playfair Display, Literata, Jost, Nunito Sans and Cinzel.
- Click the color square next to any color in the theme editor to open a color picker. Drag in it and the preview follows. It also offers the colors the theme already uses.

### App

- The Lumen wordmark uses Inter, the same font as the rest of the window.
- Logs are kept in rotating files in the app data folder. A crash is written there with a backtrace. On Windows the app has no console, so before this a crash left nothing behind. Warnings and errors from the graphics stack are logged too.

## v2.2.2

### Hymns

- The status pill after a library sync reads Synced. The hymn count is gone.

## v2.2.1

### Videos

- ffmpeg and yt-dlp downloads now match the machine. Linux aarch64 got an x86_64 ffmpeg and a yt-dlp that needed Python. macOS used a source that has shut down, so no Mac could fetch ffmpeg. Both tools are run once before they are kept, so a broken download is reported instead of saved.
- A theme with a video background fetches ffmpeg on its own. Before, it needed the Videos tab to have run first.
- Download history drops files that were deleted or moved.
- No more Broken pipe output from ffmpeg when the app quits, and no ffmpeg left running after it.

### Hymns

- A deck that crashes the parser is skipped instead of failing the whole index.

## v2.2.0

### App look

- The operator window takes its colors from the app mark: navy, gold, lavender. The wordmark is set in Lora.
- Settings has an App theme section with four palettes. Lumen is the default. Graphite is the neutral look of 2.1 and earlier. Ember is warm charcoal with amber. Dawn is light, cream with a navy accent. The pick is saved and applies at once.
- README screenshots show the 2.2 look.

## v2.1.0

### Bible

- Click a verse to select it, Shift click or drag for a range. The checkbox and "Select to here" are gone.
- One search bar. `mat 10 1` opens Matthew 10:1, `matthew 10 1-5` selects 1 to 5. A Ref | Text toggle switches to text search. Enter presents from the bar.
- A preview pane shows the slides before they go to the projector, with a History card under it like the one on Present. Each presented selection is one row, click to restore.
- Wider preview pane, a reading width cap on the verse list, short button labels, a cog for the Bibles dialog, and a filter inside it.
- Book names and references follow the Bible's language, not the UI language.

### Verses on the projector

- Verses pack into as few slides as fit. Every slide shows its own verse range. "Per slide" became "Smallest text size".
- Verses flow into one wrapped paragraph with a 10% side margin. Verse numbers are small superscripts.
- Auto size stops at 40 pt, so one short verse no longer fills the screen. A fixed theme size is not capped.
- The reference is half the height of its band, regular weight and a little faded, so it no longer competes with the verses.

### Hymns

- Padding spaces and tabs at line ends are dropped, blank edge lines too, and a lone centered text box is centered on the slide. Many files place the box off center.

### Themes

- Fourteen bundled themes: Clean, Paper, Slate, Midnight, Ember, Gold, Ocean, Forest, Dawn, Stone, Aurora, Candlelight, Sanctuary, and Glass. They are written once into the themes folder and can be edited or deleted. Photos are CC0, see `assets/backgrounds/CREDITS.md`.
- The reference on verse slides has its own font, size, color, alignment, and position.
- Two column editor, the preview fills the column, a Hymn | Bible sample toggle. The background type is a pick list, so it fits the form at any window width.
- Themes list in name order, Default first.

### Keyboard and icons

- One shortcut table drives the keys, the key pills on buttons, and a sheet behind ⌘/ or the ? button.
- Enter presents on Present and Bible. Esc clears the search or selection and closes dialogs. Stop moved from Esc to ⌘. so a stray Esc never blanks the hall. ⌘K or ⌘F focus the search of the current tab, → or Space is next, [ and ] step the Bible preview.
- Icons from a Lucide subset on the live strip, Go Live, Present, the search bars, and the Bibles cog.

### Video

- Videos tab: open a video file, preview it with play, pause, a seek bar, 10 s steps, and volume, then present it. Sound plays through the default output. On the projector the picture is letterboxed over black, no theme applies. Space pauses, → ← step 10 s, B blanks and pauses. The file ends to a black screen.
- The downloader is one card on the right of the Videos tab.
- Linux packages now depend on `libasound2` for sound output.

### Present

- The Notes card became a History card.

## v2.0.1

Lumen now ships as real installers instead of archives.

### Downloads

| System | File |
|---|---|
| macOS, Apple Silicon or Intel | `lumen-2.0.1-macos-universal.dmg` |
| Windows x64 | `lumen-2.0.1-windows-x64.msi` |
| Debian, Ubuntu | `lumen-2.0.1-linux-x86_64.deb` or `linux-aarch64.deb` |
| Fedora, openSUSE | `lumen-2.0.1-linux-x86_64.rpm` or `linux-aarch64.rpm` |
| Any Linux | `lumen-2.0.1-linux-x86_64.AppImage` or `linux-aarch64.AppImage` |

- The macOS dmg holds one app that runs on both Apple Silicon and Intel.
  Drag it to Applications.
- The Windows msi installs for your user only, with Start menu and Desktop
  shortcuts. No admin rights needed. Uninstall it from Windows Settings.
- The deb and rpm add Lumen to the app menu.
- Portable files are still there for people who want only the program:
  `windows-x64-portable.zip` and a Linux `.tar.gz` per architecture.
- `SHA256SUMS.txt` lists a checksum for every file.

### Updates

- The msi and the portable files update themselves.
- The macOS app, the deb, the rpm, and the AppImage cannot replace
  themselves. When a new version is out, Lumen says so and the update button
  opens the release page.

### Installers

- `install.sh` installs Lumen.app from the dmg on macOS. On Linux it
  installs the portable program and adds a menu entry.
- `install.ps1` runs the msi.

## v2.0.0

SDA Manager is now **Lumen**. This is a full rewrite with a new look, a new
name, and many new features. Your settings, themes, and hymns carry over.

### New name and logo

- The app is called Lumen. It has a new icon and a new wordmark.
- The program file is now `lumen`, or `lumen.exe` on Windows. It used to be
  `hymnal-gui`.
- The project moved to [AbelHristodor/lumen](https://github.com/AbelHristodor/lumen).
  Old links to `sda_manager` still redirect.

### A new app

The app is rebuilt in Rust with Iced and a GPU renderer. One window holds
five tabs. A Live strip stays in view on every tab and shows what the
projector shows.

- **Present.** Search hymns by number, title, file name, or a line of the
  lyrics. Search is fuzzy and ignores accents, so `plecati` finds
  *Plecaţi-vă*. See recent hymns, preview a slide, and go live.
- **Bible.** Pick a version, browse books and chapters, or type a reference
  like `John 3:16` or `Ioan 3,16`. Search every verse. Send verses to the
  screen a few at a time.
- **Videos.** Paste a link, pick a quality, and download. See progress and
  history.
- **Themes.** Edit a theme with a live preview. Pick fonts, sizes, colors,
  shadows, and outlines. Use a solid, gradient, particle, image, or video
  background. Pick a transition: fade, slide, scale, or blur. Mark
  favorites.
- **Settings.** Manage hymn folders, pick the projector screen, change the
  language, and check for updates.

### Projecting

- The projector opens full screen on the display you choose. Identify shows
  which screen is which.
- Slides that look wrong when parsed can be shown **as is**. Lumen turns the
  file into images with LibreOffice or PowerPoint, if one is installed.
- Text sizes itself to fit the slide.
- If the computer has no usable GPU, Lumen shows a notice.

### Keyboard

| Key | Action |
|---|---|
| Cmd/Ctrl+K | Search |
| Cmd/Ctrl+O | Projector on or off |
| Cmd/Ctrl+1 to 5 | Switch tab |
| Up and Down | Move the selection |
| Enter | Go live with the preview |
| Left, Right, Space | Previous or next live slide |
| B | Blank the screen |
| 1 to 9 | Jump to slide N |
| Esc | Stop the projector |

### Downloads and platforms

- Builds for macOS on Apple Silicon and Intel, Windows x64, and Linux x64
  and arm64.
- On macOS the download also has **Lumen.app** with its icon. The installer
  puts it in `~/Applications`.
- The program is about a third smaller than before.
- The hymn library downloads on first run. Later it updates only when it
  changes.
- English, Italian, and Romanian.

### Upgrading from 1.x

- **Reinstall once.** A 1.x install does not update itself across a major
  version. Use a package or the commands in the [README](README.md#install).
  The installers remove the old `hymnal-gui` program, its folder, its PATH
  entry, and the old desktop shortcut.
- Settings, themes, history, and downloaded hymns stay where they are.
- The app is still unsigned. On macOS, right click it and choose **Open**
  the first time.
