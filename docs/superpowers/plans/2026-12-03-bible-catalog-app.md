# Bible Catalog App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Lumen reads its Bible index and its Bible files from lumen-assets and handles versions that lack books or verses.

**Architecture:** `sda-core` parses the flat index and downloads a zip into the JSON shape it already loads. Both come from the `bibles` folder of lumen-assets through `raw.githubusercontent.com`. Empty verses are hidden at one place, `bible::verses`. The app shows only books that have text and flags coverage in the Bibles dialog. The thiagobodruk code goes away.

**Tech Stack:** Rust 1.88. Iced 0.14. serde. zip. ureq. `iced_test`.

**Spec:** `docs/superpowers/specs/2026-12-03-bible-catalog-design.md`. Read Part 2 before any task.

**Repo:** the worktree `/Users/abelor/.local/share/opencode/worktree/9a4a55/bible-catalog` on branch `feat/bible-catalog`. Never touch `/Users/abelor/projects/lumen`. Another session works there.

## Global Constraints

- Follow `CLAUDE.md` of the repo. Logic lives in `sda-core`. The app stays thin.
- No new dependency.
- A new UI string goes into all three languages of `i18n.rs`.
- A Bible file from thiagobodruk that is already on disk still loads.
- A version with unknown license is never shown as public domain.
- Each test fails when its bug is present and does not restate the code.
- Run focused tests only: `cargo test -p sda-core --test <file>` and `cargo test -p sda-app --test <file>`. The full suite runs once in Task 6.
- `cargo clippy --workspace --all-targets -- -D warnings` passes at the end of each task.
- Commit after each task with a message in the style of the repo.

## Review Focus

- An `index.json` in the old thiagobodruk shape is on the disk of every existing user. The dialog opens with no error and fetches the new index. Test in Task 4.
- A saved position in Genesis and then a New Testament only version loads. The app moves to its first book. Test in Task 4.
- A history row that points at a book the loaded version lacks. Opening it shows the empty state and does not panic. Test in Task 4.
- An index entry with a `coverage` value this app does not know. The index still parses and that row shows no chip. Test in Task 1.
- A zip that does not hold `<code>.json`. The download fails and leaves no file. Test in Task 2.

---

### Task 1: Core index and loading

**Files:**
- Modify: `crates/sda-core/src/bible/mod.rs`
- Modify: `crates/sda-core/tests/bible_test.rs`
- Create: `crates/sda-core/tests/fixtures/bible_nt.json`
- Modify: every caller that stops compiling. `crates/sda-app/src/state/bible.rs` and `crates/sda-app/tests/bible_test.rs` construct or read the changed items.

**Interfaces:**
- Produces:
  - `pub enum Coverage { Full, Nt, Partial, Other }` with serde names `full` and `nt` and `partial`. `Other` takes any unknown value through `#[serde(other)]`.
  - `pub struct VersionInfo { code, language, name, abbreviation: String, public_domain: Option<bool>, coverage: Option<Coverage> }`. `public_domain` and `coverage` default when absent. Unknown keys such as `copyright` and `source` are ignored.
  - `pub const DEFAULT_BIBLES_URL: &str = "https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles";` in `library.rs` and `Config.bibles_url: String` with that default, built like `hymnals_url`.
  - `pub fn index_url(base: &str) -> String` gives `<base>/index.json` and `pub fn version_url(base: &str, code: &str) -> String` gives `<base>/<code>.zip`, each with or without a trailing slash on `base`.
  - `pub fn parse_index(json: &str) -> Result<Vec<VersionInfo>>` reads the flat list and drops an entry whose code fails `hymnal::safe_code`.
  - `pub struct Book { pub chapters: Vec<Vec<String>> }`. The fields `abbrev` and `name` are removed.
  - `pub fn has_book(bible: &Bible, book: usize) -> bool` is true when a verse of that book has text.
  - `pub fn first_book(bible: &Bible) -> usize` gives the first index with `has_book` or 0.
  - `verses` leaves out a verse whose text is empty.
- Removed: `PIN`, `RAW_BASE`, the old `version_url`, `public_domain`, the nested index shapes and `language_prefix`.

- [ ] **Step 1: Write the fixture `bible_nt.json`**

A new shape file. An array of 66 objects that hold only `chapters`. Indexes 0 to 38 have `"chapters": []`. Index 39 is Matthew with chapter 1 `["m1", "", "m3"]` and chapter 2 `[]` and chapter 3 `["x"]`. Indexes 40 to 65 each have `[["t"]]`.

- [ ] **Step 2: Write the failing tests in `bible_test.rs`**

```rust
fn nt() -> Bible { load(Path::new("tests/fixtures/bible_nt.json")).unwrap() }
fn at(book: usize, chapter: u32) -> Reference { Reference { book, chapter, verses: None } }

#[test]
fn index_is_a_flat_list_and_drops_unsafe_codes() {
    let json = r#"[
      {"code":"ro_ntr","name":"NTR 2021","abbreviation":"NTR","language":"Romanian",
       "public_domain":false,"copyright":"c","coverage":"full","source":"Romanian2021Bible.xml"},
      {"code":"sq_x","name":"n","abbreviation":"X","language":"Albanian","coverage":"nt"},
      {"code":"aa_y","name":"n","abbreviation":"Y","language":"L","coverage":"later"},
      {"code":"../evil","name":"n","abbreviation":"E","language":"L"}
    ]"#;
    let v = parse_index(json).unwrap();
    assert_eq!(v.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(), ["ro_ntr", "sq_x", "aa_y"]);
    assert_eq!((v[0].public_domain, v[0].coverage), (Some(false), Some(Coverage::Full)));
    assert_eq!((v[1].public_domain, v[1].coverage), (None, Some(Coverage::Nt)));
    assert_eq!(v[2].coverage, Some(Coverage::Other));
    assert!(parse_index("\u{feff}[]").unwrap().is_empty());
}

#[test]
fn the_old_thiagobodruk_index_is_an_error_not_a_panic() {
    assert!(parse_index(r#"[{"language":"English","versions":[{"name":"KJV","abbreviation":"en_kjv"}]}]"#).is_err());
}

#[test]
fn urls_join_the_base() {
    assert_eq!(index_url("https://x/y"), "https://x/y/index.json");
    assert_eq!(index_url("https://x/y/"), "https://x/y/index.json");
    assert_eq!(version_url("https://x/y/", "ro_ntr"), "https://x/y/ro_ntr.zip");
}

#[test]
fn default_config_points_at_the_bibles_folder() {
    assert_eq!(
        index_url(&Config::default().bibles_url),
        "https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles/index.json"
    );
}

#[test]
fn old_and_new_file_shapes_both_load() {
    assert_eq!(mini().books.len(), 66);
    assert_eq!(nt().books.len(), 66);
    assert_eq!(nt().code, "bible_nt");
}

#[test]
fn an_empty_verse_is_left_out_and_the_others_keep_their_numbers() {
    let got = verses(&nt(), &at(39, 1));
    assert_eq!(got, vec![(1, "m1".to_string()), (3, "m3".to_string())]);
    let one = Reference { book: 39, chapter: 1, verses: Some((2, 2)) };
    assert!(verses(&nt(), &one).is_empty());
}

#[test]
fn a_new_testament_file_has_matthew_and_no_genesis() {
    let b = nt();
    assert!(verses(&b, &at(0, 1)).is_empty());
    assert!(!has_book(&b, 0));
    assert!(has_book(&b, 39));
    assert_eq!(first_book(&b), 39);
    assert_eq!(first_book(&mini()), 0);
    assert!(search(&b, "m3", 10).iter().all(|(r, _)| r.book == 39));
}

#[test]
fn an_extra_that_lacks_the_book_is_out_and_one_that_lacks_a_verse_is_out_for_that_verse() {
    // main: a clone of nt() whose Genesis is [["g1"]] and whose Matthew 1 is
    // ["a", "b", "c"]. extra: nt().
    assert!(!same_chapter_shape(&main, &nt(), &at(0, 1)));
    assert!(same_chapter_shape(&main, &nt(), &at(39, 1)));
    let merged = merge_versions(&verses(&main, &at(39, 1)), &[verses(&nt(), &at(39, 1))], SEPARATOR_LINE);
    assert_eq!(merged, vec![(1, "a\nm1".into()), (2, "b".into()), (3, "c\nm3".into())]);
}
```

Remove the tests of the removed items.

- [ ] **Step 3: Run `cargo test -p sda-core --test bible_test` and see the new tests fail**

- [ ] **Step 4: Implement the Interfaces block in `bible/mod.rs`**

Update the module doc so it names lumen-assets. In the app keep things compiling with the smallest edit. `read_index` in `state/bible.rs` becomes a plain `parse_index` of the file. `bible_download` gets its real change in Task 4. For now it may sync `version_url` as a plain file.

- [ ] **Step 5: Run the test file and clippy and see them pass**

- [ ] **Step 6: Commit**

---

### Task 2: Download a Bible zip

**Files:**
- Modify: `crates/sda-core/src/sync.rs`
- Modify: `crates/sda-core/tests/sync_test.rs`

**Interfaces:**
- Produces:
  - `pub fn extract_bible(zip: &Path, dest: &Path) -> Result<()>` writes the zip entry named like the file name of `dest` to `dest`. It writes through a temp file and a rename.
  - `pub fn sync_bible(url: &str, dest: &Path, stamp: &Path) -> Result<SyncOutcome>`. `dest` is `<dir>/<code>.json`. It follows the pattern of `sync_hymns`: the ETag check counts `dest` as the local copy, the zip is removed after use, and a failed extract removes the stamp.

- [ ] **Step 1: Write the failing tests** with the `serve` and `zip_with` helpers of the file

```rust
#[test]
fn a_bible_zip_becomes_one_json_file() {
    // zip_with(&[("ro_ntr.json", b"[]")]) served with ETag "a"
    // sync_bible(url, dir/ro_ntr.json, dir/ro_ntr.etag) == Downloaded
    // dir holds exactly ro_ntr.json and ro_ntr.etag. The json reads "[]".
    // A second call gives Unchanged.
    // Change the ETag to "b" and the body: the next call gives Downloaded
    // and the json holds the new bytes.
}

#[test]
fn a_bad_bible_zip_leaves_nothing() {
    // body b"not a zip": sync_bible is Err and dir is empty.
    // zip_with(&[("other.json", b"[]")]): Err and dir is empty.
}

#[test]
fn a_failed_update_keeps_the_old_bible() {
    // good zip first. Then ETag "b" with body b"not a zip": Err.
    // ro_ntr.json still holds the first bytes and ro_ntr.etag is gone.
}
```

- [ ] **Step 2: Run `cargo test -p sda-core --test sync_test` and see them fail**

- [ ] **Step 3: Implement both functions**

- [ ] **Step 4: Run the test file and clippy and see them pass**

- [ ] **Step 5: Commit**

---

### Task 3: Catalog test

**Files:**
- Create: `crates/sda-core/tests/bible_catalog_test.rs`

**Interfaces:**
- Consumes: `bible::parse_index`, `bible::load`, `bible::has_book`, `bible::Coverage`, `hymnal::safe_code`, `sync::extract_bible`.
- Reads: `bibles/index.json` and `bibles/<code>.zip` of the lumen-assets checkout. Part 1 of the spec gives the shapes.

- [ ] **Step 1: Write the test file with two tests**

`index_is_sound`: find the checkout the way `hymnal_test.rs` does. Skip with a message when there is no checkout or no `bibles/index.json`. Fail when `LUMEN_ASSETS` is set and the file is missing. Read the file as `Vec<serde_json::Value>`. Assert it is not empty. Assert for every entry: `code` passes `safe_code` and has a `_` and is unique, `name` and `abbreviation` and `language` are non empty strings. Assert `parse_index` of the same text gives the same number of entries.

`every_bible_loads`: same skip rule. Parse the index with `parse_index`. For every entry extract `bibles/<code>.zip` into a temp dir with `extract_bible` and load it with `bible::load`. Assert 66 books. Compute coverage from `has_book` with the three rules of the spec and assert it equals the `coverage` of the entry. Collect every failure and assert the list is empty at the end, so one run names every bad file.

- [ ] **Step 2: Prove the tests can fail**

Make a temp folder with `bibles/index.json` that holds one good entry and one entry with code `Bad Code`. Run with `LUMEN_ASSETS` set to it. Expected: FAIL that names the code. Then give the good entry a zip whose JSON has 65 books. Expected: FAIL that names the file. Delete the folder.

- [ ] **Step 3: Run `cargo test -p sda-core --test bible_catalog_test` with no variable set**

Expected: PASS with the skip message, or PASS over `../lumen-assets` when that checkout has an index.

- [ ] **Step 4: Commit**

---

### Task 4: App wiring and books

**Files:**
- Modify: `crates/sda-app/src/state/bible.rs`
- Modify: `crates/sda-app/src/view/bible.rs`
- Modify: `crates/sda-app/tests/bible_test.rs`

**Interfaces:**
- Consumes: Task 1 and Task 2.
- Produces:
  - `bible_index(dir: PathBuf, base: String) -> Task<Msg>` syncs `bible::index_url(&base)` to `index.json`. The caller passes `app.core.cfg.bibles_url`.
  - `bible_download(dir: PathBuf, code: String, base: String) -> Task<Msg>` calls `sync::sync_bible` with `bible::version_url(&base, &code)`.
  - `BibleMsg::Loaded`: when `!bible::has_book(&b, app.bible.book)` the app moves to `bible::first_book(&b)` and chapter 1 and clears the selection. This replaces the check against `books.len()`.
  - `books_pane` lists only the indexes with `bible::has_book`.

- [ ] **Step 1: Write the failing tests**

Add a helper `nt()` that loads `bible_nt.json` like `mini()` does.

```rust
#[test]
fn the_book_list_shows_only_books_the_version_has() {
    // app with nt() as the main version, code "sq_x", language En.
    // Simulator over app.view: find "Matthew" succeeds, find "Genesis"
    // fails, find "Revelation" succeeds.
}

#[test]
fn loading_a_version_without_the_current_book_moves_to_its_first_book() {
    // app() sits at book 0. app.bible.version = Some("sq_x").
    // update(BibleMsg::Loaded("sq_x".into(), Ok(nt())))
    // assert_eq!((app.bible.book, app.bible.chapter), (39, 1));
    // assert!(app.bible.selected.is_empty());
}

#[test]
fn a_reference_or_a_history_row_for_a_missing_book_shows_nothing() {
    // nt() as main. Type "gen 1" and submit: chapter_verses() is empty and
    // preview_slides(&app) is empty. Then push a verse history row for
    // book 0 chapter 1 verses [1] and send OpenHistory(0): no panic and
    // preview_slides(&app) is empty.
}

#[test]
fn a_slide_shows_only_the_versions_that_have_the_passage() {
    // main = mini() with Genesis 1. extra = nt() added with add_extra_bible.
    // At Genesis 1 1: shown_extras(&app) is empty and the first verse of
    // preview_slides holds only the main text.
}

#[test]
fn an_old_index_on_disk_gives_no_error_and_the_new_one_is_fetched() {
    // write the thiagobodruk shaped index to app.core.paths.bibles_dir/index.json
    // update(Msg::Tab(Tab::Bible)): app.bible.index is empty, error is None.
    // update(BibleMsg::ManageOpen): app.bible.busy == Some("index") and
    // error is None.
    // A file en_old.json that no index lists is in app.bible.installed
    // and is still on disk after both updates.
}

```

Fix the `VersionInfo` literal in `bibles_dialog_filter_narrows_the_list` for the new fields.

- [ ] **Step 2: Run `cargo test -p sda-app --test bible_test` and see the new tests fail**

- [ ] **Step 3: Implement the Interfaces block**

- [ ] **Step 4: Run the test file and clippy and see them pass**

- [ ] **Step 5: Commit**

---

### Task 5: Bibles dialog

**Files:**
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-app/src/view/bible.rs`
- Modify: `crates/sda-app/tests/bible_test.rs`

**Interfaces:**
- Produces:
  - `pub const MAX_ROWS: usize = 200` in `view/bible.rs`.
  - `filtered_versions(st: &BibleState, app_lang: Language) -> Vec<&VersionInfo>`. Entries whose `hymnal::language_code(&v.code)` equals `app_lang.code()` come first. Inside each group the index order is kept.
  - New strings:

| Field | En | It | Ro |
|---|---|---|---|
| `bible_new_testament` | New Testament | Nuovo Testamento | Noul Testament |
| `bible_incomplete` | Incomplete | Incompleta | Incompletă |
| `bible_narrow_hint` | Type to narrow the list | Scrivi per restringere l'elenco | Scrie pentru a restrânge lista |

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_dialog_lists_the_app_language_first() {
    // index: en_kjv English, ro_ntr Romanian, ro_vdc Romanian, it_x Italian.
    // filtered_versions(&app.bible, Language::Ro) codes ==
    //   ["ro_ntr", "ro_vdc", "en_kjv", "it_x"]
    // with Language::En the order is the index order.
}

#[test]
fn the_dialog_draws_200_rows_and_then_the_hint() {
    // index of 1048 entries: i in 0..1048 with code format!("aa_v{i:04}"),
    // abbreviation format!("V{i:04}"), language "L", plus ro_ntr last.
    // manage_open = true. Simulator over app.view:
    // find "V0199" succeeds, find "V0200" fails,
    // find the bible_narrow_hint string succeeds.
    // Set manage_filter to "ro_ntr": find "NTR" succeeds and the hint is gone.
}

#[test]
fn the_dialog_flags_coverage() {
    // three entries: coverage Some(Nt), Some(Partial), Some(Full).
    // The view finds "New Testament" once and "Incomplete" once.
    // An entry with None and one with Some(Other) add no chip.
}
```

Update `bibles_dialog_filter_narrows_the_list` for the new argument.

- [ ] **Step 2: Run `cargo test -p sda-app --test bible_test` and see the new tests fail**

- [ ] **Step 3: Implement**

`version_list` takes the first `MAX_ROWS` of `filtered_versions` and adds one muted line with `bible_narrow_hint` when more matched. `version_row` adds the coverage chip before the license chip with the same chip style.

- [ ] **Step 4: Run the test file and `cargo test -p sda-core --test i18n_test` and clippy and see them pass**

- [ ] **Step 5: Commit**

---

### Task 6: Docs and the full suite

**Files:**
- Modify: `CLAUDE.md`
- Modify: `README.md`
- Modify: `CHANGELOG.md`

- [ ] **Step 1: Update `CLAUDE.md`.** The intro and the section "Bible data and license" say Bibles come from the `bibles` folder of lumen-assets: `index.json` and one `<code>.zip` per version under `Config.bibles_url`, read through `raw.githubusercontent.com`. They describe `coverage` and `has_book` and that `verses` hides empty verses. The tests section names `bible_catalog_test.rs` and `bible_nt.json`. Remove every thiagobodruk statement that is no longer true.

- [ ] **Step 2: Update `README.md`** where it names thiagobodruk near line 190.

- [ ] **Step 3: Add lines to the unreleased section of `CHANGELOG.md`** in the style of the file. Over a thousand Bible versions from the Lumen catalog. A flag for New Testament only and incomplete versions. Only the books a version has are listed.

- [ ] **Step 4: Run the whole suite**

Run: `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
Expected: both pass. Put the test summary lines in the report.

- [ ] **Step 5: Commit**

---

## After the tasks

1. Serve the `bibles` folder of the lumen-assets checkout with `python3 -m http.server 8765` and run the app from the worktree with `bibles_url` in the config set to `http://127.0.0.1:8765`. Put the old value back after. Download `ro_ntr` in the dialog and read John 3 16. Download a New Testament only version and check the chip and the book list.
2. Open the pull request.
