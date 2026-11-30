# Hymnal libraries: a catalog of hymnals, a picker and a search filter

Status: approved 2026-11-30.

## Goal

Lumen holds several hymnals side by side, in different languages, the way
it holds several Bible versions. A catalog lists the hymnals that can be
downloaded. The user downloads the ones they want, picks one to browse, and
searches across all of them or only the current one.

This work builds the mechanism. The catalog starts with one hymnal, the
Romanian "Imnuri Creștine". The owner adds more hymnals later.

## What exists

- `Config.libraries` is a list of `Library` with `name`, `path`, `enabled`
  and `managed_by_git`. One entry is the built in hymnal, marked
  `managed_by_git`. The rest are folders the user added in Settings.
- The built in hymnal is one zip at `Config.hymns_url`. `sync_hymns`
  downloads it when its ETag changes and replaces the folder `hymns` in the
  data dir. `register_default_library` keeps its entry in the config.
- `refresh::index_enabled` indexes every enabled library. Each `Hymn`
  carries the name of its library.
- `Searcher::search` ranks every indexed hymn. An empty query returns all
  of them by number. The hymn whose number equals the query gets a bonus,
  so hymn 150 of every library ties for first place.
- The Present tab has a search box and a result list. A result row shows
  the library name when more than one library is enabled.
- Settings has a Library section: a force sync button and the table of user
  folders with an enable toggle and a remove button.
- Bibles work through a remote index. The Bible tab has a version picker
  and a Bibles dialog with a filter box, one row per version, a public
  domain chip and a Download or Remove button. Files live in the `bibles`
  dir as `<code>.json` with a `<code>.etag` stamp.
- The release workflow zips `assets/920` into `hymns.zip`.
- `hymnal_test.rs` checks every file of `assets/920`. `.gitattributes`
  keeps that folder on LF.

## Research

Done on 2026-11-30.

- Text data exists on GitHub for the English SDA Hymnal, the Spanish
  Himnario Adventista and an Italian Adventist hymnal. None of it has a
  clear license. Most texts are translations of the last century and are
  likely still protected.
- OpenLP and Quelea ship no songs. Users import their own.
- OpenLP is the closest model. A song belongs to a songbook and has an
  entry in it, kept as text. Search can be limited to one songbook.
- OpenLyrics writes `<songbook name="..." entry="48"/>`.

So the catalog carries a public domain flag per hymnal, as the Bible list
does. Lumen marks what it knows and claims nothing more.

## Decisions

Settled with the owner on 2026-11-30.

1. A catalog that Lumen hosts. It starts with the Romanian hymnal only.
2. The catalog ships as release assets of the Lumen repo for now. It will
   move to its own repo later, so its address is one config value.
3. A first run downloads the hymnal the catalog marks as the default for
   the app language. No match means no download.
4. Old installs do not matter. An install that holds the old built in
   hymnal starts over, as on a first run.
5. The Present tab gets a current hymnal picker and a scope switch. An
   empty search box lists the current hymnal. A query searches every
   library. The switch limits search to the current hymnal.
6. A hit in the current hymnal wins at equal match quality. It is a bonus,
   not an absolute rule.
7. `Library` is extended. A downloaded hymnal and a user folder are both
   libraries.
8. The release stops publishing `hymns.zip`.
9. The owner provides the sources of further hymnals when needed.

## The catalog

### Index

`assets/hymnals/index.json` is a list. One entry per hymnal:

```json
[
  {
    "code": "ro_ic",
    "name": "Imnuri Creștine",
    "abbreviation": "IC",
    "language": "Română",
    "songs": 921,
    "default": true,
    "public_domain": null
  }
]
```

| Field | Meaning |
|---|---|
| `code` | Folder name and zip name. The part before the first `_` is the language code, as in Bible codes. |
| `name` | Shown in the picker and in the dialog. Unique in the catalog. |
| `abbreviation` | Short label for a result row. |
| `language` | Language name for people. Groups the rows of the dialog. |
| `songs` | Number of song files. |
| `default` | True for the hymnal a first run downloads for its language. At most one per language. |
| `public_domain` | `true`, `false`, or `null` when unknown. |

`default` and `public_domain` may be left out. They then read as false and
unknown.

### Files in the repo

- `assets/920` moves to `assets/hymnals/ro_ic`.
- `.gitattributes` keeps `assets/hymnals/**` on LF.

### Release assets

The release workflow uploads `hymnals.json`, a copy of the index, and one
`<code>.zip` per folder of `assets/hymnals`. Each zip holds the content of
its folder. `hymns.zip` is no longer built.

### Address

`Config.hymnals_url` is the base address. Its default is
`https://github.com/AbelHristodor/lumen/releases/latest/download`. The
index is `<base>/hymnals.json` and a hymnal is `<base>/<code>.zip`.
`Config.hymns_url` is removed. An old config that still holds the key
loads fine, the key is ignored.

## Design

### Core: the catalog module

A new module `sda-core/src/hymnal.rs`.

```rust
pub struct HymnalInfo {
    pub code: String,
    pub name: String,
    pub abbreviation: String,
    pub language: String,
    pub songs: u32,
    pub default: bool,
    pub public_domain: Option<bool>,
}

pub fn index_url(base: &str) -> String;
pub fn zip_url(base: &str, code: &str) -> String;
pub fn parse_index(json: &str) -> Result<Vec<HymnalInfo>>;
/// `ro_ic` gives `ro`.
pub fn language_code(code: &str) -> &str;
/// The default hymnal for a language code such as `ro`.
pub fn default_for<'a>(index: &'a [HymnalInfo], lang: &str) -> Option<&'a HymnalInfo>;
/// The library entry of a downloaded hymnal under `hymnals_dir`.
pub fn library(info: &HymnalInfo, hymnals_dir: &Path) -> Library;
```

A code must be made of ASCII letters, digits and `_`. `parse_index` drops
an entry with any other code, since the code becomes a folder name.

### Core: libraries

`Library` gains three optional fields, all absent for a user folder:

```rust
pub code: Option<String>,
pub language: Option<String>,
pub abbreviation: Option<String>,
```

- A library with a code is a downloaded hymnal. `managed_by_git` is true
  for it, so the code that tells folders from hymnals keeps working.
- `library::hymnals_dir()` is `hymnals` in the data dir. A hymnal lives in
  `hymnals/<code>` and its ETag stamp is `hymnals/<code>.etag`. The index
  is cached as `hymnals/index.json` with `hymnals/index.json.etag`.
- Library names are unique. `add_user_library` adds ` 2`, ` 3` and so on to
  a folder name that is taken. Everything below identifies a library by
  its name, which is what a `Hymn` carries.
- `Config` gains `hymnal: Option<String>`, the name of the current
  library, and `hymnal_only: bool`, the scope toggle.
- `library::current(cfg) -> Option<&Library>` gives the enabled library
  named by `cfg.hymnal`. When that is unset or gone it gives the first
  enabled library with a code, else the first enabled library.

### Core: an old install

`Core::load` drops a library that has `managed_by_git` and no code. That is
the built in hymnal of an older version. Its folder `hymns` stays on disk
unused. The boot that follows is a first run.

### Core: sync and first run

- `refresh::sync_installed(cfg)` checks every library that has a code. It
  calls `sync_hymns` with the zip address, the hymnal folder and its stamp.
  One failure does not stop the others. It returns both whether any
  hymnal changed and the first error.
- `refresh::install(base, info, hymnals_dir)` downloads one hymnal and
  returns its `Library`.
- `refresh::remove(lib)` deletes the folder and the stamp of a hymnal.
- `refresh::fetch_index(base, hymnals_dir)` syncs the index file and
  parses it.
- A first run is a boot where the folder `hymnals` does not exist. The
  boot worker then fetches the index, picks `default_for` the app
  language, installs it and reports the new library. On success the
  folder exists, with or without a default, so the next boot is not a
  first run. A user who removes every hymnal is not given one again. On
  any failure the index files and the empty folder are removed, so the
  next boot tries again.
- `force_clean_installed` deletes the folder and stamp of every library
  with a code, and the search index cache. `remove` and this function
  never touch a library with no code, so a user folder is safe. An entry
  whose path does not end in its code counts as hand edited and is never
  synced or deleted. Force sync then downloads each of them again.

### Core: search

`Searcher` keeps `search(query)` as it is and gains:

```rust
pub fn search_in(&mut self, query: &str, current: Option<&str>, only: bool) -> Vec<SearchHit<'_>>;
```

`search(query)` is `search_in(query, None, false)`.

- Empty query with a current library: the hymns of that library by number.
- Empty query with no current library: every hymn by number, as today.
- A query with `only` and a current library: hits outside it are dropped.
- A query otherwise: every library. A hit in the current library gets
  `CURRENT_BONUS`, 2000 points. That is less than the 5000 points a
  substring match earns over a fuzzy one. So equal matches put the current
  library first, and a clearly better match elsewhere still leads.

### App: messages and state

A new message group `HymnalsMsg` in `msg/hymnals.rs`, state in
`state/hymnals.rs`, view in `view/hymnals.rs`. The Present files stay
about the size they are.

```rust
pub enum HymnalsMsg {
    /// The current library, by name.
    Pick(String),
    /// The scope switch. True limits search to the current library.
    Only(bool),
    Open,
    Close,
    Filter(String),
    Download(String),
    Remove(String),
    IndexLoaded(Result<Vec<HymnalInfo>, String>),
    /// The library of the hymnal that finished downloading.
    Downloaded(Result<Library, String>),
    /// What a first run installed. `None` when the catalog has no default
    /// for the app language.
    Seeded(Result<Option<Library>, String>),
}
```

`HymnalsState` holds `open`, `filter`, `index`, `busy` and `error`, the
same fields the Bible dialog uses. `Paths` gains `hymnals_dir`, next to
`bibles_dir`, so tests run on a temp folder.

- `Pick` saves `cfg.hymnal`, then runs the search again.
- `Only` saves `cfg.hymnal_only`, then runs the search again.
- `Open` shows the dialog and loads the index once.
- `Download` installs one hymnal. One download runs at a time.
- `Downloaded` adds the library to the config, saves it and reindexes. A
  library with the same code is replaced, never added twice. It becomes
  the current library when there was none.
- `Remove` deletes the hymnal, drops its library from the config, saves it
  and reindexes.
- The boot worker of a first run ends in `Seeded`. A library is added the
  same way. An error shows in the library status chip.
- `Open` also switches to the Present tab, since the dialog is drawn
  there.
- `present::run_search` calls `search_in` with `library::current` and
  `cfg.hymnal_only`.
- Opening a history entry of another library makes that library current
  first, so the entry is found with the switch on too.
- A sync that fails still installs the new index when the disk changed,
  then shows the error.

### App: the Present tab

A row above the search box holds three things.

- The picker. A pick list of the enabled libraries by name, downloaded
  hymnals first. It shows the current library.
- The scope switch, a two way control like the Reference and Text switch
  of the Bible tab. Its sides read "All hymnals" and "This hymnal". It is
  hidden while one library is enabled. A plain toggle shows no text to the
  test simulator, which is why it is a two way control.
- The Hymnals button. It opens the dialog.

With no library at all the result list shows one line that points to the
Hymnals button.

A result row shows the abbreviation of its library, or the name for a
folder, when the hits come from more than one library.

### App: the Hymnals dialog

Built like the Bibles dialog and drawn over the Present tab.

- A header with the title and a close button.
- A filter box. It matches name, abbreviation, language and code, with
  accents and case ignored.
- Rows grouped by language. A row shows the abbreviation, the name, the
  song count, the public domain chip when known, and a Download or Remove
  button.
- A line of text for an error or while the index loads.
- Escape or a click outside closes it.

Buttons and chips reuse the strings of the Bibles dialog where the words
are the same.

### App: Settings

The Library section keeps the force sync row and the folder table. It
gains one group that lists the downloaded hymnals by name and language,
with a button that switches to the Present tab and opens the dialog.

### Strings

Six new strings in English, Italian and Romanian: the dialog title
"Hymnals", the filter hint, the two sides of the scope switch, the song
count with a `{}` slot, and the line shown when no library exists. The
count in `i18n_test.rs` goes from 234 to 240.

## Tests

Core, catalog:

- The example index parses. Missing `default` and `public_domain` read as
  false and unknown.
- An entry whose code holds a slash or a dot is dropped.
- `language_code` and `default_for` give the right hymnal, and none for a
  language with no default.
- `index_url` and `zip_url` join the base with and without a trailing
  slash.

Core, libraries:

- An old config with `hymns_url` and a library without the new fields
  loads. `Core::load` then drops its built in entry.
- `add_user_library` gives a second folder of the same name a new name.
- `current` follows `cfg.hymnal`, then falls back to the first hymnal,
  then to the first folder, and skips a disabled library.

Core, refresh, against the local stub server the sync tests use:

- `install` downloads and unpacks one hymnal. `remove` deletes it.
- `sync_installed` reports `Downloaded` once and `Unchanged` after, and
  goes on after one hymnal fails.
- `first_run` installs the default for `ro`, installs nothing for `en`,
  and leaves no folder behind when the server cannot be reached.
- `remove` and `force_clean_installed` leave a user folder alone.
- `fetch_index` reads the index and uses the cached file when the ETag did
  not change.

Core, search:

- An empty query with a current library lists only that library.
- The query `150` with two libraries puts the current one first, either
  way round.
- An exact title in another library beats a fuzzy title in the current
  one.
- `only` drops hits outside the current library. With no current library
  it drops nothing.

Core, hymnal files:

- `hymnal_test.rs` runs over every folder of `assets/hymnals`.
- Every index entry has a folder and every folder an entry. The `songs`
  count equals the number of files. No language has two defaults.

App, with the simulator:

- The picker lists the libraries and `Pick` changes the result list.
- `Only` limits the hits and is saved in the config. The switch is hidden
  with one library.
- `Seeded` with a library adds it. With none it changes nothing. With an
  error it marks the status chip.
- `Open` shows the dialog. The filter narrows the rows.
- `Downloaded` adds the library, makes it current and reindexes.
- `Remove` drops the library and its hymns.
- A history entry of another library switches the current library.
- With no library the result list shows the hint.

Manual, by the owner. No agent launches the app.

- A first run in Romanian downloads the hymnal. A first run in English
  downloads none and shows the hint.
- A dry run of the release workflow uploads `hymnals.json` and
  `ro_ic.zip`.

## Risks

- If version 2.3.0 ships before this work, its installs read `hymns.zip`
  and get no hymn updates until they update the app.
- A library is identified by its name. Two libraries that an old config
  already holds under one name are treated as one in the picker.
- An older install loses its built in hymnal entry and downloads the
  hymnal again. Its saved history points at the old folder and may select
  nothing. The owner accepted this.
- The index is read from the latest release. A hymnal removed from the
  catalog stays on the disks that hold it and is no longer updated.
- The licenses of further hymnals are not settled. The flag only shows
  what the catalog says.

## Out of scope

- Any new hymnal content.
- Linking one hymn across languages.
- Two hymnals on one slide, as Bibles can do.
- A theme per hymnal.
- Editing the metadata of a user folder, such as its language.
- Moving the catalog to its own repo.
- Import of other song formats.
