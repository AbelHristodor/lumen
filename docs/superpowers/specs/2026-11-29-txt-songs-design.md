# Text songs: a second hymn format and a text hymnal

Status: approved 2026-11-29.

## Goal

Lumen reads songs from plain text files as well as from pptx files. Text is
the default. The shipped hymnal of 921 hymns is converted to text once and
is published as a release asset. The text format is the one FreeShow and
ProPresenter also read and write, so people can move between the tools.

## What exists

- A library folder is crawled for `.pptx` files by `index::crawl_pptx_paths`.
  `index::refresh_index` parses each one with `pptx::extract` into a `Hymn`
  and caches the result by path and mtime under `CACHE_VERSION` 8.
- `pptx::extract` returns `ParsedPptx` with a number, a title and slides. The
  number comes from the file name through `hymn_number_from_stem`. A stem
  with no leading digit becomes the number as a whole.
- A `Slide` holds text boxes, a background and notes. A `Run` may carry a
  font, a size, a color and bold. Theme properties on Inherit take those.
- The Default theme has every text property on Inherit. With nothing to
  inherit `resolve` falls back to Inter, auto size, white, centered, a 6
  percent margin and a black background. Auto size has no ceiling for a
  hymn box.
- The hymnal lives in `assets/920` as 921 pptx files, 53 MB. The release
  workflow zips it into `hymns.zip`.
- The app downloads `releases/latest/download/hymns.zip` when its ETag
  changes. `sync_hymns` unpacks to a temp dir, removes the old
  library dir and renames the new one in. The whole folder is replaced.
  Released versions index only `.pptx`.
- The as is toggle renders the pptx itself through LibreOffice or
  PowerPoint.
- History entries and as is overrides are keyed by the hymn file path.
  `select_history` finds a hymn by that exact path.

## Findings about the hymnal

Measured on 2026-11-30 by a trial run of the converter over `assets/920`.

- 921 hymns. Every file parses. Every hymn opens with a title slide.
- 915 hymns number their verses in the text, as `1.` or `1 .` at the start
  of a line. 5 of them hold two numbered verses on one slide.
- Hymns 001 to 005 carry the verse number in a text box of its own. The
  pptx reader drops that box as chrome.
- 16 hymns have verse numbers that do not run 1 to n. The source has a
  missing or a repeated number.
- 300 hymns mark the refrain with `R.`, `R .` or `R:` at the start of a
  line. 846 of those lines sit in the middle of a slide, under the verse.
- 10 slides start with a marker such as `continuare1.`. It says the slide
  goes on with verse 1.
- 5 slides spell the footer `IMNURI CREȘTINE 2013` wrong, so the pptx
  reader shows it as a lyric. Hymns 664a and 664b show their counter
  `664b/920` as a lyric for the same reason.
- Lines carry tabs and leading spaces. One title holds a tab.
- The text uses the cedilla letters `ţ` and `ş`. All nine bundled fonts have
  both the cedilla and the comma forms.
- No slide has notes. No run is italic.
- 51 hymns hold soft line breaks inside a paragraph. The pptx reader dropped
  them and glued the two lines.
- 29 hymns split their title over two lines of the title slide.
- The converted hymnal is 661 KB of text, 494 KB zipped, in 4177 slides.

## Decisions

Settled with the owner on 2026-11-29.

1. Text files carry words and metadata only. The active theme sets the
   whole look.
2. Verse numbers and the title leave the lyrics. They live in labels and in
   the header.
3. Verse numbers are not shown on the projector.
4. The shipped hymns lose the as is look.
5. The converter writes the correct Romanian letters `ț` and `ș`.
6. In scope: reading text songs in libraries and converting the shipped
   hymnal. Nothing else.
7. A reader next to the pptx reader. Both produce the same `Hymn`.
8. The text hymnal is the default library. It replaces the pptx files in
   `assets/920` and ships as `hymns.zip`.
9. Old installs do not matter. A version that reads only pptx loses its
   hymns on its next sync and must update.

These points came from the spec review and from the trial run.

- A refrain marker starts a `[Chorus]` section and a slide of its own. A
  verse and its refrain shared one slide in the pptx. They are two slides
  now, as in the other tools.
- Auto size gets a ceiling for text hymns. See From a song to a hymn.
- The Default theme needs no change. Its fallbacks already give a full
  look.

## The text format

One song per file. Extension `.txt`.

### Encoding

- UTF-8, with or without a byte order mark.
- UTF-16 with a byte order mark.
- Anything else is read as UTF-8 with bad bytes replaced.
- Line ends are LF, CRLF or CR. A vertical tab and the Unicode line and
  paragraph separators also end a line.

### Blocks

A blank line separates blocks. A line that holds only spaces counts as
blank.

**Header block.** Optional. The first block is a header when every line is
`Key: Value` and at least one key is known. A key in a header may hold
spaces and digits, such as `CCLI Number`. A known key is one word of
letters with a value. Other values may be empty.

| Key | Use |
|---|---|
| `Title` | Song title |
| `Number` | Hymn number. Wins over the file name. |

`Author`, `Artist`, `Copyright`, `CCLI`, `Key` and `Notes` are read and
dropped, and so is every other line of the header. A block is a header only
when it holds at least one of these keys. Keys are matched without regard
to case.

**Section label.** A line that holds only a name in square brackets, such as
`[Verse 1]` or `[Refren]`. It names every slide up to the next label. The
name is kept as written.

**Slide.** A block of lyric lines. Each line is one line on screen.

**Footer block.** Optional. The last block when it mentions `CCLI` with a
number, or `songselect`, or starts with `©` or `copyright`. It is metadata
and never a slide.

### Tolerated on read, never written

| In the file | What the reader does |
|---|---|
| `Verse 1:` alone on a line | A section label |
| A bare known word alone at the top of a block, such as `Chorus` or `Refren 2` | A section label |
| A chord in brackets inside a line, such as `[G]Slavă [D/F#]Ție` | Removed |
| A line of bracket chords only | Dropped |
| A last line `x2` to `x9` in a slide | The slide appears that many times |
| `Key=Value` lines anywhere | Metadata, removed from the lyrics |
| A web address as the last line of the file | Dropped |
| A first slide that holds only the title | Dropped |
| A label with no lines under it | Dropped |

A bracket holds a chord and not a label when its content is a chord name:
a letter from A to H, an optional `#` or `b`, an optional quality such as
`m`, `maj`, `min`, `dim`, `aug` or `sus`, optional digits, and an optional
slash bass note.

The known bare words, without regard to case or accents: verse, chorus,
pre-chorus, prechorus, bridge, intro, outro, interlude, instrumental, tag,
ending, refrain, strofa, refren, cor, final, strofe, ritornello, ponte.

A lyric line that starts with a number and a dot stays a lyric. Only the
converter treats it as a verse number.

### What Lumen writes

The header block with `Title` and `Number`, then sections with bracket
labels, slides separated by one blank line, a final newline. No chords, no
repeat markers, no footer. Labels are English: `[Verse 1]`, `[Chorus]`.
FreeShow maps those names to its own groups.

### Example

```
Title: Cerul, pământul
Number: 150

[Verse 1]
Cerul, pământul se vor topi!
În veci Cuvântul, în veci Cuvântul,
În veci Cuvântul nu va pieri!
```

## Design

### Core: the song text module

A new module `sda-core/src/songtxt.rs`.

```rust
pub struct Song {
    pub title: String,
    pub number: Option<String>,
    pub sections: Vec<Section>,
}

pub struct Section {
    pub label: Option<String>,
    /// Each slide is its lines.
    pub slides: Vec<Vec<String>>,
}

pub fn parse(text: &str) -> Song;
pub fn write(song: &Song) -> String;
pub fn decode(bytes: &[u8]) -> String;
pub fn extract(path: &Path) -> Result<ParsedSong>;
```

- `parse` never fails. Text with no lyric line gives a song with no slides.
- `write` then `parse` gives the same song.
- `extract` reads the file, decodes, parses and builds the slides.

### Core: from a song to a hymn

- `ParsedPptx` becomes `ParsedSong` in `model.rs`. Both readers return it.
- The file stem is split at its first space. When the first word starts
  with a digit it is the number, through `hymn_number_from_stem`, and the
  rest is the name. Else the whole stem is the name and there is no
  number. `150 Cerul` gives `150` and `Cerul`. `Amazing Grace` gives no
  number. The pptx reader keeps its rule.
- Number: the `Number` header, else the number of the stem.
- Title: the `Title` header, else the name of the stem, else the first
  lyric line.
- `hymn_number_from_stem` and `is_chrome` in `pptx.rs` become public so the
  text reader and the converter use them.
- `is_marker` in `pptx.rs` also matches a counter such as `664b/920`.
- The pptx reader starts a new paragraph at a soft line break. For the
  title a soft break counts as a space.
- Slide 0 is a title slide built from the title. It is one text box with
  one line.
- Every other slide is one text box with one paragraph per line and one run
  per paragraph. No font, size, color, bold, alignment, frame or background
  is set. The theme decides all of it.
- `Slide` gets `label: Option<String>`. The text reader fills it. The pptx
  reader leaves it empty.
- A song with no slides is not a hymn. `extract` returns an error and the
  index skips the file like a corrupt pptx.
- Any other `.txt` file in a library folder becomes a hymn, a readme too.
- A box with no frame gets a ceiling for auto size in `resolve_box`, one
  constant `SONG_MAX_PT`. It starts at 48, the title size of the old
  hymnal. Without it a one line slide fills the screen and the size jumps
  from slide to slide. A theme with a fixed size is not affected. This is
  a shortcut. The better fix is one size for the whole hymn.

### Core: the index

- `crawl_pptx_paths` becomes `crawl_song_paths`. It returns `.pptx` and
  `.txt` files. It skips `~$` lock files and macOS `._` resource files.
- When one folder holds a `.txt` and a `.pptx` with the same stem, only the
  `.txt` is returned.
- `parse_one` picks the reader by extension.
- `CACHE_VERSION` goes to 9 because `Slide` changed.

### App

- The as is toggle is shown only for a hymn whose file is a pptx.
- The number chip on a thumbnail in the Present tab shows the section label
  after the number. The label is not drawn on the projector.
- No new UI string.

### The converter

A developer tool, `crates/sda-core/examples/convert_hymnal.rs`. It is not
part of the app. It reads a pptx folder and writes a text folder with the
same sub folders and stems. It runs once on `assets/920` before the pptx
files are removed. A later run takes the pptx files from git history.

Rules per hymn:

1. The title is every line of the title slide that is not chrome, joined
   by one space. The title slide is dropped.
2. Every line is trimmed and runs of spaces and tabs become one space, in
   the title too. Empty lines are dropped.
3. `ţ ş Ţ Ş` become `ț ș Ț Ș`, in the title too.
4. A `continuare1.` marker at the start of a line is removed.
5. Lines the pptx reader calls chrome are dropped. So is a line that ends
   with `2013`. A line that starts with `Imnul` stays, because one lyric
   does.
6. The boxes of a slide are joined in order.
7. A line that starts with a number and a dot starts the section
   `[Verse N]` and a new slide. The number and the dot are removed.
8. A line that starts with `R.`, `R .`, `R:` or `Refren:` starts the
   section `[Chorus]` and a new slide. The marker is removed.
9. Any other slide stays in the section before it.
10. Slides before the first label have no label.
11. A slide left with no lines is dropped.

The tool prints a report:

- Hymns with no numbered verse. The trial run gave 6: 001, 002, 003, 005,
  806 and 843.
- Hymns whose verse numbers do not run 1 to n. The trial run gave 16.
- Hymns where rule 7 split a slide. The trial run gave 5.

Hymns 001 to 005 get their verse labels by hand, one per slide in order.

Hand fixes made on 2026-11-30 after the last run. The text files are the
source from here on.

- 10 hymns got `[Verse 1]` on a first slide whose number was missing.
- 7 hymns with a repeated verse number were numbered in order.
- 845 lost its last slide, a copy of verse 4.
- 806 got the labels `[Varianta A]`, `[Varianta B]` and `[Varianta C]` in
  place of its `A.`, `B.` and `C.` markers.
- 42 lines that held two verse lines were split. They were wider than the
  frame at 30 pt and made their slide small.
- 27 line tails that start with a small letter were joined to the line
  above.
- 2 refrain slides took the line breaks of the first slide of that
  refrain.
- 7 missing spaces after a comma were added and one repeat sign in 517 was
  closed.

Every slide now has a label and every hymn counts its verses from 1.
`hymnal_test.rs` holds both rules. Under the Default theme the smallest
lyric slide draws at about 26 pt.

The tool checks its own work in two ways.

- Before it converts, it asserts the start of the text for fixture
  `356.pptx`.
- Every text it writes must parse back to the same song. A mismatch stops
  the run.

### The hymnal in the repo

- `assets/920` holds 921 `.txt` files in the same sub folders and with the
  same stems. The pptx files are removed and stay in git history.
- `CLAUDE.md` and `README.md` say that hymns are text files or pptx files.
- The Settings hint for user libraries names both formats in all three
  languages.
- The fixture `ffmpeg_info.txt` is renamed to `ffmpeg_info.log`. The app
  tests index the fixtures folder and would read it as a hymn.
- `CHANGELOG.md` gets an entry.
- The four pptx test fixtures in `crates/sda-core/tests/fixtures` stay.

### Shipping

- The release workflow is unchanged. It zips `assets/920` into `hymns.zip`,
  which now holds text files. The zip drops from 53 MB to about 500 KB.
- `DEFAULT_HYMNS_URL` and saved configs are unchanged.
- The new app syncs once because the ETag differs. `sync_hymns` replaces
  the whole library folder, so no pptx file is left beside the text files.
- The app release and the text `hymns.zip` go out together. A new app that
  syncs an old pptx zip still works because it reads both formats.

## Tests

Core, `songtxt`:

- The example file parses to its title, number, one section and one slide.
- A file with no header takes the title from the stem, then from the first
  line.
- `Number` wins over the file name. A stem `664b` gives `664b`. A stem
  `Amazing Grace` gives no number.
- Bracket labels, colon labels and bare known words all start a section.
- A lyric line that only looks like a label, such as `Vino:`, with more
  lines after it in the same block stays a lyric unless the word is known.
- Chords inside a line are removed and a chord only line is dropped.
  `[Verse]` is a label and `[Am7]` is a chord.
- `x2` repeats a slide. `x0` and `x12` are lyrics.
- `Key=Value` lines become metadata.
- The CCLI footer and a trailing web address are not slides.
- A first slide equal to the title is dropped.
- CRLF, a UTF-8 byte order mark and UTF-16 with a byte order mark all read
  the same.
- `write` then `parse` returns the same song for a song with three
  sections.
- A file with no lyric line is an error from `extract`.
- Every slide but the title slide has no style set and carries its label.

Core, resolve:

- A box with no frame resolves with the ceiling. A box with a frame
  resolves without it.

Core, index:

- A folder with `1.txt` and `2.pptx` indexes two hymns.
- A folder with `1.txt` and `1.pptx` indexes one hymn, from the text file.
- A text file with only a header is skipped.

Core, hymnal:

- Every file in `assets/920` parses, has a title, a number and at least
  one lyric slide, and holds no tab, no `ţ`, no `ş` and no chrome line.
- There are 921 hymns and their numbers are unique.
- No lyric line starts with a digit or with `R.`.
- Every file is in the strict form. `write` of its `parse` gives the file
  back.

App:

- A text hymn shows in search, in the preview and goes live.
- The as is toggle is shown for a pptx hymn and not for a text hymn when a
  converter is present.
- A thumbnail chip shows its section label.

Manual, by the owner. No agent launches the app.

- Export one song as text from ProPresenter and one from FreeShow, drop
  both into a library folder and check slides and labels.
- Open one converted hymn in FreeShow and in ProPresenter.
- Read the converter report and spot check twenty hymns against the pptx.
- Look at a short slide and a long slide on the projector and tune
  `SONG_MAX_PT`.

## Risks

- Rule 8 turns 846 slides of a verse and its refrain into two slides
  each. The words are the same and the operator presses next more often.
- Rule 7 turns five slides of two verses into two slides each.
- The hand fixes changed line breaks and labels in 59 hymns. The words
  stayed the same, apart from the dropped copy in 845.
- A readme in a user library shows up as a hymn.
- ProPresenter's text export has not been seen. The manual check covers it.
  The reader is tolerant by design.
- The look of every hymn under the Default theme changes from Georgia in
  the pptx to Inter.
- Versions that read only pptx show no hymns after their next sync until
  they update. The owner accepted this.
- History entries and as is flags saved for `.pptx` paths no longer match.
  A click on such a history entry searches the hymn number and selects
  nothing.

## Out of scope

- Import by drop or by a picker.
- Converting a user's own pptx library inside the app.
- Editing or creating songs in the app.
- Export to text from the app.
- Text files in the Media deck.
- Reading `.show` and `.pro` files.
- A theme switch that shows verse numbers on the projector.
- Using `Author`, `Copyright` and `CCLI` in the footer.
- One auto size for a whole hymn.
- Mapping saved history paths from `.pptx` to `.txt`.
