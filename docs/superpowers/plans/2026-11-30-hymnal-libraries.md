# Hymnal Libraries Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Lumen holds several hymnals side by side. A catalog lists what can be downloaded, the Present tab picks a current hymnal, and search covers every library or only the current one.

**Architecture:** `Library` gains a catalog code, a language and an abbreviation, so a downloaded hymnal and a user folder are both libraries. A new core module `hymnal` parses the catalog index. `refresh` gains install, remove, sync and first run functions that work per hymnal. `Searcher::search_in` takes the current library and an "only" flag. The app gets a `HymnalsMsg` group with its own state and view files: a picker row in the Present tab and a Hymnals dialog built like the Bibles dialog.

**Tech Stack:** Rust 1.88, Iced 0.14, `iced_test` for app tests, `ureq` and `zip` already in `sda-core`. No new crates.

**Spec:** `docs/superpowers/specs/2026-11-30-hymnal-libraries-design.md`

## Global Constraints

- No new crates.
- `cargo clippy --workspace --all-targets -- -D warnings` stays clean after every task.
- Comments and docs are short plain sentences. No parentheses and no dashes in comments or docs.
- `sda-core` is edition 2021 and uses no let chains. `let ... else` is fine. `sda-app` is edition 2024.
- Format only the files you changed with `rustfmt --edition 2021 <files>` in `sda-core` and `rustfmt --edition 2024 <files>` in `sda-app`. Never run `cargo fmt` on the workspace. Undo any reformatting of lines you did not touch.
- Never launch the app. No `cargo run -p sda-app` and no `target/*/lumen`. It writes to the real data folder. Tests use temp dirs and are safe.
- Send test output to a temp file and read it with `tail` or `grep`.
- Every UI string exists in English, Italian and Romanian, is listed in `as_fields`, and the count in `crates/sda-core/tests/i18n_test.rs` matches. It is 234 before this plan and 240 after Task 5.
- A function that deletes a folder never touches a library with no `code`. A user folder is never deleted.
- A hymnal `code` holds only ASCII letters, digits and `_`. It becomes a folder name.
- The text files under `assets/` are the source. Never run `convert_hymnal` over them and never edit a hymn.
- Find code by the names this plan gives, never by line number. Never revert a change you did not make.
- Commit steps run only when the owner allowed commits for this run. Stage only the files the task lists.
- Never weaken a test to make it pass.
- The `iced_test` simulator does not see the label of a `toggler` or the text of a `pick_list`. Tests find those through a container id or assert on state.

## File Structure

| File | Role |
|---|---|
| `crates/sda-core/src/hymnal.rs` | new, `HymnalInfo`, index parsing, urls, `default_for`, `library` |
| `crates/sda-core/src/lib.rs` | `pub mod hymnal;` |
| `crates/sda-core/src/library.rs` | `Library` fields, `Config.hymnals_url`, `hymnal`, `hymnal_only`, `hymnals_dir`, `current`, unique folder names |
| `crates/sda-core/src/search.rs` | `search_in`, `CURRENT_BONUS`, `library_of` |
| `crates/sda-core/src/refresh.rs` | `fetch_index`, `install`, `remove`, `sync_installed`, `first_run`, `force_clean_installed`, public `index_enabled` |
| `crates/sda-app/src/msg/hymnals.rs` | new, `HymnalsMsg` |
| `crates/sda-app/src/state/hymnals.rs` | new, `HymnalsState`, `update`, the two tasks |
| `crates/sda-app/src/view/hymnals.rs` | new, the picker row and the dialog |
| `crates/sda-app/src/workers.rs` | boot, sync and force sync on the new core functions |
| `crates/sda-app/src/state/core.rs` | `Paths.hymnals_dir`, drop of the old built in entry |
| `crates/sda-app/src/state/present.rs` | `run_search` and `select_history` use the current library |
| `crates/sda-app/src/view/present.rs` | picker row, row tag, empty hint, dialog overlay |
| `crates/sda-app/src/view/settings.rs` | the Hymnals group |
| `crates/sda-core/src/i18n.rs` | six new strings in three languages |
| `assets/hymnals/index.json` | new, the catalog |
| `assets/hymnals/ro_ic/**` | moved from `assets/920/**` |
| `.github/workflows/release.yml` | uploads `hymnals.json` and one zip per hymnal |
| `CLAUDE.md`, `README.md`, `CHANGELOG.md` | docs |

---

### Task 1: The catalog module and the library fields

**Files:**
- Create: `crates/sda-core/src/hymnal.rs`
- Modify: `crates/sda-core/src/lib.rs`, `crates/sda-core/src/library.rs`
- Test: `crates/sda-core/tests/refresh_test.rs` only to keep it compiling

**Interfaces:**
- Produces: `hymnal::HymnalInfo { code, name, abbreviation, language: String, songs: u32, default: bool, public_domain: Option<bool> }`, deriving `Debug, Clone, PartialEq, Deserialize`. `hymnal::index_url(base: &str) -> String`. `hymnal::zip_url(base: &str, code: &str) -> String`. `hymnal::parse_index(json: &str) -> anyhow::Result<Vec<HymnalInfo>>`. `hymnal::language_code(code: &str) -> &str`. `hymnal::default_for<'a>(index: &'a [HymnalInfo], lang: &str) -> Option<&'a HymnalInfo>`. `hymnal::library(info: &HymnalInfo, hymnals_dir: &Path) -> Library`.
- Produces: `Library` gains `code`, `language`, `abbreviation`, all `Option<String>`, and derives `Default`. `Config` gains `hymnals_url: String`, `hymnal: Option<String>`, `hymnal_only: bool`. `library::DEFAULT_HYMNALS_URL`. `library::hymnals_dir() -> Option<PathBuf>`. `library::current(cfg: &Config) -> Option<&Library>`.
- `Config.hymns_url` and the old default library functions stay in this task. Task 7 removes them.

- [ ] **Step 1: Write the failing tests**

Add `pub mod hymnal;` to `crates/sda-core/src/lib.rs` after `pub mod history;`.

Create `crates/sda-core/src/hymnal.rs` with only this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const INDEX: &str = r#"[
        {"code":"ro_ic","name":"Imnuri Creștine","abbreviation":"IC","language":"Română","songs":921,"default":true,"public_domain":null},
        {"code":"it_cl","name":"Canti di lode","abbreviation":"CL","language":"Italiano","songs":3},
        {"code":"../evil","name":"Bad","abbreviation":"B","language":"X"},
        {"code":"ro.x","name":"Bad dot","abbreviation":"B","language":"X"}
    ]"#;

    #[test]
    fn index_parses_and_drops_unsafe_codes() {
        let index = parse_index(INDEX).unwrap();
        let codes: Vec<&str> = index.iter().map(|h| h.code.as_str()).collect();
        assert_eq!(codes, ["ro_ic", "it_cl"]);
        assert_eq!(index[0].songs, 921);
        assert!(index[0].default);
        assert_eq!(index[0].public_domain, None);
        assert!(!index[1].default);
        assert_eq!(index[1].public_domain, None);
        assert!(parse_index("not json").is_err());
        assert!(parse_index("\u{feff}[]").unwrap().is_empty());
    }

    #[test]
    fn default_follows_the_language_of_the_code() {
        let index = parse_index(INDEX).unwrap();
        assert_eq!(language_code("ro_ic"), "ro");
        assert_eq!(language_code("plain"), "plain");
        assert_eq!(default_for(&index, "ro").map(|h| h.code.as_str()), Some("ro_ic"));
        assert_eq!(default_for(&index, "it"), None);
        assert_eq!(default_for(&index, "en"), None);
    }

    #[test]
    fn urls_join_the_base_with_or_without_a_slash() {
        assert_eq!(index_url("https://x/y"), "https://x/y/hymnals.json");
        assert_eq!(index_url("https://x/y/"), "https://x/y/hymnals.json");
        assert_eq!(zip_url("https://x/y/", "ro_ic"), "https://x/y/ro_ic.zip");
    }

    #[test]
    fn library_of_a_hymnal_sits_under_the_hymnals_dir() {
        let index = parse_index(INDEX).unwrap();
        let lib = library(&index[0], Path::new("/data/hymnals"));
        assert_eq!(lib.name, "Imnuri Creștine");
        assert_eq!(Path::new(&lib.path), Path::new("/data/hymnals").join("ro_ic"));
        assert!(lib.enabled && lib.managed_by_git);
        assert_eq!(lib.code.as_deref(), Some("ro_ic"));
        assert_eq!(lib.language.as_deref(), Some("Română"));
        assert_eq!(lib.abbreviation.as_deref(), Some("IC"));
    }
}
```

Add to the test module of `crates/sda-core/src/library.rs`:

```rust
    fn lib(name: &str, code: Option<&str>, enabled: bool) -> Library {
        Library {
            name: name.into(),
            path: format!("/x/{name}"),
            enabled,
            code: code.map(str::to_string),
            ..Library::default()
        }
    }

    #[test]
    fn current_follows_the_pick_then_falls_back() {
        let mut cfg = Config {
            libraries: vec![
                lib("Folder", None, true),
                lib("Off", Some("xx_off"), false),
                lib("Hymnal", Some("ro_ic"), true),
            ],
            ..Config::default()
        };
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.hymnal = Some("Folder".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Folder"));
        cfg.hymnal = Some("Off".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.hymnal = Some("Gone".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.libraries.retain(|l| l.code.is_none());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Folder"));
        cfg.libraries.clear();
        assert_eq!(current(&cfg), None);
    }

    #[test]
    fn a_second_folder_of_the_same_name_gets_a_new_name() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            tmp.path().join("a/Songs"),
            tmp.path().join("b/Songs"),
            tmp.path().join("c/Songs"),
        );
        for dir in [&a, &b, &c] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let mut cfg = Config::default();
        add_user_library(&mut cfg, &a).unwrap();
        add_user_library(&mut cfg, &b).unwrap();
        add_user_library(&mut cfg, &c).unwrap();
        let names: Vec<&str> = cfg.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Songs", "Songs 2", "Songs 3"]);
    }

    #[test]
    fn an_old_config_loads_and_new_fields_round_trip() {
        let old = "hymns_url = \"https://example.com/hymns.zip\"\n\n[[libraries]]\nname = \"Imnuri\"\npath = \"/data/hymns\"\nenabled = true\nmanaged_by_git = true\n";
        let cfg = Config::from_toml(old).unwrap();
        assert_eq!(cfg.hymnals_url, DEFAULT_HYMNALS_URL);
        assert_eq!(cfg.hymnal, None);
        assert!(!cfg.hymnal_only);
        assert_eq!(cfg.libraries[0].code, None);

        let new = Config {
            hymnal: Some("Imnuri".into()),
            hymnal_only: true,
            libraries: vec![lib("Imnuri", Some("ro_ic"), true)],
            ..Config::default()
        };
        assert_eq!(Config::from_toml(&new.to_toml().unwrap()).unwrap(), new);
    }
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --lib > /tmp/h1.log 2>&1; tail -20 /tmp/h1.log`
Expected: compile errors, `parse_index`, `current`, `DEFAULT_HYMNALS_URL` and the new fields are not found.

- [ ] **Step 3: Extend `Library` and `Config`**

In `crates/sda-core/src/library.rs`:

Add after `default_hymns_url`:

```rust
/// Base address of the hymnal catalog. The index is `hymnals.json` under
/// it and a hymnal is `<code>.zip`.
pub const DEFAULT_HYMNALS_URL: &str =
    "https://github.com/AbelHristodor/lumen/releases/latest/download";

fn default_hymnals_url() -> String {
    DEFAULT_HYMNALS_URL.to_string()
}
```

Replace the `Library` struct and its doc with:

```rust
/// One library: a hymnal downloaded from the catalog or a folder the user
/// added.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Library {
    /// Unique among the libraries. A `Hymn` names its library by this.
    pub name: String,
    pub path: String,
    pub enabled: bool,
    /// True for a hymnal the app downloaded and keeps current.
    #[serde(default)]
    pub managed_by_git: bool,
    /// Catalog code of a downloaded hymnal such as `ro_ic`. A user folder
    /// has none.
    #[serde(default)]
    pub code: Option<String>,
    /// Language name for people, from the catalog.
    #[serde(default)]
    pub language: Option<String>,
    /// Short label for a result row, from the catalog.
    #[serde(default)]
    pub abbreviation: Option<String>,
}
```

Add to `Config`, after `hymns_url`:

```rust
    /// Base address of the hymnal catalog.
    #[serde(default = "default_hymnals_url")]
    pub hymnals_url: String,
```

and after `libraries`:

```rust
    /// Name of the current library. `None` means the first hymnal.
    #[serde(default)]
    pub hymnal: Option<String>,
    /// True limits search to the current library.
    #[serde(default)]
    pub hymnal_only: bool,
```

Add `hymnals_url: default_hymnals_url(), hymnal: None, hymnal_only: false,` to `impl Default for Config`.

Add next to `default_library_dir`:

```rust
/// Folder that holds one sub folder per downloaded hymnal.
pub fn hymnals_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("hymnals"))
}
```

Add after `set_library_enabled`:

```rust
/// The library the Present tab browses: the enabled one named by
/// `cfg.hymnal`, else the first enabled hymnal, else the first enabled
/// folder.
pub fn current(cfg: &Config) -> Option<&Library> {
    let enabled = || cfg.libraries.iter().filter(|l| l.enabled);
    let picked = cfg
        .hymnal
        .as_deref()
        .and_then(|name| enabled().find(|l| l.name == name));
    picked
        .or_else(|| enabled().find(|l| l.code.is_some()))
        .or_else(|| enabled().next())
}
```

In `add_user_library`, after the `name` is derived and before the push, make it unique:

```rust
    let taken = |n: &str| cfg.libraries.iter().any(|l| l.name == n);
    let name = if taken(&name) {
        (2..)
            .map(|i| format!("{name} {i}"))
            .find(|n| !taken(n))
            .unwrap_or(name)
    } else {
        name
    };
```

The pushed `Library` literal gets `..Library::default()` for the new fields.

Every other `Library { ... }` literal in `library.rs` and the one in `crates/sda-core/tests/refresh_test.rs` gets `..Library::default()`. Every full `Config { ... }` literal that lists all fields gets the three new fields or `..Config::default()`. Find them with:

```bash
grep -rn "Library {\|Config {" --include='*.rs' crates | grep -v "pub struct\|impl "
```

- [ ] **Step 4: Write the catalog module**

Put this above the test module in `crates/sda-core/src/hymnal.rs`:

```rust
//! The hymnal catalog. An index lists the hymnals that can be downloaded,
//! one zip of text songs each.

use crate::library::Library;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

/// One hymnal of the catalog.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HymnalInfo {
    /// Folder name and zip name. The part before the first `_` is the
    /// language code.
    pub code: String,
    pub name: String,
    pub abbreviation: String,
    /// Language name for people.
    pub language: String,
    #[serde(default)]
    pub songs: u32,
    /// True for the hymnal a first run downloads for its language.
    #[serde(default)]
    pub default: bool,
    /// `None` when the catalog does not know.
    #[serde(default)]
    pub public_domain: Option<bool>,
}

/// Address of the catalog index under `base`.
pub fn index_url(base: &str) -> String {
    format!("{}/hymnals.json", base.trim_end_matches('/'))
}

/// Address of the zip of one hymnal under `base`.
pub fn zip_url(base: &str, code: &str) -> String {
    format!("{}/{code}.zip", base.trim_end_matches('/'))
}

/// Parse the index. An entry whose code is not safe as a folder name is
/// dropped.
pub fn parse_index(json: &str) -> Result<Vec<HymnalInfo>> {
    let all: Vec<HymnalInfo> =
        serde_json::from_str(json.trim_start_matches('\u{feff}')).context("hymnal index json")?;
    Ok(all.into_iter().filter(|h| safe_code(&h.code)).collect())
}

fn safe_code(code: &str) -> bool {
    !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The language code of a hymnal code. `ro_ic` gives `ro`.
pub fn language_code(code: &str) -> &str {
    code.split('_').next().unwrap_or(code)
}

/// The hymnal a first run downloads for the language code `lang`.
pub fn default_for<'a>(index: &'a [HymnalInfo], lang: &str) -> Option<&'a HymnalInfo> {
    index
        .iter()
        .find(|h| h.default && language_code(&h.code) == lang)
}

/// The library entry of a downloaded hymnal under `hymnals_dir`.
pub fn library(info: &HymnalInfo, hymnals_dir: &Path) -> Library {
    Library {
        name: info.name.clone(),
        path: hymnals_dir.join(&info.code).to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some(info.code.clone()),
        language: Some(info.language.clone()),
        abbreviation: Some(info.abbreviation.clone()),
    }
}
```

- [ ] **Step 5: Run the tests**

Run: `cargo test --workspace > /tmp/h1.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h1.log | sort | uniq -c`
Expected: no `FAILED` and no `error`. The four `hymnal` tests and the three new `library` tests pass.

- [ ] **Step 6: Format, lint, commit**

```bash
rustfmt --edition 2021 crates/sda-core/src/hymnal.rs crates/sda-core/src/library.rs crates/sda-core/tests/refresh_test.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-core/src/hymnal.rs crates/sda-core/src/lib.rs crates/sda-core/src/library.rs crates/sda-core/tests/refresh_test.rs
git commit -m "feat(core): a hymnal catalog and libraries with a code and a language"
```

---

### Task 2: Search knows the current library

**Files:**
- Modify: `crates/sda-core/src/search.rs`
- Test: `crates/sda-core/tests/search_test.rs`

**Interfaces:**
- Consumes: `Hymn.library: String`, the name of the library a hymn belongs to.
- Produces: `search::CURRENT_BONUS: u32 = 2_000`. `Searcher::search_in(&mut self, query: &str, current: Option<&str>, only: bool) -> Vec<SearchHit<'_>>`. `Searcher::library_of(&self, path: &Path) -> Option<&str>`. `Searcher::search(query)` keeps its signature and behavior.

- [ ] **Step 1: Write the failing tests**

Add to `crates/sda-core/tests/search_test.rs`:

```rust
/// `hymn` placed in the library `library`.
fn hymn_in(library: &str, number: &str, title: &str, lines: &[&str]) -> Hymn {
    Hymn {
        library: library.into(),
        path: PathBuf::from(format!("/{library}/{number}.txt")),
        ..hymn(number, title, lines)
    }
}

fn two_libraries() -> Searcher {
    Searcher::new(vec![
        hymn_in("A", "1", "Alfa", &["unu"]),
        hymn_in("A", "150", "Doamne mult", &["x"]),
        hymn_in("B", "1", "Beta", &["one"]),
        hymn_in("B", "150", "Domnul", &["y"]),
    ])
}

fn libraries(hits: &[sda_core::model::SearchHit<'_>]) -> Vec<String> {
    hits.iter().map(|h| h.entry.library.clone()).collect()
}

#[test]
fn empty_query_lists_the_current_library_only() {
    let mut s = two_libraries();
    let hits = s.search_in("", Some("B"), false);
    assert_eq!(libraries(&hits), ["B", "B"]);
    let numbers: Vec<_> = hits.iter().map(|h| h.entry.number.clone().unwrap()).collect();
    assert_eq!(numbers, ["1", "150"]);
    assert_eq!(s.search_in("", None, false).len(), 4);
    assert_eq!(s.search_in("", None, true).len(), 4);
}

#[test]
fn equal_matches_put_the_current_library_first() {
    let mut s = two_libraries();
    assert_eq!(libraries(&s.search_in("150", Some("A"), false))[..2], ["A", "B"]);
    assert_eq!(libraries(&s.search_in("150", Some("B"), false))[..2], ["B", "A"]);
}

#[test]
fn a_better_match_elsewhere_still_leads() {
    let mut s = two_libraries();
    // "Doamne mult" matches "domnul" only as a loose fuzzy hit.
    let hits = s.search_in("domnul", Some("A"), false);
    assert_eq!(hits[0].entry.title, "Domnul");
    assert_eq!(hits[0].entry.library, "B");
}

#[test]
fn only_drops_hits_outside_the_current_library() {
    let mut s = two_libraries();
    assert_eq!(libraries(&s.search_in("150", Some("A"), true)), ["A"]);
    assert_eq!(s.search_in("150", None, true).len(), 2);
    assert_eq!(s.search("150").len(), 2);
}

#[test]
fn library_of_finds_a_hymn_by_path() {
    let s = two_libraries();
    assert_eq!(s.library_of(Path::new("/B/150.txt")), Some("B"));
    assert_eq!(s.library_of(Path::new("/nope.txt")), None);
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test search_test > /tmp/h2.log 2>&1; tail -12 /tmp/h2.log`
Expected: compile errors, `search_in` and `library_of` are not found.

- [ ] **Step 3: Add `search_in`**

In `crates/sda-core/src/search.rs` add above `impl Searcher`:

```rust
/// Points a hit earns for being in the current library. Less than the
/// 5000 a substring match earns over a fuzzy one, so equal matches put
/// the current library first and a clearly better match elsewhere still
/// leads.
pub const CURRENT_BONUS: u32 = 2_000;
```

Add after `has_path`:

```rust
    /// Name of the library that holds the hymn at `path`.
    pub fn library_of(&self, path: &std::path::Path) -> Option<&str> {
        self.items
            .iter()
            .find(|it| it.entry.path == path)
            .map(|it| it.entry.library.as_str())
    }
```

Turn the existing `search` into `search_in` and add a thin `search` in front of it. The doc of the old `search` moves to `search_in` and gains the new sentences:

```rust
    /// Rank entries against `query` over every library.
    pub fn search(&mut self, query: &str) -> Vec<SearchHit<'_>> {
        self.search_in(query, None, false)
    }

    /// Rank entries against `query`. `current` names the library the user
    /// browses. An empty query returns the hymns of the current library by
    /// number, or every hymn when there is none. A query runs over every
    /// library and a hit in the current one earns `CURRENT_BONUS`. `only`
    /// drops hits outside the current library.
    ///
    /// Hits borrow their entry from the searcher (no body cloning per keystroke).
    pub fn search_in(
        &mut self,
        query: &str,
        current: Option<&str>,
        only: bool,
    ) -> Vec<SearchHit<'_>> {
```

Inside the body make three changes and leave the rest as it is.

1. At the top of the body:

```rust
        let in_current = |it: &Indexed| current.is_some_and(|c| it.entry.library == c);
```

2. In the empty query branch, filter before the `map`:

```rust
                .enumerate()
                .filter(|(_, it)| current.is_none() || in_current(it))
                .map(|(index, it)| SearchHit {
```

3. In the `filter_map` of the ranked branch, as its first statement:

```rust
                if only && current.is_some() && !in_current(it) {
                    return None;
                }
```

and in the `SearchHit` it builds:

```rust
                let current_bonus = if in_current(it) { CURRENT_BONUS } else { 0 };
                Some(SearchHit {
                    index,
                    entry: &it.entry,
                    score: best.1 + number_bonus + current_bonus,
                    field: best.0,
                })
```

- [ ] **Step 4: Run the tests**

Run: `cargo test --workspace > /tmp/h2.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h2.log | sort | uniq -c`
Expected: no `FAILED` and no `error`. The five new tests pass and every old search test passes unchanged.

If `a_better_match_elsewhere_still_leads` fails, print both scores before changing anything. The test must hold with the bonus at 2000. Do not change the test or the bonus without reporting.

- [ ] **Step 5: Format, lint, commit**

```bash
rustfmt --edition 2021 crates/sda-core/src/search.rs crates/sda-core/tests/search_test.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-core/src/search.rs crates/sda-core/tests/search_test.rs
git commit -m "feat(core): search prefers the current library and can be limited to it"
```

---

### Task 3: Install, remove, sync and first run

**Files:**
- Modify: `crates/sda-core/src/refresh.rs`
- Test: `crates/sda-core/tests/refresh_test.rs`

**Interfaces:**
- Consumes: `hymnal::{HymnalInfo, index_url, zip_url, parse_index, default_for, library}` from Task 1. `sync::sync_file(url, dest, stamp)` and `sync::sync_hymns(url, dest_dir, stamp)`, both returning `anyhow::Result<SyncOutcome>`. `Config.hymnals_url`.
- Produces, all in `refresh`:
  - `fetch_index(base: &str, hymnals_dir: &Path) -> anyhow::Result<Vec<HymnalInfo>>`
  - `install(base: &str, info: &HymnalInfo, hymnals_dir: &Path) -> anyhow::Result<Library>`
  - `remove(lib: &Library)`
  - `sync_installed(cfg: &Config) -> Result<SyncOutcome, String>`
  - `first_run(base: &str, lang: &str, hymnals_dir: &Path) -> anyhow::Result<Option<Library>>`
  - `force_clean_installed(cfg: &Config, cache_file: Option<&Path>)`
  - `index_enabled(cfg: &Config, force: bool) -> Vec<Hymn>` becomes `pub`
  - `index_with_cache(cfg: &Config, force: bool, cache: Option<&Path>) -> Vec<Hymn>`
- The old functions `register_default_library`, `sync_default`, `load_local`, `load_library`, `default_library_present`, `force_clean` and `force_clean_paths` stay in this task. Task 7 removes them.

- [ ] **Step 1: Write the failing tests**

Add to `crates/sda-core/tests/refresh_test.rs`. Extend the imports at the top as needed.

```rust
use sda_core::hymnal::HymnalInfo;
use sda_core::refresh::{
    fetch_index, first_run, force_clean_installed, index_with_cache, install, remove,
    sync_installed,
};
use sda_core::sync::SyncOutcome;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

/// Minimal HTTP server. Answers HEAD and GET from a path to body map and
/// 404 for any other path. Returns the base address.
fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                    break;
                }
            }
            let (status, body) = match routes.iter().find(|(p, _)| *p == path) {
                Some((_, body)) => ("200 OK", body.clone()),
                None => ("404 Not Found", Vec::new()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            if method == "GET" {
                stream.write_all(&body).unwrap();
            }
            let _ = stream.flush();
        }
    });
    base
}

fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

const SONG: &[u8] = b"Title: Har\nNumber: 1\n\n[Verse 1]\nHar mare\n";
const INDEX: &str = r#"[{"code":"ro_ic","name":"Imnuri","abbreviation":"IC","language":"Rom","songs":1,"default":true}]"#;

fn info() -> HymnalInfo {
    sda_core::hymnal::parse_index(INDEX).unwrap().remove(0)
}

fn catalog() -> String {
    serve(vec![
        ("/hymnals.json", INDEX.as_bytes().to_vec()),
        ("/ro_ic.zip", zip_with(&[("001.txt", SONG)])),
    ])
}

#[test]
fn install_downloads_one_hymnal_and_remove_deletes_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let lib = install(&catalog(), &info(), &dir).unwrap();
    assert_eq!(lib.code.as_deref(), Some("ro_ic"));
    assert!(dir.join("ro_ic/001.txt").is_file());
    assert!(dir.join("ro_ic.etag").is_file());

    remove(&lib);
    assert!(!dir.join("ro_ic").exists());
    assert!(!dir.join("ro_ic.etag").exists());
}

#[test]
fn remove_and_force_clean_never_touch_a_user_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("1.txt"), SONG).unwrap();
    let user = Library {
        name: "mine".into(),
        path: folder.to_string_lossy().to_string(),
        enabled: true,
        ..Library::default()
    };
    remove(&user);
    assert!(folder.join("1.txt").is_file());

    let dir = tmp.path().join("hymnals");
    let hymnal = install(&catalog(), &info(), &dir).unwrap();
    let cache = tmp.path().join("index.bin");
    fs::write(&cache, b"cached").unwrap();
    let cfg = Config {
        libraries: vec![hymnal, user],
        ..Config::default()
    };
    force_clean_installed(&cfg, Some(&cache));
    assert!(!dir.join("ro_ic").exists());
    assert!(!cache.exists());
    assert!(folder.join("1.txt").is_file());
}

#[test]
fn sync_installed_downloads_what_is_missing_and_goes_on_after_a_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let base = catalog();
    let lib = install(&base, &info(), &dir).unwrap();
    let mut cfg = Config {
        hymnals_url: base,
        libraries: vec![lib],
        ..Config::default()
    };
    assert_eq!(sync_installed(&cfg), Ok(SyncOutcome::Unchanged));

    fs::remove_dir_all(dir.join("ro_ic")).unwrap();
    assert_eq!(sync_installed(&cfg), Ok(SyncOutcome::Downloaded));
    assert!(dir.join("ro_ic/001.txt").is_file());

    // A hymnal the server does not have fails. The other one still syncs.
    fs::remove_dir_all(dir.join("ro_ic")).unwrap();
    let missing = HymnalInfo {
        code: "xx_none".into(),
        ..info()
    };
    cfg.libraries
        .insert(0, sda_core::hymnal::library(&missing, &dir));
    let err = sync_installed(&cfg).unwrap_err();
    assert!(err.contains("404"), "got {err}");
    assert!(dir.join("ro_ic/001.txt").is_file());
}

#[test]
fn fetch_index_reads_the_catalog_and_keeps_a_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    let base = catalog();
    assert_eq!(fetch_index(&base, &dir).unwrap(), vec![info()]);
    assert!(dir.join("index.json").is_file());
    assert_eq!(fetch_index(&base, &dir).unwrap().len(), 1);
}

#[test]
fn first_run_installs_the_default_for_the_language() {
    let tmp = tempfile::tempdir().unwrap();
    let base = catalog();

    let ro = tmp.path().join("ro");
    let lib = first_run(&base, "ro", &ro).unwrap().unwrap();
    assert_eq!(lib.code.as_deref(), Some("ro_ic"));
    assert!(ro.join("ro_ic/001.txt").is_file());

    let en = tmp.path().join("en");
    assert_eq!(first_run(&base, "en", &en).unwrap(), None);
    assert!(en.is_dir(), "the folder marks that the first run is over");
}

#[test]
fn first_run_leaves_no_folder_when_the_server_is_gone() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("hymnals");
    assert!(first_run(&base, "ro", &dir).is_err());
    assert!(!dir.exists(), "the next boot must try again");
}

#[test]
fn no_enabled_library_gives_no_hymns_even_with_a_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("mine");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("1.txt"), SONG).unwrap();
    let cache = tmp.path().join("index.bin");
    let mut cfg = Config::default();
    sda_core::library::add_user_library(&mut cfg, &folder).unwrap();
    assert_eq!(index_with_cache(&cfg, false, Some(&cache)).len(), 1);
    assert!(cache.is_file());

    cfg.libraries.clear();
    assert!(index_with_cache(&cfg, false, Some(&cache)).is_empty());
}
```

- [ ] **Step 2: Run and see them fail**

Run: `cargo test -p sda-core --test refresh_test > /tmp/h3.log 2>&1; tail -12 /tmp/h3.log`
Expected: compile errors, the seven functions are not found.

- [ ] **Step 3: Add the functions**

In `crates/sda-core/src/refresh.rs` extend the imports with `crate::hymnal::{self, HymnalInfo}`, `crate::library::Library`, `crate::sync::sync_file` and `std::path::PathBuf`. Then add:

```rust
/// The ETag stamp of a hymnal folder sits next to it.
fn stamp(dir: &Path) -> PathBuf {
    dir.with_extension("etag")
}

/// Download the catalog index when it changed and parse it. A copy stays
/// in `hymnals_dir`.
pub fn fetch_index(base: &str, hymnals_dir: &Path) -> anyhow::Result<Vec<HymnalInfo>> {
    let dest = hymnals_dir.join("index.json");
    sync_file(
        &hymnal::index_url(base),
        &dest,
        &hymnals_dir.join("index.etag"),
    )?;
    hymnal::parse_index(&std::fs::read_to_string(&dest)?)
}

/// Download one hymnal into `hymnals_dir` and return its library entry.
pub fn install(base: &str, info: &HymnalInfo, hymnals_dir: &Path) -> anyhow::Result<Library> {
    let lib = hymnal::library(info, hymnals_dir);
    let dir = Path::new(&lib.path);
    sync_hymns(&hymnal::zip_url(base, &info.code), dir, &stamp(dir))?;
    Ok(lib)
}

/// Delete the folder and the stamp of a downloaded hymnal. A library with
/// no code is a user folder and is left alone.
pub fn remove(lib: &Library) {
    if lib.code.is_none() {
        return;
    }
    let dir = Path::new(&lib.path);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_file(stamp(dir));
}

/// Bring every downloaded hymnal up to date. One failure does not stop the
/// others. The first error is returned after all were tried.
pub fn sync_installed(cfg: &Config) -> Result<SyncOutcome, String> {
    let mut outcome = SyncOutcome::Unchanged;
    let mut failed = None;
    for lib in &cfg.libraries {
        let Some(code) = lib.code.as_deref() else {
            continue;
        };
        let dir = Path::new(&lib.path);
        match sync_hymns(&hymnal::zip_url(&cfg.hymnals_url, code), dir, &stamp(dir)) {
            Ok(SyncOutcome::Downloaded) => outcome = SyncOutcome::Downloaded,
            Ok(SyncOutcome::Unchanged) => {}
            Err(e) => {
                warn!("sync of {code} failed: {e:#}");
                failed.get_or_insert(format!("{e:#}"));
            }
        }
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(outcome),
    }
}

/// What a first run installs: the catalog default for the language code
/// `lang`, or nothing when there is none. Reading the index creates
/// `hymnals_dir`, which marks the first run as over. When the index cannot
/// be read the folder is not created, so the next boot tries again.
pub fn first_run(base: &str, lang: &str, hymnals_dir: &Path) -> anyhow::Result<Option<Library>> {
    let index = fetch_index(base, hymnals_dir)?;
    match hymnal::default_for(&index, lang) {
        Some(info) => install(base, info, hymnals_dir).map(Some),
        None => Ok(None),
    }
}

/// Delete every downloaded hymnal and the search index cache. User folders
/// stay.
pub fn force_clean_installed(cfg: &Config, cache_file: Option<&Path>) {
    for lib in &cfg.libraries {
        remove(lib);
    }
    if let Some(cache) = cache_file {
        let _ = std::fs::remove_file(cache);
    }
}
```

`sync_file` sends its HEAD request before it creates any folder. `first_run_leaves_no_folder_when_the_server_is_gone` holds because of that. If that test fails, read `sync_file_if` in `sync.rs` and report. Do not create the folder up front.

Split `index_enabled` so the cache path is a parameter and the empty fallback holds only while a library is enabled:

```rust
/// Index every enabled library, with the standard cache file.
pub fn index_enabled(cfg: &Config, force: bool) -> Vec<Hymn> {
    index_with_cache(cfg, force, index_cache_path().as_deref())
}

/// Index every enabled library. `force` ignores the cache at `cache`.
pub fn index_with_cache(cfg: &Config, force: bool, cache: Option<&Path>) -> Vec<Hymn> {
```

The body is the old body of `index_enabled` with two changes. `cache` is the parameter, so the `let cache = index_cache_path();` line goes and `cache.as_ref().and_then(|p| load_cache(p))` becomes `cache.and_then(load_cache)`. The fallback to the cached entries gains a condition:

```rust
    let any_enabled = cfg.libraries.iter().any(|l| l.enabled);
    if entries.is_empty() && !force && any_enabled {
```

Before this change, removing the last library left the old hymns in the search.

- [ ] **Step 4: Run the tests**

Run: `cargo test --workspace > /tmp/h3.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h3.log | sort | uniq -c`
Expected: no `FAILED` and no `error`. The seven new tests pass.

- [ ] **Step 5: Format, lint, commit**

```bash
rustfmt --edition 2021 crates/sda-core/src/refresh.rs crates/sda-core/tests/refresh_test.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-core/src/refresh.rs crates/sda-core/tests/refresh_test.rs
git commit -m "feat(core): install, remove and sync hymnals one by one, with a first run default"
```

---

### Task 4: The app picks, installs and removes hymnals

No screen changes in this task. Messages, state and workers only.

**Files:**
- Create: `crates/sda-app/src/msg/hymnals.rs`, `crates/sda-app/src/state/hymnals.rs`, `crates/sda-app/tests/hymnals_test.rs`
- Modify: `crates/sda-app/src/msg.rs`, `crates/sda-app/src/state/mod.rs`, `crates/sda-app/src/app.rs`, `crates/sda-app/src/workers.rs`, `crates/sda-app/src/state/core.rs`, `crates/sda-app/src/state/present.rs`

**Interfaces:**
- Consumes: `refresh::{fetch_index, install, remove, sync_installed, first_run, force_clean_installed, index_enabled}`, `library::{current, index_cache_path}`, `Searcher::{search_in, library_of}`, `hymnal::HymnalInfo`.
- Produces: `msg::HymnalsMsg` with the variants below, `Msg::Hymnals(HymnalsMsg)`, `state::hymnals::HymnalsState { open: bool, filter: String, index: Vec<HymnalInfo>, busy: Option<String>, error: Option<String> }` deriving `Default`, `App.hymnals`, `Paths.hymnals_dir`.

- [ ] **Step 1: Add the message group and the empty state**

Create `crates/sda-app/src/msg/hymnals.rs`:

```rust
//! Hymnal messages: the current library, the scope switch and the Hymnals
//! dialog.

use sda_core::hymnal::HymnalInfo;
use sda_core::library::Library;

#[derive(Debug, Clone)]
pub enum HymnalsMsg {
    /// The current library, by name.
    Pick(String),
    /// The scope switch. True limits search to the current library.
    Only(bool),
    Open,
    Close,
    /// Typed into the filter of the dialog.
    Filter(String),
    /// Download the hymnal with this code.
    Download(String),
    /// Remove the downloaded hymnal with this code.
    Remove(String),
    IndexLoaded(Result<Vec<HymnalInfo>, String>),
    /// The library of the hymnal that finished downloading.
    Downloaded(Result<Library, String>),
    /// What a first run installed. `None` when the catalog has no default
    /// for the app language.
    Seeded(Result<Option<Library>, String>),
}
```

In `crates/sda-app/src/msg.rs` add `pub mod hymnals;`, `pub use hymnals::HymnalsMsg;` and the variant `Hymnals(HymnalsMsg),` next to `Present(PresentMsg),`.

Create `crates/sda-app/src/state/hymnals.rs` with the state and a stub `update` that returns `Task::none()` for every message, so the tests compile and fail:

```rust
//! The Hymnals dialog and the current library of the Present tab.

use crate::app::App;
use crate::msg::{HymnalsMsg, Msg};
use iced::Task;
use sda_core::hymnal::HymnalInfo;

/// The Hymnals dialog. The same fields the Bibles dialog keeps.
#[derive(Debug, Default)]
pub struct HymnalsState {
    pub open: bool,
    pub filter: String,
    /// The catalog, loaded when the dialog first opens.
    pub index: Vec<HymnalInfo>,
    /// Code of the hymnal that downloads, or `index` while the catalog loads.
    pub busy: Option<String>,
    pub error: Option<String>,
}

pub fn update(_app: &mut App, _msg: HymnalsMsg) -> Task<Msg> {
    Task::none()
}
```

Add `pub mod hymnals;` to `crates/sda-app/src/state/mod.rs`. Add `pub hymnals: hymnals::HymnalsState,` to `App` and `hymnals: hymnals::HymnalsState::default(),` where `App` is built. Route the message in `App::update`: `Msg::Hymnals(m) => return state::hymnals::update(self, m),`.

Add `pub hymnals_dir: PathBuf,` to `Paths` in `crates/sda-app/src/state/core.rs`. `standard` uses `or(library::hymnals_dir(), "hymnals")` and `under` uses `root.join("hymnals")`.

- [ ] **Step 2: Write the failing tests**

Create `crates/sda-app/tests/hymnals_test.rs`:

```rust
use sda_app::msg::{HymnalsMsg, Tab};
use sda_app::{App, Msg};
use sda_core::library::Library;
use sda_core::search::Searcher;
use std::fs;
use std::path::{Path, PathBuf};

fn song(dir: &Path, number: &str, title: &str, line: &str) {
    let text = format!("Title: {title}\nNumber: {number}\n\n[Verse 1]\n{line}\n");
    fs::write(dir.join(format!("{number}.txt")), text).unwrap();
}

fn hymnal(dir: &Path, code: &str, name: &str, abbreviation: &str) -> Library {
    Library {
        name: name.into(),
        path: dir.join(code).to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some(code.into()),
        language: Some("Română".into()),
        abbreviation: Some(abbreviation.into()),
    }
}

/// Index the libraries of the config the way the worker does, with no
/// cache, and run the search again.
fn reindex(app: &mut App) {
    let hymns = sda_core::refresh::index_with_cache(&app.core.cfg, true, None);
    app.core.searcher = Some(Searcher::new(hymns));
    let query = app.present.query.clone();
    let _ = app.update(Msg::Search(query));
}

/// An app with the downloaded hymnal `Imnuri` and the user folder
/// `Tineret`. Each holds a hymn 1 and a hymn 2.
fn two_libraries() -> (tempfile::TempDir, App) {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = App::for_test();
    let hymnals = tmp.path().join("hymnals");
    app.core.paths.hymnals_dir = hymnals.clone();
    let folder = tmp.path().join("Tineret");
    fs::create_dir_all(hymnals.join("ro_ic")).unwrap();
    fs::create_dir_all(&folder).unwrap();
    song(&hymnals.join("ro_ic"), "1", "Alfa", "unu");
    song(&hymnals.join("ro_ic"), "2", "Gama", "doi");
    song(&folder, "1", "Beta", "one");
    song(&folder, "2", "Delta", "two");
    app.core.cfg.libraries = vec![
        hymnal(&hymnals, "ro_ic", "Imnuri", "IC"),
        Library {
            name: "Tineret".into(),
            path: folder.to_string_lossy().to_string(),
            enabled: true,
            ..Library::default()
        },
    ];
    reindex(&mut app);
    (tmp, app)
}

fn titles(app: &App) -> Vec<String> {
    let searcher = app.core.searcher.as_ref().unwrap();
    app.present
        .hits
        .iter()
        .filter_map(|i| searcher.entry(*i))
        .map(|h| h.title.clone())
        .collect()
}

fn names(app: &App) -> Vec<&str> {
    app.core.cfg.libraries.iter().map(|l| l.name.as_str()).collect()
}

fn path_of(app: &App, title: &str) -> PathBuf {
    let searcher = app.core.searcher.as_ref().unwrap();
    (0..searcher.len())
        .filter_map(|i| searcher.entry(i))
        .find(|h| h.title == title)
        .unwrap()
        .path
        .clone()
}

fn h(msg: HymnalsMsg) -> Msg {
    Msg::Hymnals(msg)
}

#[test]
fn the_list_shows_the_current_library_and_pick_changes_it() {
    let (_tmp, mut app) = two_libraries();
    assert_eq!(titles(&app), ["Alfa", "Gama"]);
    let _ = app.update(h(HymnalsMsg::Pick("Tineret".into())));
    assert_eq!(titles(&app), ["Beta", "Delta"]);
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret"));
}

#[test]
fn a_query_searches_every_library_until_only_is_on() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(Msg::Search("1".into()));
    assert_eq!(titles(&app), ["Alfa", "Beta"]);
    let _ = app.update(h(HymnalsMsg::Only(true)));
    assert_eq!(titles(&app), ["Alfa"]);
    assert!(app.core.cfg.hymnal_only);
    let _ = app.update(h(HymnalsMsg::Only(false)));
    assert_eq!(titles(&app).len(), 2);
}

#[test]
fn downloaded_adds_the_hymnal_before_the_folders_and_only_once() {
    let (tmp, mut app) = two_libraries();
    let lib = hymnal(&tmp.path().join("hymnals"), "it_cl", "Canti", "CL");
    app.hymnals.busy = Some("it_cl".into());
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib.clone()))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);
    assert_eq!(app.hymnals.busy, None);
    let _ = app.update(h(HymnalsMsg::Downloaded(Ok(lib))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);

    app.hymnals.busy = Some("xx".into());
    let _ = app.update(h(HymnalsMsg::Downloaded(Err("boom".into()))));
    assert_eq!(app.hymnals.error.as_deref(), Some("boom"));
    assert_eq!(app.hymnals.busy, None);
}

#[test]
fn remove_deletes_a_hymnal_and_leaves_folders_alone() {
    let (tmp, mut app) = two_libraries();
    app.core.cfg.hymnal = Some("Imnuri".into());
    let _ = app.update(h(HymnalsMsg::Remove("nope".into())));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);

    let _ = app.update(h(HymnalsMsg::Remove("ro_ic".into())));
    assert_eq!(names(&app), ["Tineret"]);
    assert!(!tmp.path().join("hymnals/ro_ic").exists());
    assert!(tmp.path().join("Tineret/1.txt").is_file());
    assert_eq!(app.core.cfg.hymnal, None);
}

#[test]
fn seeded_adds_what_the_first_run_installed() {
    let (tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Seeded(Ok(None))));
    assert_eq!(names(&app), ["Imnuri", "Tineret"]);
    assert!(!app.status.library_error);

    let lib = hymnal(&tmp.path().join("hymnals"), "it_cl", "Canti", "CL");
    let _ = app.update(h(HymnalsMsg::Seeded(Ok(Some(lib)))));
    assert_eq!(names(&app), ["Imnuri", "Canti", "Tineret"]);

    let _ = app.update(h(HymnalsMsg::Seeded(Err("status code 404".into()))));
    assert!(app.status.library_error);
    assert_eq!(app.status.library_detail.as_deref(), Some("status code 404"));
}

#[test]
fn open_shows_the_dialog_on_the_present_tab_and_escape_closes_it() {
    let (_tmp, mut app) = two_libraries();
    app.tab = Tab::Settings;
    let _ = app.update(h(HymnalsMsg::Open));
    assert!(app.hymnals.open);
    assert_eq!(app.tab, Tab::Present);
    assert_eq!(app.hymnals.busy.as_deref(), Some("index"));

    let _ = app.update(h(HymnalsMsg::Filter("ro".into())));
    let _ = app.update(Msg::Search("x".into()));
    let _ = app.update(Msg::Clear);
    assert!(!app.hymnals.open);
    assert!(app.hymnals.filter.is_empty());
    assert_eq!(app.present.query, "x", "the first Escape only closes the dialog");
}

#[test]
fn download_needs_a_known_code_and_runs_one_at_a_time() {
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy, None, "the code is not in the catalog");

    app.hymnals.index = vec![sda_core::hymnal::HymnalInfo {
        code: "it_cl".into(),
        name: "Canti".into(),
        abbreviation: "CL".into(),
        language: "Italiano".into(),
        songs: 3,
        default: false,
        public_domain: None,
    }];
    app.hymnals.busy = Some("ro_ic".into());
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy.as_deref(), Some("ro_ic"));
    app.hymnals.busy = None;
    let _ = app.update(h(HymnalsMsg::Download("it_cl".into())));
    assert_eq!(app.hymnals.busy.as_deref(), Some("it_cl"));
}

#[test]
fn a_history_entry_of_another_library_switches_to_it() {
    let (_tmp, mut app) = two_libraries();
    let beta = path_of(&app, "Beta");
    let _ = app.update(h(HymnalsMsg::Only(true)));
    sda_app::state::present::select_history(&mut app, &beta);
    assert_eq!(app.core.cfg.hymnal.as_deref(), Some("Tineret"));
    let (_, hymn) = sda_app::state::present::selected_hymn(&app).unwrap();
    assert_eq!(hymn.title, "Beta");
}

#[test]
fn an_old_built_in_entry_is_dropped() {
    use sda_app::state::core::drop_old_built_in;
    let mut libraries = vec![
        Library {
            name: "Imnuri Creștine".into(),
            path: "/data/hymns".into(),
            enabled: true,
            managed_by_git: true,
            ..Library::default()
        },
        hymnal(Path::new("/data/hymnals"), "ro_ic", "Imnuri", "IC"),
        Library {
            name: "Mine".into(),
            path: "/mine".into(),
            enabled: true,
            ..Library::default()
        },
    ];
    drop_old_built_in(&mut libraries);
    let left: Vec<&str> = libraries.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(left, ["Imnuri", "Mine"]);
}
```

Run: `cargo test -p sda-app --test hymnals_test > /tmp/h4.log 2>&1; tail -30 /tmp/h4.log`
Expected: a compile error, `drop_old_built_in` does not exist. Record the output. After Step 3 the tests compile and fail on their asserts until Steps 4 to 6 are done.

- [ ] **Step 3: Drop the old built in entry**

In `crates/sda-app/src/state/core.rs` add:

```rust
/// Drop the built in hymnal entry of an older version. It has
/// `managed_by_git` and no code. Its folder stays on disk unused and the
/// boot that follows is a first run.
pub fn drop_old_built_in(libraries: &mut Vec<Library>) {
    libraries.retain(|l| !l.managed_by_git || l.code.is_some());
}
```

In `Core::load` replace `refresh::register_default_library(&mut cfg);` with `drop_old_built_in(&mut cfg.libraries);`. Fix the imports and the doc of `load`.

- [ ] **Step 4: Search with the current library**

In `crates/sda-app/src/state/present.rs`, `run_search` reads the current library before it borrows the searcher:

```rust
    let current = library::current(&app.core.cfg).map(|l| l.name.clone());
    let only = app.core.cfg.hymnal_only;
```

and calls `searcher.search_in(&app.present.query, current.as_deref(), only)` in place of `searcher.search(&app.present.query)`.

`select_history` starts with a switch of the current library. Put this before its first `hit_position` check:

```rust
    // The entry may sit in another library than the one being browsed.
    let home = app
        .core
        .searcher
        .as_ref()
        .and_then(|s| s.library_of(path))
        .map(str::to_string);
    let current = library::current(&app.core.cfg).map(|l| l.name.clone());
    if let (Some(home), Some(current)) = (home, current) {
        if home != current {
            app.core.cfg.hymnal = Some(home);
            app.core.save_cfg();
            run_search(app);
        }
    }
```

Import `sda_core::library`.

- [ ] **Step 5: Handle the messages**

Replace the stub `update` in `crates/sda-app/src/state/hymnals.rs`:

```rust
/// Save the library list and rebuild the index.
fn libraries_changed(app: &mut App) -> Task<Msg> {
    app.core.save_cfg();
    app.status.library = app.core.strings.status_indexing.clone();
    workers::reindex(&mut app.core)
}

/// Add a downloaded hymnal. One with the same code is replaced. Hymnals
/// stay ahead of the user folders.
fn add_library(app: &mut App, lib: Library) -> Task<Msg> {
    let libraries = &mut app.core.cfg.libraries;
    libraries.retain(|l| l.code != lib.code);
    let at = libraries
        .iter()
        .position(|l| l.code.is_none())
        .unwrap_or(libraries.len());
    libraries.insert(at, lib);
    libraries_changed(app)
}

pub fn update(app: &mut App, msg: HymnalsMsg) -> Task<Msg> {
    let dir = app.core.paths.hymnals_dir.clone();
    let base = app.core.cfg.hymnals_url.clone();
    match msg {
        HymnalsMsg::Pick(name) => {
            app.core.cfg.hymnal = Some(name);
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Only(on) => {
            app.core.cfg.hymnal_only = on;
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Open => {
            app.tab = Tab::Present;
            app.hymnals.open = true;
            app.hymnals.error = None;
            if app.hymnals.index.is_empty() && app.hymnals.busy.is_none() {
                app.hymnals.busy = Some("index".into());
                return workers::hymnal_index(base, dir);
            }
        }
        HymnalsMsg::Close => close(app),
        HymnalsMsg::Filter(text) => app.hymnals.filter = text,
        HymnalsMsg::Download(code) => {
            let info = app.hymnals.index.iter().find(|h| h.code == code).cloned();
            if let (Some(info), None) = (info, &app.hymnals.busy) {
                app.hymnals.error = None;
                app.hymnals.busy = Some(code);
                return workers::hymnal_download(base, info, dir);
            }
        }
        HymnalsMsg::Remove(code) => {
            let libraries = &mut app.core.cfg.libraries;
            let found = libraries
                .iter()
                .position(|l| l.code.as_deref() == Some(code.as_str()));
            if let Some(at) = found {
                let lib = libraries.remove(at);
                refresh::remove(&lib);
                if app.core.cfg.hymnal.as_deref() == Some(lib.name.as_str()) {
                    app.core.cfg.hymnal = None;
                }
                return libraries_changed(app);
            }
        }
        HymnalsMsg::IndexLoaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(index) => app.hymnals.index = index,
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Downloaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(lib) => return add_library(app, lib),
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Seeded(r) => match r {
            Ok(Some(lib)) => return add_library(app, lib),
            Ok(None) => {}
            Err(e) => {
                let reason = sda_core::sync::short_reason(&e);
                app.status.library = app
                    .core
                    .strings
                    .status_sync_failed_fmt
                    .replace("{}", &reason);
                app.status.library_error = true;
                app.status.library_detail = Some(e);
            }
        },
    }
    Task::none()
}

/// Close the dialog and forget its filter.
pub fn close(app: &mut App) {
    app.hymnals.open = false;
    app.hymnals.filter.clear();
}
```

Imports: `crate::msg::Tab`, `crate::state::present`, `crate::workers`, `sda_core::library::Library`, `sda_core::refresh`.

In `App::update`, the `Msg::Clear` arm closes the dialog first. Add this branch before the Themes picker branch:

```rust
                } else if self.hymnals.open {
                    state::hymnals::close(self);
```

- [ ] **Step 6: Workers on the new core functions**

In `crates/sda-app/src/workers.rs`:

Add the two dialog tasks:

```rust
/// Read the hymnal catalog.
pub fn hymnal_index(base: String, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || refresh::fetch_index(&base, &dir).map_err(|e| format!("{e:#}"))),
        |r| Msg::Hymnals(HymnalsMsg::IndexLoaded(r.and_then(|inner| inner))),
    )
}

/// Download one hymnal of the catalog.
pub fn hymnal_download(base: String, info: HymnalInfo, dir: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || refresh::install(&base, &info, &dir).map_err(|e| format!("{e:#}"))),
        |r| Msg::Hymnals(HymnalsMsg::Downloaded(r.and_then(|inner| inner))),
    )
}
```

Rewrite `boot`, `sync_if_changed`, `force_sync` and `reindex` so none of them calls `load_local`, `load_library`, `sync_default`, `default_library_present` or `force_clean`:

```rust
/// Index from disk, then bring the hymnals up to date, then check for a
/// new app version. A first run has no `hymnals` folder yet. It installs
/// the catalog default for the app language in place of the sync.
/// Converter detection and the font list run beside that chain.
pub fn boot(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    let hymnals_dir = core.paths.hymnals_dir.clone();
    let index = {
        let cfg = cfg.clone();
        Task::perform(
            blocking(move || refresh::index_enabled(&cfg, false)),
            move |r| Msg::Indexed(generation, r.map(searcher)),
        )
    };
    let sync = if hymnals_dir.is_dir() {
        Task::perform(blocking(move || sync_if_changed(&cfg)), move |r| {
            Msg::Synced(generation, r.and_then(|inner| inner))
        })
    } else {
        let lang = core.language.code();
        Task::perform(
            blocking(move || {
                refresh::first_run(&cfg.hymnals_url, lang, &hymnals_dir)
                    .map_err(|e| format!("{e:#}"))
            }),
            |r| Msg::Hymnals(HymnalsMsg::Seeded(r.and_then(|inner| inner))),
        )
    };
    Task::batch([
        index.chain(sync).chain(update_check(core)),
        converter_detect(),
        fonts_list(),
    ])
}

/// Download what changed and reindex. `Ok(None)` means nothing changed.
fn sync_if_changed(cfg: &Config) -> Result<Option<Handoff<Searcher>>, String> {
    match refresh::sync_installed(cfg)? {
        SyncOutcome::Downloaded => Ok(Some(searcher(refresh::index_enabled(cfg, false)))),
        SyncOutcome::Unchanged => Ok(None),
    }
}

/// Delete every downloaded hymnal and the cache, then download and index
/// again. User folders stay.
pub fn force_sync(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    Task::perform(
        blocking(move || {
            let cache = sda_core::library::index_cache_path();
            refresh::force_clean_installed(&cfg, cache.as_deref());
            refresh::sync_installed(&cfg)?;
            Ok(Some(searcher(refresh::index_enabled(&cfg, true))))
        }),
        move |r| Msg::Synced(generation, r.and_then(|inner| inner)),
    )
}

/// Reindex after the library list changed.
pub fn reindex(core: &mut Core) -> Task<Msg> {
    let generation = core.next_index_gen();
    let cfg = core.cfg.clone();
    Task::perform(blocking(move || refresh::index_enabled(&cfg, false)), move |r| {
        Msg::Reindexed(generation, r.map(searcher))
    })
}
```

Import `crate::msg::HymnalsMsg` and `sda_core::hymnal::HymnalInfo`.

- [ ] **Step 7: Run the tests**

Run: `cargo test --workspace > /tmp/h4.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h4.log | sort | uniq -c`
Expected: no `FAILED` and no `error`. The nine tests of `hymnals_test` pass. Every older app test passes unchanged, because `App::for_test` has no library in its config, so the current library is `None` and search covers everything.

- [ ] **Step 8: Format, lint, commit**

```bash
rustfmt --edition 2024 crates/sda-app/src/msg/hymnals.rs crates/sda-app/src/state/hymnals.rs crates/sda-app/src/workers.rs crates/sda-app/src/state/core.rs crates/sda-app/src/state/present.rs crates/sda-app/tests/hymnals_test.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-app/src/msg/hymnals.rs crates/sda-app/src/msg.rs crates/sda-app/src/state/hymnals.rs crates/sda-app/src/state/mod.rs crates/sda-app/src/app.rs crates/sda-app/src/workers.rs crates/sda-app/src/state/core.rs crates/sda-app/src/state/present.rs crates/sda-app/tests/hymnals_test.rs
git commit -m "feat(app): pick a current hymnal, limit search to it, install and remove hymnals"
```

`app.rs` and `msg.rs` are large. If `rustfmt` would touch lines you did not change there, leave those two files unformatted and keep your edits in the style around them.

---

### Task 5: The picker row, the Hymnals dialog and the Settings group

**Files:**
- Create: `crates/sda-app/src/view/hymnals.rs`
- Modify: `crates/sda-app/src/view/mod.rs`, `crates/sda-app/src/view/present.rs`, `crates/sda-app/src/view/bible.rs`, `crates/sda-app/src/view/settings.rs`, `crates/sda-core/src/i18n.rs`
- Test: `crates/sda-app/tests/hymnals_test.rs`, `crates/sda-core/tests/i18n_test.rs`

**Interfaces:**
- Consumes: `App.hymnals`, `HymnalsMsg`, `library::current`, `Library.abbreviation`, `HymnalInfo`.
- Produces: `view::hymnals::bar(app) -> Element<'_, Msg>`, `view::hymnals::modal(app) -> Element<'_, Msg>`, `view::hymnals::filtered(app) -> Vec<&HymnalInfo>`, the ids `view::hymnals::PICKER_ID`, `MANAGE_ID` and `FILTER_ID`.

- [ ] **Step 1: Add the six strings**

In `crates/sda-core/src/i18n.rs` add six fields to `Strings`, list them in `as_fields`, and give each language its text:

| Field | English | Italian | Romanian |
|---|---|---|---|
| `hymnals` | `Hymnals` | `Innari` | `Imnare` |
| `hymnals_filter_hint` | `Filter hymnals…` | `Filtra innari…` | `Filtrează imnarele…` |
| `hymnal_scope_all` | `All hymnals` | `Tutti gli innari` | `Toate imnarele` |
| `hymnal_scope_one` | `This hymnal` | `Questo innario` | `Acest imnar` |
| `hymnal_songs_fmt` | `{} songs` | `{} canti` | `{} cântări` |
| `hymnals_none` | `No hymnal yet. Open Hymnals to download one.` | `Nessun innario. Apri Innari per scaricarne uno.` | `Niciun imnar încă. Deschide Imnare și descarcă unul.` |

In `crates/sda-core/tests/i18n_test.rs` change the count in `field_count_matches_struct` from 234 to 240.

Run: `cargo test -p sda-core --test i18n_test > /tmp/h5.log 2>&1; tail -5 /tmp/h5.log`
Expected: PASS.

- [ ] **Step 2: Write the failing view tests**

Add to `crates/sda-app/tests/hymnals_test.rs`:

```rust
use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::view::hymnals::{FILTER_ID, MANAGE_ID, PICKER_ID, filtered};
use sda_core::hymnal::HymnalInfo;

fn info(code: &str, name: &str, language: &str, songs: u32) -> HymnalInfo {
    HymnalInfo {
        code: code.into(),
        name: name.into(),
        abbreviation: code.rsplit('_').next().unwrap().to_uppercase(),
        language: language.into(),
        songs,
        default: false,
        public_domain: None,
    }
}

fn drain(app: &mut App, ui: Simulator<'_, Msg>) {
    let msgs: Vec<Msg> = ui.into_messages().collect();
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn the_bar_has_a_picker_a_scope_switch_and_a_button() {
    let (_tmp, mut app) = two_libraries();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(PICKER_ID))).is_ok());
    assert!(ui.find("All hymnals").is_ok());
    ui.click("This hymnal").unwrap();
    drain(&mut app, ui);
    assert!(app.core.cfg.hymnal_only);

    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(Id::new(MANAGE_ID))).unwrap();
    drain(&mut app, ui);
    assert!(app.hymnals.open);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(FILTER_ID))).is_ok());
}

#[test]
fn the_scope_switch_hides_with_one_library() {
    let (_tmp, mut app) = two_libraries();
    app.core.cfg.libraries.truncate(1);
    reindex(&mut app);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(PICKER_ID))).is_ok());
    assert!(ui.find("All hymnals").is_err());
}

#[test]
fn rows_carry_a_library_tag_only_when_hits_are_mixed() {
    let (_tmp, mut app) = two_libraries();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("IC").is_err(), "one library is listed");

    let _ = app.update(Msg::Search("1".into()));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("IC").is_ok());
    assert!(ui.find("Tineret").is_ok());
}

#[test]
fn no_library_shows_the_hint() {
    let (_tmp, mut app) = two_libraries();
    app.core.cfg.libraries.clear();
    reindex(&mut app);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("No hymnal yet. Open Hymnals to download one.").is_ok());
    assert!(ui.find("No results.").is_err());
}

#[test]
fn the_dialog_lists_the_catalog_and_the_filter_narrows_it() {
    let (_tmp, mut app) = two_libraries();
    app.hymnals.open = true;
    app.hymnals.index = vec![
        info("ro_ic", "Imnuri Creștine", "Română", 921),
        info("it_cl", "Canti di lode", "Italiano", 561),
        info("en_sdah", "SDA Hymnal", "English", 695),
    ];
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Imnuri Creștine").is_ok());
    assert!(ui.find("921 songs").is_ok());
    assert!(ui.find("Italiano").is_ok());
    assert!(ui.find("Remove").is_ok(), "ro_ic is installed");
    assert!(ui.find("Download").is_ok(), "the others are not");

    assert_eq!(filtered(&app).len(), 3);
    app.hymnals.filter = "ital".into();
    assert_eq!(filtered(&app)[0].code, "it_cl");
    app.hymnals.filter = "SDAH".into();
    assert_eq!(filtered(&app)[0].code, "en_sdah");
    app.hymnals.filter = "crestine".into();
    assert_eq!(filtered(&app).len(), 1);

    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Canti di lode").is_err());
}

#[test]
fn the_dialog_shows_an_error_and_a_loading_line() {
    let (_tmp, mut app) = two_libraries();
    app.hymnals.open = true;
    app.hymnals.busy = Some("index".into());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Loading hymn library…").is_ok());

    app.hymnals.busy = None;
    app.hymnals.error = Some("status code 404".into());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("status code 404").is_ok());
}

#[test]
fn settings_lists_the_downloaded_hymnals() {
    use sda_app::msg::SettingsMsg;
    use sda_app::msg::settings::Section;
    let (_tmp, mut app) = two_libraries();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::Library)));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Imnuri · Română").is_ok());
    ui.click("Hymnals").unwrap();
    drain(&mut app, ui);
    assert!(app.hymnals.open);
    assert_eq!(app.tab, Tab::Present);
}
```

If `Hymnals` appears twice in the Settings Library section, as a heading and as a button, the click is ambiguous. Then give the button a container id `SETTINGS_MANAGE_ID` in `view::hymnals` and click that id. Do not drop the assert.

Run: `cargo test -p sda-app --test hymnals_test > /tmp/h5.log 2>&1; tail -20 /tmp/h5.log`
Expected: a compile error, `sda_app::view::hymnals` does not exist.

- [ ] **Step 3: Write the view**

In `crates/sda-app/src/view/bible.rs` make `thin_scrollbar` and `gutter` `pub(crate)`. Add `pub mod hymnals;` to `crates/sda-app/src/view/mod.rs`.

Create `crates/sda-app/src/view/hymnals.rs`:

```rust
//! The hymnal row above the Present search box and the Hymnals dialog.

use crate::app::App;
use crate::msg::{HymnalsMsg, Msg};
use crate::shortcuts::Action;
use crate::ui_theme;
use crate::view::bible::{gutter, thin_scrollbar};
use crate::widgets::card::card;
use crate::widgets::hint::labeled;
use crate::widgets::icon::{self, Icon, icon};
use crate::widgets::segmented::segmented_on_card;
use iced::widget::{
    Column, button, center, column, container, mouse_area, opaque, pick_list, row, scrollable,
    space, text, text_input, tooltip,
};
use iced::{Alignment, Element, Fill};
use sda_core::hymnal::HymnalInfo;
use sda_core::library;

/// Id around the hymnal picker. A pick list shows no text to tests.
pub const PICKER_ID: &str = "hymnal-picker";
/// Id around the button that opens the Hymnals dialog.
pub const MANAGE_ID: &str = "hymnal-manage";
/// Id of the filter in the Hymnals dialog.
pub const FILTER_ID: &str = "hymnal-filter";

fn h(msg: HymnalsMsg) -> Msg {
    Msg::Hymnals(msg)
}

/// The row above the search box: the current library, the scope switch
/// and the button that opens the dialog.
pub fn bar(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let cfg = &app.core.cfg;
    let names: Vec<String> = cfg
        .libraries
        .iter()
        .filter(|l| l.enabled)
        .map(|l| l.name.clone())
        .collect();
    let current = library::current(cfg).map(|l| l.name.clone());
    let many = names.len() > 1;
    let picker = pick_list(names, current, |name| h(HymnalsMsg::Pick(name)))
        .placeholder(s.hymnals.as_str())
        .style(ui_theme::picker)
        .text_size(13)
        .padding([7, 10])
        .width(Fill);
    // A cog alone, as in the Bible tab. The tooltip names it.
    let manage = tooltip(
        button(icon(Icon::Settings, 16.0))
            .padding([7, 9])
            .style(ui_theme::ghost_button)
            .on_press(h(HymnalsMsg::Open)),
        container(text(&s.hymnals).size(12))
            .padding(8)
            .style(ui_theme::card),
        tooltip::Position::Bottom,
    );
    let top = row![
        container(picker).id(PICKER_ID).width(Fill),
        container(manage).id(MANAGE_ID),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let mut col = column![top].spacing(6);
    if many {
        col = col.push(segmented_on_card(
            [
                (s.hymnal_scope_all.as_str(), false),
                (s.hymnal_scope_one.as_str(), true),
            ],
            cfg.hymnal_only,
            |only| h(HymnalsMsg::Only(only)),
        ));
    }
    col.into()
}

/// Catalog entries whose name, abbreviation, language or code contain the
/// filter, accents and case ignored.
pub fn filtered(app: &App) -> Vec<&HymnalInfo> {
    let q = sda_core::fold::fold(app.hymnals.filter.trim());
    app.hymnals
        .index
        .iter()
        .filter(|v| {
            q.is_empty()
                || [&v.name, &v.abbreviation, &v.language, &v.code]
                    .iter()
                    .any(|f| sda_core::fold::fold(f).contains(&q))
        })
        .collect()
}

/// The Hymnals dialog, drawn over the Present tab.
pub fn modal(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let st = &app.hymnals;
    let close = button(labeled(None, &s.close, 13.0, Some(Action::Clear)))
        .padding([4, 10])
        .style(ui_theme::ghost_button)
        .on_press(h(HymnalsMsg::Close));
    let header = row![
        text(&s.hymnals).size(16).font(ui_theme::BOLD),
        space::horizontal(),
        close,
    ]
    .align_y(Alignment::Center);
    let filter = text_input(&s.hymnals_filter_hint, &st.filter)
        .id(FILTER_ID)
        .on_input(|t| h(HymnalsMsg::Filter(t)))
        .icon(icon::input_icon(Icon::Search, 13.0))
        .style(ui_theme::input)
        .padding([6, 10])
        .size(13);
    let mut col = column![header, filter].spacing(ui_theme::SPACING);
    if let Some(e) = &st.error {
        col = col.push(text(e.as_str()).size(12).color(ui_theme::palette().muted));
    }
    let list: Element<'_, Msg> = if st.index.is_empty() {
        let line = if st.busy.is_some() {
            &s.status_loading
        } else {
            &s.bible_download
        };
        center(
            text(line.as_str())
                .size(13)
                .color(ui_theme::palette().muted),
        )
        .height(120)
        .into()
    } else {
        scrollable(gutter(rows(app)))
            .direction(thin_scrollbar())
            .into()
    };
    col = col.push(list);
    let dim = |_: &iced::Theme| container::Style {
        background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.6).into()),
        ..container::Style::default()
    };
    mouse_area(
        center(opaque(card(col).width(560).max_height(620)))
            .width(Fill)
            .height(Fill)
            .style(dim),
    )
    .on_press(h(HymnalsMsg::Close))
    .into()
}

/// One row per catalog entry, under a line for each language.
fn rows(app: &App) -> Element<'_, Msg> {
    let mut col = Column::new().spacing(6);
    let mut language: Option<&str> = None;
    for v in filtered(app) {
        if language != Some(v.language.as_str()) {
            language = Some(&v.language);
            col = col.push(
                text(v.language.as_str())
                    .size(12)
                    .color(ui_theme::palette().muted)
                    .font(ui_theme::BOLD),
            );
        }
        col = col.push(hymnal_row(app, v));
    }
    col.into()
}

fn hymnal_row<'a>(app: &'a App, v: &'a HymnalInfo) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let st = &app.hymnals;
    let installed = app
        .core
        .cfg
        .libraries
        .iter()
        .any(|l| l.code.as_deref() == Some(v.code.as_str()));
    let busy = st.busy.as_deref() == Some(v.code.as_str());
    let license = v.public_domain.map(|pd| {
        let label = if pd {
            &s.bible_public_domain
        } else {
            &s.bible_restricted
        };
        container(text(label.as_str()).size(11))
            .padding([2, 8])
            .style(ui_theme::chip)
    });
    let action = if installed {
        button(text(&s.bible_remove).size(12))
            .padding([4, 10])
            .style(ui_theme::ghost_button)
            .on_press_maybe((!busy).then_some(h(HymnalsMsg::Remove(v.code.clone()))))
    } else {
        button(text(&s.bible_download).size(12))
            .padding([4, 10])
            .style(ui_theme::accent_button)
            .on_press_maybe(
                st.busy
                    .is_none()
                    .then_some(h(HymnalsMsg::Download(v.code.clone()))),
            )
    };
    let songs = s.hymnal_songs_fmt.replace("{}", &v.songs.to_string());
    let mut r = row![
        text(v.abbreviation.as_str()).size(13).width(70),
        text(v.name.as_str()).size(13).width(Fill),
        text(songs).size(12).color(ui_theme::palette().muted),
    ]
    .spacing(ui_theme::SPACING)
    .align_y(Alignment::Center);
    if let Some(chip) = license {
        r = r.push(chip);
    }
    r.push(action).into()
}
```

This follows `manage_modal`, `version_list` and `version_row` in `view/bible.rs` line by line. If a helper there has a different name or signature than used here, follow the Bible code.

- [ ] **Step 4: Put the bar and the dialog in the Present tab**

In `crates/sda-app/src/view/present.rs`:

`show` wraps its row in a stack while the dialog is open, the way `view/bible.rs` does for the Bibles dialog:

```rust
    if app.hymnals.open {
        stack![page, opaque(hymnals::modal(app))].into()
    } else {
        page.into()
    }
```

with `page` being the row `show` builds today. Import `crate::view::hymnals` and `iced::widget::opaque`.

In `search_panel`:

1. The card holds the bar first: `column![hymnals::bar(app), search, results]`.

2. The empty list line depends on whether any library is enabled:

```rust
    let any_library = app.core.cfg.libraries.iter().any(|l| l.enabled);
    let empty_line = if any_library || !p.query.is_empty() {
        &s.no_results
    } else {
        &s.hymnals_none
    };
```

and the `text(&s.no_results)` in the empty branch becomes `text(empty_line.as_str())`. The older tests index fixtures with no library in the config and always have hits, so they do not see this line.

3. A row shows a tag only when the hits come from more than one library. Replace the `many_libraries` line with:

```rust
    let searcher = app.core.searcher.as_ref();
    let library_at = |pos: usize| {
        let idx = *p.hits.get(pos)?;
        Some(searcher?.entry(idx)?.library.as_str())
    };
    let first = library_at(0);
    let mixed = (1..p.hits.len()).any(|pos| library_at(pos) != first);
```

and pass `mixed` where `many_libraries` was passed.

4. In `hymn_row` the tag is the abbreviation of the library when it has one. `hymn_row` gains a `tag: Option<&str>` parameter in place of `show_library: bool`. The caller computes it:

```rust
            let tag = mixed.then(|| {
                app.core
                    .cfg
                    .libraries
                    .iter()
                    .find(|l| l.name == hymn.library)
                    .and_then(|l| l.abbreviation.as_deref())
                    .unwrap_or(hymn.library.as_str())
            });
```

and `hymn_row` draws `text(tag)` where it drew `text(&hymn.library)`.

- [ ] **Step 5: The Settings group**

In `library_section` of `crates/sda-app/src/view/settings.rs` add a group between the sync group and the folders group:

```rust
    let mut hymnals_group = vec![heading(&s.hymnals)];
    for lib in app.core.cfg.libraries.iter().filter(|l| l.code.is_some()) {
        let language = lib.language.as_deref().unwrap_or_default();
        hymnals_group.push(hint_owned(format!("{} · {language}", lib.name)));
    }
    hymnals_group.push(ghost(
        &s.hymnals,
        Some(Msg::Hymnals(crate::msg::HymnalsMsg::Open)),
    ));
```

`hint` takes a `&str` that lives as long as the view. For the built line add a small `hint_owned(label: String) -> Element<'static, Msg>` next to `hint`, or build the `text` in place with the same size and color `hint` uses. The section returns `column![group(sync_group), group(hymnals_group), group(folders_group)]`.

- [ ] **Step 6: Run the tests**

Run: `cargo test --workspace > /tmp/h5.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h5.log | sort | uniq -c`
Expected: no `FAILED` and no `error`. The seven new view tests pass.

If the simulator cannot find a text that the view clearly draws, stop and report what you learned. Do not change what a test asserts.

- [ ] **Step 7: Format, lint, commit**

```bash
rustfmt --edition 2024 crates/sda-app/src/view/hymnals.rs crates/sda-app/src/view/present.rs crates/sda-app/src/view/settings.rs crates/sda-app/tests/hymnals_test.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-app/src/view/hymnals.rs crates/sda-app/src/view/mod.rs crates/sda-app/src/view/present.rs crates/sda-app/src/view/bible.rs crates/sda-app/src/view/settings.rs crates/sda-app/tests/hymnals_test.rs crates/sda-core/src/i18n.rs crates/sda-core/tests/i18n_test.rs
git commit -m "feat(app): a hymnal picker row, a Hymnals dialog and a Settings group"
```

`i18n.rs` and `bible.rs` are large. Do not let `rustfmt` reflow lines you did not change there.

---

### Task 6: The catalog in the repo and in the release

**Files:**
- Move: `assets/920/**` to `assets/hymnals/ro_ic/**`
- Create: `assets/hymnals/index.json`
- Modify: `.gitattributes`, `crates/sda-core/tests/hymnal_test.rs`, `.github/workflows/release.yml`, `crates/sda-core/examples/convert_hymnal.rs`

**Interfaces:**
- Consumes: `hymnal::parse_index`, `index::crawl_song_paths`, `songtxt::{parse, write}`.
- Produces: the release assets `hymnals.json` and `<code>.zip`, which `hymnal::index_url` and `hymnal::zip_url` name.

- [ ] **Step 1: Write the failing test**

Replace `crates/sda-core/tests/hymnal_test.rs` with a version that walks the catalog. The checks per song stay exactly as they are today. Only the loop around them changes.

```rust
use sda_core::hymnal::parse_index;
use sda_core::songtxt::{parse, write};
use std::collections::HashSet;
use std::path::Path;

fn hymnals_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/hymnals"))
}

/// The catalog and the folders agree.
#[test]
fn catalog_matches_the_folders() {
    let text = std::fs::read_to_string(hymnals_dir().join("index.json")).unwrap();
    let index = parse_index(&text).unwrap();
    assert!(!index.is_empty());
    let raw: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(raw.len(), index.len(), "an entry has an unsafe code");

    let mut codes = HashSet::new();
    let mut names = HashSet::new();
    let mut defaults = HashSet::new();
    for h in &index {
        assert!(codes.insert(h.code.clone()), "{} is listed twice", h.code);
        assert!(names.insert(h.name.clone()), "{} is named twice", h.name);
        assert!(!h.abbreviation.is_empty() && !h.language.is_empty(), "{}", h.code);
        if h.default {
            let lang = sda_core::hymnal::language_code(&h.code).to_string();
            assert!(defaults.insert(lang), "{} is a second default", h.code);
        }
        let songs = sda_core::index::crawl_song_paths(&hymnals_dir().join(&h.code)).len();
        assert_eq!(songs as u32, h.songs, "{} song count", h.code);
    }
    let folders: HashSet<String> = std::fs::read_dir(hymnals_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(folders, codes, "every folder needs an entry and the reverse");
}

/// Every shipped hymn is a clean text song in the strict form.
#[test]
fn shipped_hymnals_are_clean_text() {
    let text = std::fs::read_to_string(hymnals_dir().join("index.json")).unwrap();
    for hymnal in parse_index(&text).unwrap() {
        let paths = sda_core::index::crawl_song_paths(&hymnals_dir().join(&hymnal.code));
        let mut numbers = HashSet::new();
        for path in &paths {
            // The body of the old loop goes here unchanged, from
            // `let name = path.display();` to its last assert.
        }
    }
}
```

Move the body of the loop of the old test into the marked place, unchanged. The line `assert_eq!(paths.len(), 921);` goes away, since `catalog_matches_the_folders` checks the count against the index. `serde_json` is already a dependency of `sda-core`.

Run: `cargo test -p sda-core --test hymnal_test > /tmp/h6.log 2>&1; tail -8 /tmp/h6.log`
Expected: FAIL, `assets/hymnals/index.json` does not exist.

- [ ] **Step 2: Move the hymnal and write the index**

```bash
mkdir -p assets/hymnals
git mv assets/920 assets/hymnals/ro_ic
find assets/hymnals/ro_ic -name '*.txt' | wc -l
```

Expected: 921.

Create `assets/hymnals/index.json`:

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

Replace the content of `.gitattributes` with:

```
assets/hymnals/** text eol=lf
```

Check: `git check-attr eol -- assets/hymnals/ro_ic/1-99/001.txt` prints `eol: lf`.

In `crates/sda-core/examples/convert_hymnal.rs` the doc at the top names `assets/920`. Change it to `assets/hymnals`.

- [ ] **Step 3: Run the test**

Run: `cargo test -p sda-core --test hymnal_test > /tmp/h6.log 2>&1; tail -8 /tmp/h6.log`
Expected: `2 passed`.

- [ ] **Step 4: The release workflow**

In `.github/workflows/release.yml` replace the steps of the `hymns` job. The job name and the artifact name stay, so the `release` job needs no change.

```yaml
  hymns:
    name: Package the hymnals
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Zip each hymnal and copy the index
        run: |
          mkdir -p dist
          cp assets/hymnals/index.json dist/hymnals.json
          for dir in assets/hymnals/*/; do
            code=$(basename "$dir")
            (cd "$dir" && zip -qr "$GITHUB_WORKSPACE/dist/$code.zip" .)
          done
          ls -l dist
      - name: Upload artifact
        uses: actions/upload-artifact@v4
        with:
          name: hymns
          path: dist/*
          if-no-files-found: error
```

Run the same commands by hand in a temp folder to prove them:

```bash
rm -rf /tmp/hy-dist && mkdir -p /tmp/hy-dist
cp assets/hymnals/index.json /tmp/hy-dist/hymnals.json
for dir in assets/hymnals/*/; do code=$(basename "$dir"); (cd "$dir" && zip -qr "/tmp/hy-dist/$code.zip" .); done
ls /tmp/hy-dist; unzip -l /tmp/hy-dist/ro_ic.zip | tail -1; rm -rf /tmp/hy-dist
```

Expected: `hymnals.json` and `ro_ic.zip`, and 921 files in the zip, not counting folder entries.

Read `portable_asset` in `crates/sda-core/src/update.rs` and confirm that an asset named `ro_ic.zip` cannot be taken for the portable app zip. Say what you found in the report.

- [ ] **Step 5: Run everything and commit**

```bash
cargo test --workspace > /tmp/h6.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h6.log | sort | uniq -c
rustfmt --edition 2021 crates/sda-core/tests/hymnal_test.rs crates/sda-core/examples/convert_hymnal.rs
cargo clippy --workspace --all-targets -- -D warnings
git add -A assets .gitattributes crates/sda-core/tests/hymnal_test.rs crates/sda-core/examples/convert_hymnal.rs .github/workflows/release.yml
git commit -m "feat: the hymnal catalog lives in assets/hymnals and ships per hymnal"
```

Before the commit, `git status --short | grep -v "^R"` must show only the files this task names. The 921 hymns show as renames.

---

### Task 7: Remove the single hymnal path and update the docs

**Files:**
- Modify: `crates/sda-core/src/library.rs`, `crates/sda-core/src/refresh.rs`, `crates/sda-core/tests/refresh_test.rs`, `crates/sda-core/tests/library_test.rs`, `crates/sda-app/src/state/settings.rs`
- Modify: `CLAUDE.md`, `README.md`, `CHANGELOG.md`, `docs/superpowers/specs/2026-11-30-hymnal-libraries-design.md`

**Interfaces:**
- Removes from `library`: `DEFAULT_HYMNS_URL`, `default_hymns_url`, `Config.hymns_url`, `DEFAULT_LIBRARY_NAME`, `default_library`, `default_library_dir`, `hymns_stamp_path`, `legacy_clone_dir`.
- Removes from `refresh`: `register_default_library`, `sync_default`, `load_local`, `load_library`, `default_library_present`, `force_clean`, `force_clean_paths`.

- [ ] **Step 1: Find every user**

```bash
grep -rn "hymns_url\|DEFAULT_HYMNS_URL\|DEFAULT_LIBRARY_NAME\|default_library\b\|default_library_dir\|hymns_stamp_path\|legacy_clone_dir\|register_default_library\|sync_default\|load_local\|load_library\|default_library_present\|force_clean\b\|force_clean_paths" --include='*.rs' crates
```

After Task 4 the app calls none of the `refresh` names. `crates/sda-app/src/state/settings.rs` uses `library::default_library_dir()` to find the data folder. Change it to `library::hymnals_dir()` with the same `.parent()` step.

- [ ] **Step 2: Delete the code and its tests**

Delete the items listed under Interfaces. Delete the tests that cover only them: in `refresh_test.rs` the two `force_clean_paths` tests, the two `register` tests and `sync_default_reports_the_error_text`, and in `library.rs` and `library_test.rs` every assert on `hymns_url` and on the default library. A test that also covers something that stays keeps that part.

Keep the test `an_old_config_loads_and_new_fields_round_trip` from Task 1. It proves that a config that still holds `hymns_url` loads.

`Library.managed_by_git` stays. Its doc already says what it means now.

- [ ] **Step 3: Run the tests**

Run: `cargo test --workspace > /tmp/h7.log 2>&1; grep -E "test result|FAILED|panicked|^error" /tmp/h7.log | sort | uniq -c`
Expected: no `FAILED` and no `error`.

Run the grep of Step 1 again. Expected: no output, apart from the old config text inside the Task 1 test.

- [ ] **Step 4: Update the docs**

`CLAUDE.md`:
- "What this is": hymns come from the hymnal catalog. A catalog index lists the hymnals, the user downloads the ones they want, and each is checked by ETag on boot. Replace the sentence about the `hymns.zip` asset.
- Add `hymnal` to the module list of `crates/sda-core` and `hymnals.rs` to the `msg`, `state` and `view` lists of `crates/sda-app`.
- Releases: the `hymns` job uploads `hymnals.json` and one `<code>.zip` per folder of `assets/hymnals`. Replace the `assets/920` lines. Keep the sentence that the text files are the source and that the converter must not run over them.
- Data flow: boot indexes from disk, then syncs every downloaded hymnal. A first run has no `hymnals` folder. It installs the catalog default for the app language and ends in `HymnalsMsg::Seeded`. Force sync deletes the downloaded hymnals and the cache, never a user folder.
- Conventions, new bullets:
  - A library is a downloaded hymnal or a user folder. A hymnal has a `code` such as `ro_ic`, a language and an abbreviation. The part of the code before `_` is the language code. Library names are unique and a `Hymn` names its library by it.
  - `library::current` gives the library the Present tab browses. An empty search box lists it. A query runs over every library through `Searcher::search_in`, a hit in the current library earns `CURRENT_BONUS`, and the scope switch limits search to it.
  - `refresh::remove` and `force_clean_installed` never touch a library with no code.
  - To add a hymnal: put its text songs in `assets/hymnals/<code>` and add an entry to `assets/hymnals/index.json`. `hymnal_test.rs` checks both.
- The `Config` line: `hymnals_url`, `hymnal` and `hymnal_only` replace `hymns_url`.
- Tests: `hymnals_test.rs` covers the picker, the scope switch and the dialog. The simulator does not see a pick list or a toggler label, so those tests use container ids.
- UI conventions: the Hymnals dialog follows the Bibles dialog and reuses its Download, Remove and license strings.

`README.md`:
- Where it says a full hymnal comes with the app, say that Lumen downloads the hymnal for your language and that more hymnals can be added from the Hymnals dialog.
- The config example shows `hymnals_url` in place of `hymns_url`.

`CHANGELOG.md`: read the top version heading. When `git tag -l <that version>` prints nothing, add these lines to its Hymns section. Else add nothing and tell the owner.

```markdown
- Several hymnals side by side. Open Hymnals in the Present tab to download or remove one.
- Pick the hymnal to browse above the search box. Search covers every hymnal, or only the current one.
- A first run downloads the hymnal for the app language.
```

In the same section, the line that says versions before 2.3.0 find no hymns after their next sync stays true. Leave it.

Spec: nothing to change unless a task reported a ruling that differs from it. Then update the sentence it names.

Doc style: short plain sentences, no parentheses and no dashes in the prose you add.

- [ ] **Step 5: Lint and commit**

```bash
rustfmt --edition 2021 crates/sda-core/src/library.rs crates/sda-core/src/refresh.rs crates/sda-core/tests/refresh_test.rs crates/sda-core/tests/library_test.rs
rustfmt --edition 2024 crates/sda-app/src/state/settings.rs
cargo clippy --workspace --all-targets -- -D warnings
git add crates/sda-core/src/library.rs crates/sda-core/src/refresh.rs crates/sda-core/tests/refresh_test.rs crates/sda-core/tests/library_test.rs crates/sda-app/src/state/settings.rs CLAUDE.md README.md CHANGELOG.md
git commit -m "refactor: drop the single built in hymnal path, document hymnal libraries"
```

---

## Left for the owner

- Start the app and look at the picker row, the scope switch and the Hymnals dialog. No agent launches the app.
- A first run in Romanian downloads the hymnal. A first run in English downloads none and shows the hint. Both need a published release that holds `hymnals.json` and `ro_ic.zip`, so test them against a dry run or a test server by setting `hymnals_url` in the config.
- Run a dry run of the release workflow and check that it uploads `hymnals.json` and `ro_ic.zip`.
- Add further hymnals: a folder of text songs under `assets/hymnals/<code>` and an entry in `index.json`. Set `public_domain` to what you know.
- Move the catalog to its own repo when ready. Only `DEFAULT_HYMNALS_URL` changes.
