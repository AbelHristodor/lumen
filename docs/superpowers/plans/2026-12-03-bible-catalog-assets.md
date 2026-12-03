# Bible Catalog Assets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** lumen-assets converts every Beblia XML Bible to a zipped JSON file and publishes all of them plus an index as release files.

**Architecture:** One Python script holds pure functions for conversion and index rules and a thin command line over them. A committed index is the source of truth. A workflow fetches Beblia at a pinned commit and builds and publishes. No Bible text is committed.

**Tech Stack:** Python 3 standard library only. `unittest`. GitHub Actions. The `gh` command line.

**Spec:** `docs/superpowers/specs/2026-12-03-bible-catalog-design.md` in the Lumen repo. Read Part 1 before any task.

**Repo:** `/Users/abelor/projects/lumen-assets` on a new branch `bibles`. Never push. Never touch `/Users/abelor/projects/lumen`.

## Global Constraints

- Python 3 standard library only. No pip installs.
- A code matches `^[a-z]{2,3}_[a-z0-9]+$` and is unique.
- A release holds at most 900 entries of the index.
- Bible text is never committed. `bibles/index.json` and `bibles/languages.json` and `bibles/beblia.pin` are the only data files in git.
- A failed file fails the whole build. Nothing is skipped in silence.
- A zip is byte for byte the same for the same input on the same machine.
- Each test fails when its bug is present and does not restate the code.
- Run tests with `python3 -m unittest discover -s tools -p 'test_*.py' -v` from the repo root.
- Commit after each task with a message in the style of the repo.

## Review Focus

- A source file that starts with a byte order mark still converts. Test in Task 1.
- A verse that holds only spaces or a no break space counts as empty. Test in Task 1.
- A bible.com link whose short name is URL escaped once or twice decodes to the real letters. Test in Task 2.
- A publish that died half way goes on and uploads only what is missing. Test in Task 3.
- A real file with a verse number such as `1-2` or a repeated number. Found only by Task 5 over all 1048 files.

---

### Task 1: Convert one file

**Files:**
- Create: `tools/bibles.py`
- Test: `tools/test_bibles.py`

**Interfaces:**
- Produces:
  - `class ConvertError(Exception)`
  - `convert(path) -> tuple[list[list[list[str]]], dict[str, int]]`. The first value is 66 books. A book is a list of chapters and a chapter is a list of verse strings. The second value counts odd cases by name.
  - `coverage(books) -> str` gives `full` or `nt` or `partial`.
  - `zip_bytes(code: str, books) -> bytes`

- [ ] **Step 1: Write the failing tests**

Each test writes a small XML to a temp file. Use a helper `xml(body, wrap=True)` that wraps `body` in `<bible><testament>` unless `wrap` is false.

```python
def test_book_lands_at_its_canon_index(self):
    books, _ = convert(xml('<book number="40"><chapter number="1"><verse number="1">a</verse></chapter></book>'))
    self.assertEqual(len(books), 66)
    self.assertEqual(books[39], [["a"]])
    self.assertEqual(books[0], [])

def test_gaps_are_filled(self):
    books, _ = convert(xml('<book number="1"><chapter number="2"><verse number="3">c</verse></chapter></book>'))
    self.assertEqual(books[0], [[], ["", "", "c"]])

def test_text_is_joined_and_trimmed(self):
    books, _ = convert(xml('<book number="1"><chapter number="1"><verse number="1">  a\n <i>b</i>\u00a0c </verse></chapter></book>'))
    self.assertEqual(books[0][0][0], "a b c")

def test_blank_verse_is_empty(self):
    books, _ = convert(xml('<book number="1"><chapter number="1"><verse number="1">\u00a0 </verse><verse number="2">b</verse></chapter></book>'))
    self.assertEqual(books[0][0], ["", "b"])

def test_file_without_testament_level_converts(self):  # wrap=False
def test_file_with_byte_order_mark_converts(self):     # b"\xef\xbb\xbf" + bytes

def test_book_outside_the_canon_is_left_out_and_counted(self):
    books, odd = convert(xml(GEN_1_1 + '<book number="67"><chapter number="1"><verse number="1">x</verse></chapter></book>'))
    self.assertEqual(odd["books_outside_canon"], 1)

def test_bad_numbers_fail(self):
    # verse number "1-2", verse number "x", two verses numbered 1,
    # two chapters numbered 1, two books numbered 1: each raises ConvertError
    # and the message names the file.

def test_file_with_no_text_fails(self):

def test_coverage(self):
    self.assertEqual(coverage(books_with(range(1, 67))), "full")
    self.assertEqual(coverage(books_with(range(40, 67))), "nt")
    self.assertEqual(coverage(books_with(range(40, 66))), "partial")
    self.assertEqual(coverage(books_with([19] + list(range(40, 67)))), "partial")
    # a book whose every verse is "" does not count
    self.assertEqual(coverage(books_with(range(1, 67), empty=[1])), "partial")

def test_zip_holds_one_json_and_is_stable(self):
    books = books_with([1])
    a = zip_bytes("ro_x", books)
    self.assertEqual(a, zip_bytes("ro_x", books))
    z = zipfile.ZipFile(io.BytesIO(a))
    self.assertEqual(z.namelist(), ["ro_x.json"])
    data = json.loads(z.read("ro_x.json"))
    self.assertEqual(len(data), 66)
    self.assertEqual(set(data[0]), {"chapters"})
```

- [ ] **Step 2: Run the tests and see them fail on the missing module**

- [ ] **Step 3: Implement**

`convert` reads with `xml.etree.ElementTree`. It walks every `book` element under the root at any depth. Text of a verse is `" ".join("".join(v.itertext()).split())`.

`zip_bytes` writes the JSON with `ensure_ascii=False` and `separators=(",", ":")`. The zip entry is a `ZipInfo` named `<code>.json` with `date_time=(1980, 1, 1, 0, 0, 0)` and `compress_type=ZIP_DEFLATED` and `external_attr=0o644 << 16`. Compress level is 9.

- [ ] **Step 4: Run the tests and see them pass**

- [ ] **Step 5: Commit**

---

### Task 2: Index rules

**Files:**
- Modify: `tools/bibles.py`
- Modify: `tools/test_bibles.py`

**Interfaces:**
- Produces:
  - `split_name(filename: str) -> tuple[str, str]` gives prefix and qualifier.
  - `read_header(path) -> dict[str, str]` gives the attributes of the `bible` element. It must not read the whole file.
  - `short_name(link: str) -> str` gives the bible.com short name or `""`.
  - `license_flag(text: str) -> bool | None`
  - `propose(filename: str, attrs: dict, languages: dict, index: list[dict]) -> dict` gives a new entry. `index` is the entries so far and gives the taken codes and the release counts.
  - `check(index: list[dict], languages: dict) -> list[str]` gives one message per problem.
- `languages` has the shape of `bibles/languages.json` in the spec.

- [ ] **Step 1: Write the failing tests**

```python
def test_split_name(self):
    self.assertEqual(split_name("Romanian2021Bible.xml"), ("Romanian", "2021"))
    self.assertEqual(split_name("RomanianBible.xml"), ("Romanian", ""))
    self.assertEqual(split_name("EnglishNIVBible.xml"), ("English", "NIV"))
    self.assertEqual(split_name("AdilabadGondiBible.xml"), ("AdilabadGondi", ""))
    self.assertEqual(split_name("RomaniCHERGASHBible.xml"), ("Romani", "CHERGASH"))
    self.assertEqual(split_name("GermanLuther1912Bible.xml"), ("GermanLuther", "1912"))

def test_short_name(self):
    self.assertEqual(short_name("https://www.bible.com/bible/126/GEN.19.NTR"), "NTR")
    self.assertEqual(short_name("https://www.bible.com/bible/1/GEN.1.%D0%91%D0%91%D0%9B"), "ББЛ")
    self.assertEqual(short_name("https://www.bible.com/bible/1/GEN.1.%25D0%2591"), "Б")
    self.assertEqual(short_name("https://biblehub.com/cro/acts/4.htm"), "")
    self.assertEqual(short_name("Cant Find"), "")

def test_license_flag(self):
    self.assertIs(license_flag("Public Domain"), True)
    self.assertIs(license_flag("© 2021 Biblica, Inc. All rights reserved"), False)
    self.assertIs(license_flag("Licensed under Creative Commons Attribution"), False)
    self.assertIs(license_flag("Copyright 1998 X"), False)
    self.assertIs(license_flag("Bible Society of Ethiopia"), None)
    self.assertIs(license_flag(""), None)

LANGS = {"Romanian": {"code": "ro", "language": "Romanian"},
         "GermanLuther": {"code": "de", "language": "German", "version": "luther"},
         "Amharic": {"code": "am", "language": "Amharic"}}

def test_propose_from_bible_com(self):
    e = propose("Romanian2021Bible.xml",
                {"language": "Romanian 2021 (Noua Traducere Românească)",
                 "status": "Copyright © 2021 Biblica, Inc.",
                 "link": "https://www.bible.com/bible/126/GEN.19.NTR"}, LANGS, [])
    self.assertEqual((e["code"], e["abbreviation"], e["language"]), ("ro_ntr", "NTR", "Romanian"))
    self.assertEqual(e["name"], "Romanian 2021 (Noua Traducere Românească)")
    self.assertEqual(e["public_domain"], False)
    self.assertEqual((e["source"], e["release"]), ("Romanian2021Bible.xml", "bibles-1"))

def test_propose_from_version_word_and_qualifier(self):
    e = propose("GermanLuther1912Bible.xml", {"translation": "German Luther 1912"}, LANGS, [])
    self.assertEqual((e["code"], e["abbreviation"]), ("de_luther1912", "luther1912"))

def test_propose_keeps_a_native_short_name_and_leaves_the_code_empty(self):
    e = propose("AmharicBible.xml", {"translation": "Amharic", "link": "https://www.bible.com/bible/1/GEN.1.አማ"}, LANGS, [])
    self.assertEqual((e["code"], e["abbreviation"]), ("", "አማ"))

def test_propose_on_a_taken_code_appends_the_qualifier_then_gives_up(self):
    taken = [{"code": "ro_ntr", "release": "bibles-1"}]
    attrs = {"language": "x", "link": "https://www.bible.com/bible/1/GEN.1.NTR"}
    self.assertEqual(propose("Romanian2016Bible.xml", attrs, LANGS, taken)["code"], "ro_ntr2016")
    taken.append({"code": "ro_ntr2016", "release": "bibles-1"})
    self.assertEqual(propose("Romanian2016Bible.xml", attrs, LANGS, taken)["code"], "")

def test_propose_fixed_codes(self):
    langs = LANGS | {"English": {"code": "en", "language": "English"}}
    self.assertEqual(propose("RomanianBible.xml", {"translation": "x"}, langs, [])["code"], "ro_vdc")
    self.assertEqual(propose("EnglishKJBible.xml", {"translation": "x"}, langs, [])["code"], "en_kjv")

def test_propose_name_and_copyright_order(self):
    e = propose("RomanianBible.xml", {"bible": "Iban (Bup Kudus)", "translation": "© 2011 BSM",
                                      "status": "S", "info": "I"}, LANGS, [])
    self.assertEqual(e["name"], "Iban (Bup Kudus)")
    self.assertEqual(e["copyright"], "S I © 2011 BSM")
    e = propose("RomanianBible.xml", {"translation": "Gondi - No Year"}, LANGS, [])
    self.assertEqual((e["name"], e["copyright"]), ("Gondi", ""))

def test_propose_fills_a_release_to_900_then_opens_the_next(self):
    full = [{"code": f"ro_a{i}", "release": "bibles-1"} for i in range(900)]
    self.assertEqual(propose("Romanian2021Bible.xml", {"language": "x"}, LANGS, full)["release"], "bibles-2")

def test_propose_unknown_prefix_raises_key_error(self):

def test_check(self):
    good = {"code": "ro_ntr", "name": "n", "abbreviation": "NTR", "language": "Romanian",
            "public_domain": None, "copyright": "", "source": "a.xml", "release": "bibles-1"}
    self.assertEqual(check([good], LANGS), [])
    # one message each for: code "ro-ntr", code "", code "xx_ntr" with xx not
    # in the table, a repeated code, a repeated source, an empty name, an
    # empty abbreviation, a missing key, 901 entries in one release, two
    # entries out of order by language then code.
```

- [ ] **Step 2: Run the tests and see them fail**

- [ ] **Step 3: Implement**

`read_header` uses `ET.iterparse(path, events=("start",))` and returns at the first element. The fixed codes are a dict in the script from source file name to code.

- [ ] **Step 4: Run the tests and see them pass**

- [ ] **Step 5: Commit**

---

### Task 3: Commands and publish

**Files:**
- Modify: `tools/bibles.py`
- Modify: `tools/test_bibles.py`

**Interfaces:**
- Consumes: everything from Task 1 and Task 2.
- Produces:
  - `plan_publish(local: dict[str, str], remote: dict[str, str]) -> tuple[list[str], list[str]]`. Both map file name to sha256 hex. It gives the names to upload and the names to delete, each sorted.
  - `discover(beblia_dir, repo_dir) -> int` gives the count of entries added.
  - `build(beblia_dir, out_dir, repo_dir, base_url) -> None`
  - Command line: `discover <beblia>`, `check`, `build <beblia> <out> [--base-url URL]`, `publish <out>`. The repo dir is the parent of `tools`. The default base URL is `https://github.com/AbelHristodor/lumen-assets/releases/download`.

- [ ] **Step 1: Write the failing tests**

```python
def test_plan_publish(self):
    up, gone = plan_publish({"a.zip": "1", "b.zip": "2", "c.zip": "3"},
                            {"a.zip": "1", "b.zip": "9", "old.zip": "4"})
    self.assertEqual((up, gone), (["b.zip", "c.zip"], ["old.zip"]))

def test_discover_adds_only_new_files_and_keeps_entries(self):
    # temp repo with bibles/languages.json and an index holding one hand
    # edited entry for Romanian2021Bible.xml whose name is "Edited".
    # temp beblia dir with Romanian2021Bible.xml and RomanianBible.xml.
    # discover returns 1. The index has 2 entries sorted by language then
    # code. The edited entry is unchanged.

def test_discover_fails_on_a_missing_source_and_on_an_unknown_prefix(self):
    # each raises SystemExit and the message names the file

def test_build_writes_zips_and_the_public_index(self):
    # index with one entry ro_ntr in bibles-1 over a one verse XML.
    # build(..., base_url="http://h/x")
    # out/bibles-1/ro_ntr.zip exists and holds ro_ntr.json
    # out/bibles.json is a list of one entry with
    #   url == "http://h/x/bibles-1/ro_ntr.zip", coverage == "partial"
    #   and no "source" key and no "release" key.

def test_build_refuses_an_index_that_fails_check(self):
    # an entry with code "" raises SystemExit and writes nothing
```

- [ ] **Step 2: Run the tests and see them fail**

- [ ] **Step 3: Implement the commands**

`build` runs `check` first. It prints one line per odd case with its total over all files. It prints the name of a file before it raises on it.

`publish <out>` does this with `gh` through `subprocess`:

1. For each folder `bibles-N` under `out`: create the release when `gh release view` fails. Title `Bibles N`. Notes `Lumen downloads its Bibles from here.`
2. Read the remote files with `gh api --paginate repos/{owner}/{repo}/releases/<id>/assets`. The `digest` field reads `sha256:<hex>`.
3. Upload what `plan_publish` names in groups of 20 with `gh release upload <tag> ... --clobber`. Delete what it names with `gh release delete-asset <tag> <name> --yes`.
4. Last, upload `bibles.json` to the release `catalog` with `--clobber`.

Every `gh` call goes through one helper. When stderr mentions a rate limit the helper reads `gh api rate_limit --jq .resources.core.reset` and sleeps until then plus 5 seconds and tries again. Any other failure is tried 3 times and then raises.

- [ ] **Step 4: Run the tests and see them pass**

- [ ] **Step 5: Commit**

---

### Task 4: Fetch Beblia and write the language table

**Files:**
- Create: `bibles/beblia.pin`
- Create: `bibles/languages.json`

**Interfaces:**
- Produces: a Beblia checkout at `/private/var/folders/6k/qdk93cgj6c72gc1zjmnd29nr0000gq/T/opencode/beblia` and the table that `propose` reads.

- [ ] **Step 1: Fetch Beblia at the head of `master` with depth 1 into the folder above.** Write the commit sha and a newline to `bibles/beblia.pin`. Expected: 1048 files that end in `Bible.xml` in the root.

- [ ] **Step 2: List the distinct prefixes with `split_name`.** Expected: 376.

- [ ] **Step 3: Download the SIL code table** from `https://iso639-3.sil.org/sites/iso639-3/files/downloads/iso-639-3.tab` into the temp folder. It is not committed.

- [ ] **Step 4: Write `bibles/languages.json` with one row per prefix.** `code` is the two letter code from the `Part1` column when the language has one and else the three letter `Id`. `language` is the English name with a script or region kept when it tells entries apart. `version` is the version word in lower case when the prefix holds one, as in `GermanLuther` and `EnglishAmplified` and `FrenchDarby`. Required rows: `English` is `en`. `Romanian` is `ro`. `Italian` is `it`. Changed during the build: the Moldovian files are Gagauz, `gag`. A key may be a prefix plus its qualifier and that row wins, see the spec.

- [ ] **Step 5: Verify with a throwaway script.** Every prefix has a row. Every `code` is an `Id` or a `Part1` of the SIL table. A row uses a three letter code only when its SIL line has an empty `Part1`. Print the rows where the SIL reference name and `language` share no word and check each of those by hand. Put the script output in the task report.

- [ ] **Step 6: Commit the pin and the table.**

---

### Task 5: Build the index over the real files

**Files:**
- Create: `bibles/index.json`
- Modify: `tools/bibles.py` and `tools/test_bibles.py` only when a real file needs a new rule

**Interfaces:**
- Consumes: the checkout and the table of Task 4.
- Produces: a complete index and a full build in `/private/var/folders/6k/qdk93cgj6c72gc1zjmnd29nr0000gq/T/opencode/bibles-out`.

- [ ] **Step 1: Run `python3 tools/bibles.py discover <beblia>`.** Expected: 1048 entries. Report how many have an empty code.

- [ ] **Step 2: Fill every empty `code` and `abbreviation` by hand.** Follow "Finishing the index by hand" in the spec. Where thiagobodruk has the same version use its code. The thiagobodruk codes are listed in `/Users/abelor/Library/Application Support/org.hymnal.HymnFinder/bibles/index.json`. Do this for English and Romanian and Italian and wherever the match is plain.

- [ ] **Step 3: Run `python3 tools/bibles.py check`.** Expected: no output and exit 0.

- [ ] **Step 4: Run the build over all files.**

Run: `python3 tools/bibles.py build <beblia> <bibles-out> --base-url http://127.0.0.1:8765`
Expected: 1048 zips and `bibles.json`.

When a file fails, read the file and find the cause. Add a rule to `convert` with a test that fails without it. Say in the report which files needed which rule. Never skip a file.

- [ ] **Step 5: Check the result against real data.**

- `ro_ntr.json` has John 3 16 at `[42]["chapters"][2][15]` and it starts with `Fiindcă atât de mult a iubit Dumnezeu lumea`.
- `ro_vdc.json` has 31102 verses with text.
- Print the count per coverage value.
- Print the total size of the zips.

- [ ] **Step 6: Write the list of codes with name for English and Romanian and Italian to `/private/var/folders/6k/qdk93cgj6c72gc1zjmnd29nr0000gq/T/opencode/codes-en-ro-it.txt`.** The owner reads it before the push.

- [ ] **Step 7: Commit the index and any rule change.** The build output is not committed.

---

### Task 6: Workflow and README

**Files:**
- Create: `.github/workflows/bibles.yml`
- Modify: `.github/workflows/publish.yml`
- Modify: `README.md`
- Modify: `.gitattributes`

- [ ] **Step 1: Write `bibles.yml`.**

- Name `Publish Bibles`. Runs on a push to `main` with paths `bibles/**` and `tools/**` and `.github/workflows/bibles.yml`. Runs on `workflow_dispatch`.
- `permissions: contents: write`. `concurrency: group: bibles`. `timeout-minutes: 300`.
- Steps on `ubuntu-latest` in this order:
  1. `actions/checkout@v4`.
  2. Fetch Beblia into `beblia`: `git init`, add the remote `https://github.com/Beblia/Holy-Bible-XML-Format`, `git fetch --depth 1 origin "$(cat bibles/beblia.pin)"`, `git checkout FETCH_HEAD`.
  3. Run the unit tests.
  4. Run `discover beblia` and then `git diff --exit-code bibles/index.json`.
  5. Run `build beblia out`.
  6. Check out `AbelHristodor/lumen` into `lumen` and set up Rust with `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2` on workspace `lumen`. Run `cargo test -p sda-core --test bible_catalog_test` in `lumen` with `LUMEN_ASSETS=${{ github.workspace }}` and `LUMEN_BIBLES=${{ github.workspace }}/out`.
  7. Run `publish out` with `GH_TOKEN: ${{ github.token }}`.

- [ ] **Step 2: Add a path filter to `publish.yml`.** The push trigger gets `paths: ['hymnals/**', '.github/workflows/publish.yml']`.

- [ ] **Step 3: Add `bibles/** text eol=lf` and `tools/** text eol=lf` to `.gitattributes`.**

- [ ] **Step 4: Update `README.md`.** Fix the Publishing section so it says a push that changes `hymnals` publishes the hymnals. Add a Bibles section with the layout and the code system and the three commands and how to add a version and how to move the pin. It names Beblia as the source and says the copyright of each version belongs to its owner.

- [ ] **Step 5: Check both workflow files parse.**

Run: `ruby -ryaml -e 'ARGV.each { |f| YAML.load_file(f) }; puts "ok"' .github/workflows/bibles.yml .github/workflows/publish.yml`
Expected: `ok`

- [ ] **Step 6: Run all unit tests and commit.**

---

### Task 7: Commit the library

The owner asked on 2026-12-03 to convert once and commit the Bibles, so the library does not depend on Beblia. The spec was changed. Read its sections Layout, One index entry, Command `discover`, Command `check`, Command `build`, The one conversion and Workflow `bibles.yml`. They replace what Tasks 3 and 6 built for releases.

**Files:**
- Modify: `tools/bibles.py`, `tools/test_bibles.py`
- Modify: `bibles/index.json`
- Create: `bibles/<code>.zip`, 1048 files
- Delete: `bibles/beblia.pin`
- Modify: `.github/workflows/bibles.yml`, `.github/workflows/publish.yml`, `README.md`, `.gitattributes`

**Interfaces:**
- Produces:
  - `build(xml_dir, repo_dir, all=False) -> None` writes `bibles/<code>.zip` and sets `coverage` in the index.
  - `check(index: list[dict], languages: dict, zips: set[str]) -> list[str]`. `zips` is the set of zip file names in `bibles`.
  - Command line: `discover <xml dir>`, `check`, `build <xml dir> [--all]`.
- Removed: `publish`, `plan_publish`, `wanted_files`, the `gh` helper, the `release` field and the 900 rule, `--base-url`, `url`, the output `bibles.json`, and every test of those.

- [ ] **Step 1: Write the failing tests**

```python
def test_build_writes_the_zip_into_bibles_and_sets_coverage(self):
    # temp repo with one entry ro_ntr without coverage, temp xml dir with its source.
    # build(xml, repo): repo/bibles/ro_ntr.zip holds ro_ntr.json.
    # The index entry now has coverage "partial". No bibles.json anywhere.

def test_build_leaves_an_entry_that_has_its_zip(self):
    # entry with an existing zip whose bytes are b"keep" and no source file.
    # build(xml, repo) does not raise and the zip still reads b"keep".
    # build(xml, repo, all=True) raises SystemExit that names the missing source.

def test_build_fails_before_it_writes_anything(self):
    # two entries without zip: the first converts fine, the second has no source file.
    # SystemExit, and no zip exists for the first either.
    # Same for an entry with an empty code.

def test_discover_accepts_an_entry_whose_source_is_not_in_the_folder(self):
    # index with an entry for A.xml, folder holds only RomanianBible.xml.
    # discover returns 1 and the old entry is unchanged.

def test_propose_has_no_release(self):
    self.assertNotIn("release", propose("Romanian2021Bible.xml", {"language": "x"}, LANGS, []))

def test_check_files_and_coverage(self):
    good = {..., "coverage": "full", "source": "a.xml"}   # no release key
    self.assertEqual(check([good], LANGS, {"ro_ntr.zip"}), [])
    # one message each for: coverage missing, coverage "ot", no zip for the
    # entry, a zip "xx_old.zip" with no entry.
```

Change the old tests that pass two arguments to `check` and that expect `release`.

- [ ] **Step 2: Run the tests and see them fail**

- [ ] **Step 3: Change the script.** Remove everything in the Removed list. `discover` no longer fails on a source that is gone.

- [ ] **Step 4: Run the tests and see them pass**

- [ ] **Step 5: Fix `.gitattributes` before any zip is added.** Task 6 wrote `bibles/** text eol=lf`. That rule would treat a zip as text. Replace it with `bibles/*.json text eol=lf` and add `*.zip binary`.

- [ ] **Step 6: Run the one conversion.**

Remove `release` from every entry of `bibles/index.json` with a throwaway script. Then run `python3 tools/bibles.py build /private/var/folders/6k/qdk93cgj6c72gc1zjmnd29nr0000gq/T/opencode/beblia`.
Expected: 1048 zips in `bibles/` and `coverage` on every entry. The counts are 682 `full`, 319 `nt`, 47 `partial`.

- [ ] **Step 7: Prove the conversion did not change.** The earlier build is in `/private/var/folders/6k/qdk93cgj6c72gc1zjmnd29nr0000gq/T/opencode/bibles-out/bibles-1` and `bibles-2`. Compare the sha256 of every new zip with the old zip of the same name. Expected: 1048 equal. Then run `python3 tools/bibles.py check`. Expected: no output.

- [ ] **Step 8: Delete `bibles/beblia.pin`. Rewrite `bibles.yml`** as the spec says: name `Check Bibles`, on `pull_request` and on push to `main` with the three paths, `permissions: contents: read`, steps: checkout, unit tests, `check`, check out `AbelHristodor/lumen` into `lumen` with the Rust setup of `publish.yml`, run `cargo test -p sda-core --test bible_catalog_test` in `lumen` with `LUMEN_ASSETS=${{ github.workspace }}`.

- [ ] **Step 9: In `publish.yml` give the first checkout `sparse-checkout: hymnals`.** Check both files parse with the `ruby` command of Task 6.

- [ ] **Step 10: Update `README.md`.** The Bibles section describes the committed layout, the address Lumen reads, the three commands and how to add a Bible. It no longer speaks of releases, a pin or a publish step for Bibles.

- [ ] **Step 11: Commit.** One commit for the code and the workflows and the README. One commit for the index and the 1048 zips. Check with `git diff --cached --stat` that no other file is in the second commit and that `git check-attr -a bibles/ro_ntr.zip` says binary.

---

## After the tasks

The push to `main` publishes, because Lumen reads the committed files. It happens only after the owner says go and after the Lumen pull request of the app plan is merged, because the check workflow runs a test that the app plan adds. The push is about 1 GB.
