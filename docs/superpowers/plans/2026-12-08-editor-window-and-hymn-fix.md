# Editor Window and Hymn Fix Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox syntax for tracking.

**Goal:** A right click on a hymn slide opens an editor in its own window. The operator fixes the text slide by slide and saves. The fix stays on this computer, wins over the hymnal after every sync, shows a mark and can be reset.

**Architecture:** The core gets a module `edits`. It stores one strict text song per fixed hymn in a new `edits` folder, checks every save by reading it back, and overlays the fixes on the indexed hymns after the index cache is written. The app gets one editor window with its own state, messages and view. `shortcuts::filter` learns the editor window id and drops its events, so no key typed there reaches the projector. Save and Reset run the existing reindex and swap the slides of a live hymn in place.

**Tech Stack:** Rust 1.88. Iced 0.14 with `text_editor`, `window::open` and `window::close_requests`. `iced_test` simulator tests.

**Spec:** `docs/superpowers/specs/2026-12-08-text-editor-design.md` parts 1 and 2. The look, the states and every string are in `docs/superpowers/specs/2026-12-08-issue-17-ux.md` section Editor window for a hymn. Where this plan and the UX spec differ on a look or a text the UX spec wins.

## Global Constraints

* No key or mouse event of the editor window becomes an app shortcut. B, Space, the arrows, the digits and Escape typed there never change the live state or the main window.
* The editor window opens at the position of the operator window plus 40 by 40. Never centered.
* Lumen never writes into a hymn file. A fix lives only under the `edits` folder of the app data.
* No sync, force sync or hymnal removal touches the `edits` folder.
* A save never changes how many slides a hymn has. A save that would is refused with a message.
* The index cache never holds fixed text. The overlay runs after the cache is written.
* `Hymn.path` stays the path of the source file.
* A fix file that does not parse is skipped with a log line and the hymn shows its hymnal text.
* The title of a hymn is not editable.
* Closing a window with unsaved text asks first. This holds for the editor window and for the main window.
* The editor has no undo. Cancel drops every change.
* New strings come in all three languages from the UX spec. Raise the count in `i18n_test.rs` by the number each task adds.
* Each new test must fail on the code of commit `ed26989` unless the step says it is a guard.
* Checks before each commit: `cargo test -p sda-core` and `cargo test -p sda-app` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. Reset after a reindex. Expected: the hymnal text is back. A cache that kept the fixed slides would break this. The test is in task 2.
2. A typed line that the song format reads as structure, such as `[Refren]`, `Refren:`, `x2` or `Title: x`. Expected: Save is refused with a message and nothing is written. The test is in task 1.
3. A hymnal update that changes the same hymn. Expected: the fix still wins. The test is in task 2.
4. A hymnal update that renames the file of a fixed hymn. Expected: the fix follows the hymn by number and title. The test is in task 2.
5. The fixed hymn is live with Original on. Expected: the projector keeps the pptx pages and nothing is swapped. The test is in task 6.
6. The operator closes the main window while the editor has changes. Expected: Lumen does not quit, the editor asks. The test is in task 4.
7. A text song with chords. Expected: either the chords survive a save or Edit is off for that hymn with a reason. The check is in task 1.
8. Two libraries hold a file with the same relative path. Expected: a fix of one never shows in the other. The test is in task 2.

---

### Task 1: The core writes and checks a fix

**Files:**
- Create: `crates/sda-core/src/edits.rs`
- Modify: `crates/sda-core/src/lib.rs` to export the module
- Modify: `crates/sda-core/src/library.rs` a new `edits_dir`
- Create: `crates/sda-core/tests/edits_test.rs`

**Interfaces:**
- Consumes: `songtxt::Song`, `songtxt::Section`, `songtxt::parse`, `songtxt::decode`, `songtxt::write`, `songtxt::extract`. `model::Hymn`, `Slide::plain_text`. `library::Library`. `store` for the temp file and rename.
- Produces in `sda_core::edits`:

```rust
/// The editable text of one hymn. One box per lyric slide.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// The song the boxes are cut from. Title, number and labels stay.
    pub song: Song,
    /// For each slide of `Hymn.slides` the box that edits it. `None` for
    /// a title slide the reader made.
    pub box_of: Vec<Option<usize>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditBox {
    pub label: Option<String>,
    pub text: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SaveError {
    #[error("slide {0} is empty")]
    Empty(usize),
    /// A typed line reads back as a label, a header or a repeat mark.
    #[error("slide {0} has a line the song format reads as a mark")]
    Structure(usize),
    #[error("{0}")]
    Io(String),
}

/// Folder name of a library under the edits folder.
pub fn key(lib: &Library) -> String
/// The fix file of `hymn`. `None` when the hymn is not under its library.
pub fn fix_path(edits: &Path, lib: &Library, hymn: &Path) -> Option<PathBuf>
/// The draft of `hymn`: from its fix when one exists, else from its source.
pub fn load(edits: &Path, lib: &Library, hymn: &Hymn) -> anyhow::Result<Draft>
pub fn boxes(draft: &Draft) -> Vec<EditBox>
/// Put the texts of the boxes into the draft. Drops empty lines.
pub fn apply(draft: &mut Draft, texts: &[String]) -> Result<(), SaveError>
/// Check by reading back, then write through a temp file and a rename.
pub fn save(edits: &Path, lib: &Library, hymn: &Hymn, draft: &Draft) -> Result<(), SaveError>
/// Delete the fix. True when one existed.
pub fn reset(edits: &Path, lib: &Library, hymn: &Path) -> std::io::Result<bool>
/// True when editing would lose something of the source, such as chords.
pub fn lossy(hymn: &Hymn) -> bool
```

  In `library.rs`: `pub fn edits_dir() -> Option<PathBuf>` beside `hymnals_dir`, under the data dir.
- Rules: `key` is the hymnal code for a library with a safe code. For a user folder it is `folder-` plus a stable hash of its path in hex. `fix_path` is `edits/<key>/<path of the hymn relative to lib.path>` with the extension `txt`. If the crate has no `thiserror` write the `Display` by hand.

- [ ] **Step 1: Write the failing tests in `edits_test.rs`**

```rust
fn lib(dir: &Path, code: Option<&str>) -> Library {
    Library {
        name: "L".into(),
        path: dir.to_string_lossy().into_owned(),
        enabled: true,
        code: code.map(str::to_string),
        ..Library::default()
    }
}

/// A library folder with one text song of two verses and a refrain.
fn song_lib() -> (tempfile::TempDir, Library, Hymn) {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("ro_x");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("150 Cerul.txt");
    std::fs::write(
        &file,
        "Title: Cerul\nNumber: 150\n\n[Strofa 1]\nCeurl spune\nSlava Ta\n\n[Refren]\nAleluia\n\n[Strofa 2]\nPamantul tot\n",
    )
    .unwrap();
    let l = lib(&dir, Some("ro_x"));
    let h = sda_core::index::refresh_index(&dir, "L", &[]).remove(0);
    (d, l, h)
}

#[test]
fn a_draft_has_one_box_per_lyric_slide_with_its_label() {
    let (d, l, h) = song_lib();
    let draft = edits::load(&d.path().join("edits"), &l, &h).unwrap();
    let b = edits::boxes(&draft);
    assert_eq!(b.len(), 3);
    assert_eq!(b[0], EditBox { label: Some("Strofa 1".into()), text: "Ceurl spune\nSlava Ta".into() });
    assert_eq!(b[1].label.as_deref(), Some("Refren"));
    assert_eq!(draft.box_of, [None, Some(0), Some(1), Some(2)], "slide 0 is the title slide");
}

#[test]
fn a_saved_fix_reads_back_with_the_same_slides_and_the_new_text() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h).unwrap();
    let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    texts[0] = "Cerul spune\n\nSlava Ta\n".into();
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    let fix = edits::fix_path(&edits, &l, &h.path).unwrap();
    assert_eq!(fix, edits.join("ro_x").join("150 Cerul.txt"));
    let back = songtxt::extract(&fix).unwrap();
    assert_eq!(back.slides.len(), h.slides.len());
    assert_eq!(back.slides[1].plain_text(), "Cerul spune\nSlava Ta", "the empty line is dropped");
    assert_eq!(back.slides[1].label.as_deref(), Some("Strofa 1"));
    let again = edits::load(&edits, &l, &h).unwrap();
    assert_eq!(edits::boxes(&again)[0].text, "Cerul spune\nSlava Ta");
}

#[test]
fn a_save_never_touches_the_source_file() {
    let (d, l, h) = song_lib();
    let before = std::fs::read(&h.path).unwrap();
    let edits = d.path().join("edits");
    let mut draft = edits::load(&edits, &l, &h).unwrap();
    edits::apply(&mut draft, &["a".into(), "b".into(), "c".into()]).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    assert_eq!(std::fs::read(&h.path).unwrap(), before);
}

#[test]
fn an_empty_box_is_refused() {
    let (d, l, h) = song_lib();
    let mut draft = edits::load(&d.path().join("edits"), &l, &h).unwrap();
    let err = edits::apply(&mut draft, &["a".into(), " \n ".into(), "c".into()]).unwrap_err();
    assert_eq!(err, SaveError::Empty(2));
}

#[test]
fn a_line_that_reads_as_structure_is_refused_and_nothing_is_written() {
    for bad in ["[Refren]", "Refren:", "x2", "Title: x", "Number: 3"] {
        let (d, l, h) = song_lib();
        let edits = d.path().join("edits");
        let mut draft = edits::load(&edits, &l, &h).unwrap();
        edits::apply(&mut draft, &[format!("Cerul\n{bad}"), "b".into(), "c".into()]).unwrap();
        let err = edits::save(&edits, &l, &h, &draft).unwrap_err();
        assert_eq!(err, SaveError::Structure(1), "{bad}");
        assert!(!edits.exists() || edits::fix_path(&edits, &l, &h.path).is_none_or(|p| !p.exists()), "{bad}");
    }
}

#[test]
fn a_pptx_hymn_saves_as_a_text_song_with_the_same_slide_count() {
    for name in ["001.pptx", "150.pptx", "356.pptx", "664b.pptx"] {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("lib");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(fixture(name), dir.join(name)).unwrap();
        let l = lib(&dir, None);
        let h = sda_core::index::refresh_index(&dir, "L", &[]).remove(0);
        let edits = d.path().join("edits");
        let draft = edits::load(&edits, &l, &h).unwrap();
        edits::save(&edits, &l, &h, &draft).unwrap();
        let fix = edits::fix_path(&edits, &l, &h.path).unwrap();
        assert!(fix.starts_with(edits.join(edits::key(&l))), "{name}");
        assert_eq!(fix.extension().unwrap(), "txt", "{name}");
        let back = songtxt::extract(&fix).unwrap();
        assert_eq!(back.slides.len(), h.slides.len(), "{name}");
        for (a, b) in back.slides.iter().zip(&h.slides) {
            assert_eq!(a.plain_text(), b.plain_text(), "{name}");
        }
    }
}

#[test]
fn the_key_of_a_user_folder_is_stable_and_differs_per_folder() {
    let a = lib(Path::new("/x/a"), None);
    let b = lib(Path::new("/x/b"), None);
    assert_eq!(edits::key(&a), edits::key(&a));
    assert_ne!(edits::key(&a), edits::key(&b));
    assert!(edits::key(&a).starts_with("folder-"));
    assert_eq!(edits::key(&lib(Path::new("/h/ro_x"), Some("ro_x"))), "ro_x");
}

#[test]
fn reset_deletes_the_fix_and_says_if_there_was_one() {
    let (d, l, h) = song_lib();
    let edits = d.path().join("edits");
    assert!(!edits::reset(&edits, &l, &h.path).unwrap());
    let draft = edits::load(&edits, &l, &h).unwrap();
    edits::save(&edits, &l, &h, &draft).unwrap();
    assert!(edits::reset(&edits, &l, &h.path).unwrap());
    assert!(!edits::fix_path(&edits, &l, &h.path).unwrap().exists());
}
```

`fixture` gives a path under `tests/fixtures`. If `refresh_index` has another signature use the call the other tests of the crate use to index one folder.

The pptx test is the hard one. A pptx slide may hold lines that the song format reads as structure, or a first slide that repeats the title. If a fixture cannot round trip, make `save` refuse it with `SaveError::Structure` and assert that for that fixture in place of the count. Do not weaken the read back check.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test edits_test`
Expected: no compile until the module exists.

- [ ] **Step 3: Write `edits.rs`**

`load` reads the fix when it exists, else the source. A text source is parsed with `songtxt::parse` so headers and labels stay. A pptx source becomes one `Song` with the title and number of the hymn and one section whose slides are the lines of `plain_text` of each slide. `box_of` follows the rule of `songtxt::extract`: slide 0 is the title slide and a first lyric slide that only repeats the title is skipped. `save` writes the text to a string, runs `songtxt::parse` and the slide rule of `extract` over it, and compares the count and every line with the draft before it writes the file.

- [ ] **Step 4: Check chords and write `lossy`**

Read how `songtxt::parse` handles chord lines. Write a test with a text song that has chords: load, save with no change, compare the fix with the source. If the chords are gone make `lossy` true for such a hymn. If they stay make `lossy` always false and say so in its doc comment.

- [ ] **Step 5: Run and see them pass. Commit.**

```bash
git add crates/sda-core
git commit -m "feat(core): store and check a local fix of a hymn text"
```

### Task 2: The fixes reach the index

**Files:**
- Modify: `crates/sda-core/src/edits.rs`
- Modify: `crates/sda-core/src/search.rs` the `Searcher` struct
- Modify: `crates/sda-app/src/workers.rs:29` `searcher` and its callers
- Modify: `crates/sda-app/src/state/core.rs` `Paths` and `Core::load`
- Test: `crates/sda-core/tests/edits_test.rs`
- Test: `crates/sda-core/tests/refresh_test.rs`

**Interfaces:**
- Consumes: task 1. `refresh::index_with_cache(cfg, force, cache) -> Vec<Hymn>`.
- Produces:
  `pub fn overlay(hymns: &mut [Hymn], libraries: &[Library], edits: &Path) -> HashSet<PathBuf>` in `sda_core::edits`. It replaces `slides` of every hymn that has a fix and gives the source paths of those hymns.
  `pub fn is_edited(&self, path: &Path) -> bool` on `Searcher` plus `pub fn with_edited(self, edited: HashSet<PathBuf>) -> Self`.
  `pub edits_dir: PathBuf` on `Paths`.
  `workers::searcher(hymns: Vec<Hymn>, libraries: &[Library], edits: &Path) -> Handoff<Searcher>` runs `overlay` and then builds the searcher. Every worker that builds a searcher goes through it.
- Rules: a fix is matched by its relative path inside the folder of its library key. A fix with no hymn at that path links to the one hymn of the same library with the same number and title as the headers of the fix. With none or several it is left alone. A fix that fails to parse or whose slide count differs from the hymn is skipped with `log::warn`.

- [ ] **Step 1: Write the failing tests**

```rust
/// Index `l` the way the app does and overlay the fixes.
fn indexed(l: &Library, edits: &Path, cache: &Path) -> (Vec<Hymn>, HashSet<PathBuf>) {
    let cfg = Config { libraries: vec![l.clone()], ..Config::default() };
    let mut hymns = refresh::index_with_cache(&cfg, false, Some(cache));
    let edited = edits::overlay(&mut hymns, &cfg.libraries, edits);
    (hymns, edited)
}

fn fix_first_box(edits_dir: &Path, l: &Library, h: &Hymn, text: &str) {
    let mut draft = edits::load(edits_dir, l, h).unwrap();
    let mut texts: Vec<String> = edits::boxes(&draft).into_iter().map(|b| b.text).collect();
    texts[0] = text.into();
    edits::apply(&mut draft, &texts).unwrap();
    edits::save(edits_dir, l, h, &draft).unwrap();
}

#[test]
fn a_fix_replaces_the_slides_and_keeps_the_source_path() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert_eq!(hymns[0].path, h.path);
    assert_eq!(hymns[0].slides.len(), h.slides.len());
    assert!(edited.contains(&h.path));
}

#[test]
fn reset_after_a_reindex_brings_the_hymnal_text_back() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let _ = indexed(&l, &edits_dir, &cache);
    edits::reset(&edits_dir, &l, &h.path).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Ceurl spune\nSlava Ta");
    assert!(edited.is_empty());
}

#[test]
fn a_fix_still_wins_after_the_hymnal_file_changes() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let src = std::fs::read_to_string(&h.path).unwrap().replace("Aleluia", "Aleluia, amin");
    std::fs::write(&h.path, src).unwrap();
    let (hymns, _) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert_eq!(hymns[0].slides[2].plain_text(), "Aleluia", "the fix holds the whole song");
}

#[test]
fn a_fix_follows_a_renamed_file_by_number_and_title() {
    let (d, l, h) = song_lib();
    let (edits_dir, cache) = (d.path().join("edits"), d.path().join("index.bin"));
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let moved = h.path.with_file_name("150 Cerul, pamantul.txt");
    std::fs::rename(&h.path, &moved).unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &cache);
    assert_eq!(hymns[0].path, moved);
    assert_eq!(hymns[0].slides[1].plain_text(), "Cerul spune");
    assert!(edited.contains(&moved));
}

#[test]
fn a_fix_of_one_library_never_shows_in_another() {
    let (d, l, h) = song_lib();
    let other = d.path().join("ro_y");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(&h.path, other.join("150 Cerul.txt")).unwrap();
    let l2 = Library { name: "M".into(), ..lib(&other, Some("ro_y")) };
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let cfg = Config { libraries: vec![l.clone(), l2], ..Config::default() };
    let mut hymns = refresh::index_with_cache(&cfg, false, None);
    let edited = edits::overlay(&mut hymns, &cfg.libraries, &edits_dir);
    let m = hymns.iter().find(|x| x.library == "M").unwrap();
    assert_eq!(m.slides[1].plain_text(), "Ceurl spune\nSlava Ta");
    assert_eq!(edited.len(), 1);
}

#[test]
fn a_broken_fix_is_skipped_and_the_hymn_keeps_its_text() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    let fix = edits::fix_path(&edits_dir, &l, &h.path).unwrap();
    std::fs::create_dir_all(fix.parent().unwrap()).unwrap();
    std::fs::write(&fix, "Title: Cerul\n\nonly one slide\n").unwrap();
    let (hymns, edited) = indexed(&l, &edits_dir, &d.path().join("index.bin"));
    assert_eq!(hymns[0].slides.len(), h.slides.len());
    assert!(edited.is_empty());
}

#[test]
fn search_finds_the_fixed_word_and_not_the_typo() {
    let (d, l, h) = song_lib();
    let edits_dir = d.path().join("edits");
    fix_first_box(&edits_dir, &l, &h, "Cerul spune");
    let (hymns, edited) = indexed(&l, &edits_dir, &d.path().join("index.bin"));
    let mut s = Searcher::new(hymns).with_edited(edited);
    assert!(s.is_edited(&h.path));
    assert_eq!(s.search("cerul spune").len(), 1);
}
```

In `refresh_test.rs` add next to the tests that protect user folders: after `force_clean_installed` and after `remove` of a hymnal, a file under a sibling `edits` folder still exists.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test edits_test --test refresh_test`
Expected: no compile until `overlay` and `with_edited` exist.

- [ ] **Step 3: Write `overlay`, `Searcher::with_edited` and `is_edited`**

`overlay` never runs inside `index_with_cache`. That function writes the cache from its entries, and fixed slides in the cache would survive a Reset.

- [ ] **Step 4: Wire the app**

`Paths.edits_dir` comes from `library::edits_dir`. `workers::searcher` takes the libraries and the edits folder and every caller passes `core.cfg.libraries` and `core.paths.edits_dir`.

- [ ] **Step 5: Run and see them pass. Commit.**

Run: `cargo test --workspace`

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(core): overlay hymn fixes on the index"
```

### Task 3: The editor window opens and stays out of the way

**Files:**
- Create: `crates/sda-app/src/state/editor.rs`
- Create: `crates/sda-app/src/msg/editor.rs`
- Create: `crates/sda-app/src/view/editor.rs`
- Modify: `crates/sda-app/src/msg.rs` a new variant `Msg::Editor(EditorMsg)`
- Modify: `crates/sda-app/src/app.rs` the `App` struct, `title` at line 259, `view` at line 267, `subscription` at line 286
- Modify: `crates/sda-app/src/shortcuts.rs:254` `filter`
- Create: `crates/sda-app/tests/editor_test.rs`

**Interfaces:**
- Produces in `msg/editor.rs`:

```rust
#[derive(Debug, Clone)]
pub enum EditorMsg {
    /// Open the editor for the hymn at `path`, scrolled to `slide`.
    OpenHymn(PathBuf, usize),
    /// A text box changed.
    Edit(usize, text_editor::Action),
    /// A letter button.
    Letter(char),
    Save,
    Saved(Result<(), String>),
    Cancel,
    /// The window asked to close: its close button or the close key.
    CloseAsked,
    /// The answer to a question in the footer.
    Keep,
    Discard,
    SaveAndClose,
    ResetAsk,
    Reset,
    ResetDone(Result<(), String>),
    /// Tab and Shift Tab.
    Focus(bool),
}
```

- Produces in `state/editor.rs`:

```rust
pub enum Ask {
    /// Close the editor without saving?
    Close,
    /// Quit Lumen without saving?
    Quit,
    Reset,
}

pub struct EditorState {
    pub window: window::Id,
    pub hymn: PathBuf,
    pub draft: Draft,
    pub boxes: Vec<text_editor::Content>,
    /// The text of each box when the editor loaded it.
    pub clean: Vec<String>,
    /// The box that had the focus last.
    pub focus: usize,
    pub saving: bool,
    pub error: Option<String>,
    pub ask: Option<Ask>,
    /// "Save or cancel the open edit first." until this instant.
    pub busy_until: Option<Instant>,
}

pub fn dirty(e: &EditorState) -> bool
pub fn update(app: &mut App, msg: EditorMsg) -> Task<Msg>
/// The operator window was asked to close. True when the editor took the
/// question and the app must not quit.
pub fn holds_quit(app: &mut App) -> bool
```

  `App` gains `pub editor: Option<EditorState>`.
  `shortcuts::filter(event, status, id, tab, editor: Option<window::Id>) -> Option<Msg>`. With `id == editor` it gives only editor messages: the save key, Escape as `Cancel`, the close key as `CloseAsked`, Tab and Shift Tab as `Focus`. Everything else of that window gives `None`.
- Window settings: 640 by 720, at least 520 by 480, `Position::Specific` at the operator window position plus 40 by 40, `exit_on_close_request: false`. With no known operator position use `Position::Default`. Never `Centered`.

- [ ] **Step 1: Write the failing tests in `editor_test.rs`**

```rust
fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

/// An app with the text hymn fixture selected. Reuse `text_app` of
/// `present_test.rs`.
fn opened() -> (tempfile::TempDir, App) {
    let (d, mut app) = text_app();
    let path = selected_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(path, 1)));
    (d, app)
}

fn key(k: keyboard::Key, m: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: m,
        text: None,
        repeat: false,
    })
}

#[test]
fn no_key_of_the_editor_window_becomes_an_app_shortcut() {
    let editor = window::Id::unique();
    let none = keyboard::Modifiers::default();
    for k in [
        keyboard::Key::Character("b".into()),
        keyboard::Key::Named(Named::Space),
        keyboard::Key::Named(Named::ArrowRight),
        keyboard::Key::Named(Named::ArrowLeft),
        keyboard::Key::Character("3".into()),
        keyboard::Key::Named(Named::Enter),
        keyboard::Key::Named(Named::Delete),
    ] {
        for tab in [Tab::Program, Tab::Hymns, Tab::Bible] {
            let got = shortcuts::filter(key(k.clone(), none), event::Status::Ignored, editor, tab, Some(editor));
            assert!(got.is_none(), "{k:?} on {tab:?} gave {got:?}");
        }
    }
    let cmd = keyboard::Modifiers::COMMAND;
    for k in ["o", ".", "z", "k", "1"] {
        let got = shortcuts::filter(key(keyboard::Key::Character(k.into()), cmd), event::Status::Ignored, editor, Tab::Program, Some(editor));
        assert!(got.is_none(), "Cmd {k} gave {got:?}");
    }
}

#[test]
fn escape_in_the_editor_cancels_the_editor_and_not_the_main_window() {
    let editor = window::Id::unique();
    let got = shortcuts::filter(
        key(keyboard::Key::Named(Named::Escape), keyboard::Modifiers::default()),
        event::Status::Ignored, editor, Tab::Hymns, Some(editor),
    );
    assert!(matches!(got, Some(Msg::Editor(EditorMsg::Cancel))));
}

#[test]
fn the_same_keys_still_work_in_the_operator_window() {
    let (editor, operator) = (window::Id::unique(), window::Id::unique());
    let got = shortcuts::filter(
        key(keyboard::Key::Character("b".into()), keyboard::Modifiers::default()),
        event::Status::Ignored, operator, Tab::Hymns, Some(editor),
    );
    assert!(matches!(got, Some(Msg::LiveBlank)));
}

#[test]
fn opening_the_editor_makes_one_window_with_the_boxes_of_the_hymn() {
    let (_d, app) = opened();
    let e = app.editor.as_ref().unwrap();
    assert_ne!(e.window, app.operator);
    assert_eq!(e.boxes.len(), edits::boxes(&e.draft).len());
    assert!(!editor::dirty(e));
    assert_eq!(e.focus, 0, "slide 1 is the first lyric slide and so box 0");
    let title = app.title(e.window);
    assert!(title.contains(&app.core.strings.editor_hymn_title));
}

#[test]
fn a_second_open_while_clean_loads_the_other_hymn_in_the_same_window() {
    let (_d, mut app) = opened();
    let w = app.editor.as_ref().unwrap().window;
    let other = another_hymn_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(other.clone(), 0)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!((e.window, e.hymn.clone()), (w, other));
}

#[test]
fn a_second_open_while_changed_loads_nothing_and_says_so() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let first = app.editor.as_ref().unwrap().hymn.clone();
    let _ = app.update(ed(EditorMsg::OpenHymn(another_hymn_path(&app), 0)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.hymn, first);
    assert!(e.busy_until.is_some());
}
```

`type_in_box` sends `EditorMsg::Edit(i, text_editor::Action::Edit(text_editor::Edit::Insert(c)))` for each char. `another_hymn_path` gives the path of a second indexed hymn.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test editor_test`
Expected: no compile until the module and the new `filter` parameter exist.

- [ ] **Step 3: Add the strings of the UX spec section Editor window for a hymn and raise the count**

- [ ] **Step 4: Write the state, `OpenHymn` and the window**

`OpenHymn` finds the hymn in the searcher and its library in the config, loads the draft with `edits::load` and makes one `text_editor::Content` per box. With no editor it opens the window. With a clean editor it loads into the same window and brings it to the front with `window::gain_focus`. With a dirty one it only sets `busy_until` and brings it to the front. A hymn with `edits::lossy` opens nothing and shows the reason as a toast chip.

- [ ] **Step 5: Route the window and wall off its events**

`App::view` and `App::title` route the editor id. In `App::subscription` the editor id rides along with the tab through `with` and reaches `filter`.

- [ ] **Step 6: Run and see them pass. Commit.**

```bash
git add crates/sda-core crates/sda-app
git commit -m "feat(editor): an editor window whose keys never reach the projector"
```

### Task 4: Closing never loses text

**Files:**
- Modify: `crates/sda-app/src/state/editor.rs`
- Modify: `crates/sda-app/src/app.rs` `boot` at line 164, `subscription` at line 294 and the arm `Msg::ProjectorClosed` at line 506
- Test: `crates/sda-app/tests/editor_test.rs`

**Interfaces:**
- Consumes: `dirty`, `Ask`, `holds_quit` from task 3. `window::close_requests`, `window::close`.
- Produces: a new message `Msg::CloseRequested(window::Id)`. The operator window is opened with `exit_on_close_request: false`.
- Rules: a close request of the operator window quits as today when `holds_quit` is false: release the media, close every window, exit. A close request of the editor window is `EditorMsg::CloseAsked`. A projector window keeps today's close path.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn closing_a_clean_editor_closes_it() {
    let (_d, mut app) = opened();
    let _ = app.update(ed(EditorMsg::CloseAsked));
    assert!(app.editor.is_none());
}

#[test]
fn closing_a_changed_editor_asks_and_keep_goes_back() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    for msg in [EditorMsg::CloseAsked, EditorMsg::Cancel] {
        let _ = app.update(ed(msg));
        assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Close)));
        let _ = app.update(ed(EditorMsg::Keep));
        let e = app.editor.as_ref().unwrap();
        assert!(e.ask.is_none() && editor::dirty(e));
    }
}

#[test]
fn discard_closes_the_editor_and_writes_nothing() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    let _ = app.update(ed(EditorMsg::Discard));
    assert!(app.editor.is_none());
    assert!(!app.core.paths.edits_dir.exists() || std::fs::read_dir(&app.core.paths.edits_dir).unwrap().next().is_none());
}

#[test]
fn closing_the_main_window_with_a_changed_editor_does_not_quit() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    assert!(editor::holds_quit(&mut app));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Quit)));
    let _ = app.update(ed(EditorMsg::Keep));
    assert!(app.editor.as_ref().unwrap().ask.is_none());
}

#[test]
fn closing_the_main_window_with_a_clean_editor_or_none_quits_as_today() {
    let (_d, mut app) = opened();
    assert!(!editor::holds_quit(&mut app));
    let mut app = App::for_test();
    assert!(!editor::holds_quit(&mut app));
}
```

No test sends `Msg::CloseRequested` for the operator window with nothing to hold it. That path ends in `iced::exit`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test editor_test -- closing discard`
Expected: FAIL.

- [ ] **Step 3: Write the close handling**

`CloseAsked` and `Cancel` close a clean editor and set `Ask::Close` on a dirty one. `Keep` clears the question. `Discard` closes the editor and after `Ask::Quit` it also quits the app. `SaveAndClose` saves and closes only after the save worked. After `Ask::Quit` it then quits.

- [ ] **Step 4: Run and see them pass**

Run: `cargo test -p sda-app`
Expected: PASS. Every projector test still passes.

- [ ] **Step 5: Check the quit by hand**

Run `cargo run -p sda-app`. Check each: the close button of the main window quits and leaves no projector window behind. Cmd Q quits. The close button with a changed editor brings the editor to the front with the question, Keep editing cancels the quit, Discard quits. Closing a projector window from the system still only forgets that window. Note in the pull request that Windows and Linux were not checked if they were not.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-app
git commit -m "feat(editor): closing a window with unsaved text asks first"
```

### Task 5: The editor view with boxes and letters

**Files:**
- Modify: `crates/sda-app/src/view/editor.rs`
- Modify: `crates/sda-app/src/state/editor.rs`
- Test: `crates/sda-app/tests/editor_test.rs`

**Interfaces:**
- Consumes: `EditorState`, the strings of task 3. `ui_theme` styles named in the UX spec. `Library.code` for the language.
- Produces: `pub fn letters(lang: &str) -> &'static [char]` in `state/editor.rs`. `pub fn language(app: &App, e: &EditorState) -> String`: the part of the hymnal code before `_`, else the code of the app language. `pub fn view_editor(&self) -> Element<'_, Msg>` on `App` for tests, like `view_operator`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_letters_follow_the_language_of_the_hymnal() {
    assert_eq!(editor::letters("ro"), ['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț', '’']);
    assert_eq!(editor::letters("it"), ['à', 'è', 'é', 'ì', 'ò', 'ù', 'À', 'È', 'É', 'Ì', 'Ò', 'Ù']);
    assert!(editor::letters("en").is_empty());
    assert!(editor::letters("xx").is_empty());
}

#[test]
fn the_romanian_row_uses_the_comma_forms() {
    let row = editor::letters("ro");
    assert!(row.contains(&'\u{0219}') && row.contains(&'\u{021B}'));
    assert!(!row.contains(&'\u{015F}') && !row.contains(&'\u{0163}'), "no cedilla forms");
}

#[test]
fn a_letter_goes_into_the_box_that_had_the_focus_last() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 1, "a");
    let _ = app.update(ed(EditorMsg::Letter('ș')));
    let e = app.editor.as_ref().unwrap();
    assert!(e.boxes[1].text().starts_with("aș"));
    assert_eq!(e.boxes[0].text().trim_end(), e.clean[0]);
    assert_eq!(e.focus, 1);
}

#[test]
fn the_editor_shows_one_box_per_slide_with_captions_and_the_changed_mark() {
    let (_d, mut app) = opened();
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_hymn_title.as_str()).is_ok());
    assert!(ui.find(s.editor_unsaved.as_str()).is_err());
    type_in_box(&mut app, 0, "x");
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_unsaved.as_str()).is_ok());
    assert!(ui.find(s.editor_changed.as_str()).is_ok());
}

#[test]
fn an_empty_box_turns_save_off_and_says_why() {
    let (_d, mut app) = opened();
    clear_box(&mut app, 0);
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_empty_slide.as_str()).is_ok());
    let _ = ui.click(s.save.as_str());
    assert!(ui.into_messages().all(|m| !matches!(m, Msg::Editor(EditorMsg::Save))));
}

#[test]
fn tab_moves_to_the_next_box_and_never_types() {
    let (_d, mut app) = opened();
    let _ = app.update(ed(EditorMsg::Focus(true)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.focus, 1);
    assert!(!editor::dirty(e));
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test editor_test -- letters letter box tab`
Expected: FAIL.

- [ ] **Step 3: Build the view and the letter and focus handling**

Follow the UX spec section Editor window for a hymn: the header, the notes, the letters row, the list of boxes with captions, the footer with every state of its states table. `Edit` applies the action to its box and sets `focus`. `Letter` performs `Edit::Insert` on the box of `focus` and gives the focus back to that box.

- [ ] **Step 4: Spike the focus**

Run the app, click a letter and type on. Expected: the cursor stays where it was and the next key lands after the letter. If Iced drops the focus on the button press, give it back with a focus operation on the id of the box. Write what was needed in the doc comment of `Letter`.

- [ ] **Step 5: Run and see them pass. Commit.**

```bash
git add crates/sda-app
git commit -m "feat(editor): slide boxes and the letters row"
```

### Task 6: Save, Reset, the mark and the live swap

**Files:**
- Modify: `crates/sda-app/src/state/editor.rs`
- Modify: `crates/sda-app/src/workers.rs` new `editor_save` and `editor_reset`
- Modify: `crates/sda-app/src/state/present.rs` a new `refresh_live`
- Modify: `crates/sda-app/src/app.rs` `install_searcher` at line 314
- Modify: `crates/sda-app/src/view/present.rs` `hymn_row` at line 148, `thumbs` at line 289, `actions` at line 348 and the Preview head
- Modify: `crates/sda-app/src/view/shell.rs` the chip row near line 200
- Test: `crates/sda-app/tests/editor_test.rs`

**Interfaces:**
- Consumes: `edits::apply`, `edits::save`, `edits::reset`, `Searcher::is_edited`, `workers::reindex(core: &mut Core) -> Task<Msg>`, `LiveState::replace_slides`, `present::asis_paths`.
- Produces:
  `workers::editor_save(edits: PathBuf, lib: Library, hymn: Hymn, draft: Draft) -> Task<Msg>` ends in `EditorMsg::Saved`. `workers::editor_reset(...)` ends in `EditorMsg::ResetDone`.
  `pub fn refresh_live(app: &mut App)` in `state/present.rs`. When the live source is `Source::Hymn(path)` and the live slides are styled slides, it replaces them with the slides of that hymn in the searcher at the same index. It does nothing when the live slides are bitmaps of Original or when the count differs.
  `Msg::EditHymn(usize)`: the right click on thumbnail `i` and the Edit button. It sends `EditorMsg::OpenHymn` for the selected hymn.

- [ ] **Step 1: Write the failing tests**

```rust
/// Save the open editor the way the worker would and land its result.
fn save_now(app: &mut App) {
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.as_ref().unwrap().saving);
    run_editor_save(app);
    reindex_now(app);
}

#[test]
fn save_writes_the_fix_closes_the_editor_and_marks_the_hymn() {
    let (_d, mut app) = opened();
    let path = app.editor.as_ref().unwrap().hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert!(app.editor.is_none());
    let s = app.core.searcher.as_ref().unwrap();
    assert!(s.is_edited(&path));
    let idx = app.present.hits[app.present.selected.unwrap()];
    assert!(s.entry(idx).unwrap().slides[1].plain_text().starts_with("Zz "));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.edited_tag.as_str()).is_ok());
}

#[test]
fn a_fix_of_the_live_hymn_shows_at_once_on_the_same_slide_with_no_transition() {
    let (_d, mut app) = opened();
    let _ = app.update(Msg::GoLiveAt(1));
    app.live.started = None;
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert_eq!(app.live.present.index, 1);
    assert!(app.live.started.is_none());
    match app.live.present.current() {
        Some(SlideContent::Styled(s)) => assert!(s.plain_text().starts_with("Zz ")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_fix_of_a_live_hymn_point_shows_at_once_too() {
    // The same through a hymn point of the program, with the helpers of
    // program_hymn_test.rs. Assert the live slide text and that
    // live.present.point is still the item id.
}

#[test]
fn a_live_hymn_shown_as_original_pages_is_not_swapped() {
    let (_d, mut app) = opened();
    let _ = app.update(Msg::GoLive);
    let pages = vec![SlideContent::Bitmap("/c/1.png".into()), SlideContent::Bitmap("/c/2.png".into())];
    app.live.replace_slides(pages.clone(), 0);
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert_eq!(app.live.present.slides, pages);
}

#[test]
fn a_failed_save_keeps_the_text_and_shows_the_error() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(ed(EditorMsg::Saved(Err("disk full".into()))));
    let e = app.editor.as_ref().unwrap();
    assert!(!e.saving && editor::dirty(e));
    assert!(e.error.as_deref().unwrap().contains("disk full"));
    type_in_box(&mut app, 0, "y");
    assert!(app.editor.as_ref().unwrap().error.is_none(), "the error goes with the next edit");
}

#[test]
fn a_line_the_song_format_reads_as_a_mark_is_refused_with_a_message() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "[Refren]\n");
    let _ = app.update(ed(EditorMsg::Save));
    run_editor_save(&mut app);
    let e = app.editor.as_ref().unwrap();
    assert!(e.error.is_some());
    assert!(!app.core.searcher.as_ref().unwrap().is_edited(&e.hymn));
}

#[test]
fn reset_asks_then_brings_the_hymnal_text_back() {
    let (_d, mut app) = opened();
    let path = app.editor.as_ref().unwrap().hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    let _ = app.update(ed(EditorMsg::OpenHymn(path.clone(), 1)));
    let _ = app.update(ed(EditorMsg::ResetAsk));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Reset)));
    let _ = app.update(ed(EditorMsg::Reset));
    run_editor_reset(&mut app);
    reindex_now(&mut app);
    assert!(app.editor.is_none());
    assert!(!app.core.searcher.as_ref().unwrap().is_edited(&path));
}

#[test]
fn reset_is_off_for_a_hymn_with_no_fix() {
    let (_d, app) = opened();
    let mut ui = Simulator::new(app.view_editor());
    let _ = ui.click(app.core.strings.reset.as_str());
    assert!(ui.into_messages().all(|m| !matches!(m, Msg::Editor(EditorMsg::ResetAsk))));
}

#[test]
fn a_right_click_on_a_thumbnail_and_the_edit_button_open_the_editor() {
    let (_d, mut app) = text_app();
    let _ = app.update(Msg::EditHymn(2));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.hymn, selected_path(&app));
    assert_eq!(e.focus, 1, "thumbnail 2 is the second lyric slide");
    let mut app2 = text_app().1;
    let mut ui = Simulator::new(app2.view_operator());
    ui.click(app2.core.strings.edit.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Msg::EditHymn(_))));
    let _ = &mut app2;
}

#[test]
fn a_right_click_never_moves_the_projector() {
    let (_d, mut app) = text_app();
    let _ = app.update(Msg::GoLive);
    let before = app.live.present.clone();
    let _ = app.update(Msg::EditHymn(2));
    assert_eq!(app.live.present, before);
}
```

`run_editor_save` and `run_editor_reset` call the same core functions the workers call and send `Saved` or `ResetDone`. `reindex_now` builds the searcher through `workers::searcher` and sends `Msg::Reindexed` the way the existing reindex tests of `present_test.rs` do. The simulator has no right click, so the tests send `Msg::EditHymn`.

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-app --test editor_test`
Expected: FAIL.

- [ ] **Step 3: Write Save and Reset**

`Save` runs `edits::apply` at once. An error shows in the footer. Otherwise it sets `saving` and starts `workers::editor_save`. `Saved(Ok)` closes the editor, shows the chip and starts `workers::reindex`. `Saved(Err)` keeps everything and sets `error`. `Reset` works the same through `editor_reset`.

- [ ] **Step 4: Swap the live slides**

`install_searcher` calls `present::refresh_live(self)` after `program::refresh_hymns(self)`. For a hymn point of the program `refresh_hymns` already swaps the slides of the live item. Check that it does and add the swap there if it does not.

- [ ] **Step 5: Draw the mark, the Edit button and the right click**

Follow the UX spec: the pencil after the title in `hymn_row`, the Edited tag in the Preview head, the Edit button in `actions`, `mouse_area` with `on_right_press` around each thumbnail tile. The chip in the top bar uses `success_chip` and shows for `ADDED_TOAST_SECS`.

- [ ] **Step 6: Run and see them pass. Commit.**

```bash
git add crates/sda-app
git commit -m "feat(editor): save and reset a hymn fix with a live swap"
```

### Task 7: Check with the real hymnals and update the docs

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CHANGELOG.md`
- Modify: `README.md`

- [ ] **Step 1: Check by hand with the hymnals on this Mac**

The hymnals are in `/Users/abelor/Library/Application Support/org.hymnal.HymnFinder/hymnals`. Run `cargo run -p sda-app` with the projector on a second display. Do each row and write the result in the pull request:

1. Right click on a slide of a Romanian hymn. Expected: the editor opens on the operator display, scrolled to that slide, with the Romanian letters row.
2. Type B, Space, the arrows and digits in a box and outside every box. Expected: the projector does not change.
3. Fix a word with a letter button and save. Expected: the editor closes, the chip shows, the pencil and the Edited tag show, search finds the fixed word.
4. Fix the hymn that is live. Expected: the projector shows the fix on the same slide with no transition.
5. Settings, force sync. Expected: the fix is still there.
6. Reset. Expected: the hymnal text is back and the marks are gone.
7. Edit a pptx hymn of a user folder. Expected: the note about plain text shows, the save works, the pptx file is unchanged on disk, Original still shows the pages.
8. Close the editor and the main window with changes. Expected: each asks first.
9. Quit and start again. Expected: the fix is applied at start.
10. Look into the `edits` folder. Expected: one text file per fixed hymn under the hymnal code.

- [ ] **Step 2: Update the docs**

In `CLAUDE.md`: `edits` in the module list of the core, the editor files in the module tree, a paragraph on the fix storage, the overlay after the cache, `workers::searcher`, the key wall in `shortcuts::filter`, the close handling of the operator window and `editor_test.rs`. In `README.md` a short part on fixing a hymn text. In `CHANGELOG.md` the change under the unreleased section.

- [ ] **Step 3: Run the full checks and commit**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS and no warnings.

```bash
git add CLAUDE.md CHANGELOG.md README.md
git commit -m "docs: the editor window and hymn fixes"
```
