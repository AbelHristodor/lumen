# Bible catalog in lumen-assets

Date: 2026-12-03

## Intent

Lumen reads its Bibles from the thiagobodruk/bible repository today. That
repository has about 150 versions and one Romanian version. A church asked
for NTR 2021 and it is not there.

The repository `Beblia/Holy-Bible-XML-Format` holds 1048 versions in more
than 200 languages as XML. We convert all of them and host them in
`AbelHristodor/lumen-assets` as our own library. Lumen then reads Bibles
only from lumen-assets, the same way it reads hymnals.

The owner accepted the licensing risk on 2026-12-03. About 105 of the files
state public domain or Creative Commons. The others state a copyright or
state nothing.

## Goals

- Every Beblia version can be downloaded in Lumen. NTR 2021 is one of them.
- A New Testament only version works.
- A version that lacks some verses works.
- A Bible file a user already downloaded keeps working with no action.
- A push to lumen-assets reaches every app with no app release.

## Non goals

- Book names in languages other than English and Italian and Romanian.
- Books outside the 66 book canon.
- Showing the copyright text of a version in the app.
- Checking installed Bibles for a newer file at start. A Bible downloads
  only when the user asks. That stays.
- A binary format. The JSON shape Lumen loads today is kept.
- An app release. This work ends with a merged pull request.

## Anti goals

- A version or a verse dropped in silence.
- A version with unknown license shown as public domain.
- A saved `bible_version` of an existing user that stops loading.
- A Bible push that makes every app download its hymnals again.
- Bible text committed to git in either repository.

## Facts found in research

- Beblia has no license file. It has 1048 XML files in the repository root
  and they total 5.3 GB. The median file is 5 MB and the largest is 22 MB.
- Shape of a file: `bible` then `testament` then `book` then `chapter` then
  `verse`. 19 files have no `testament` level. `book` and `chapter` and
  `verse` carry a `number` attribute. Books use canon numbers 1 to 66. A
  New Testament only file has books 40 to 66.
- A missing verse is stored as an empty `verse` element.
- Files carry no book names and no language code.
- The `bible` element has no fixed attributes. Across the 1048 files it
  uses `translation` and `language` and `name` and `bible` and `title` and
  `status` and `version` and `info` and `Copyright` and `copyright` and
  `site` and `link`. Every file has at least one of the first five.
- 16 files have a `bible` attribute. There `bible` is the display text and
  `translation` holds the copyright text. `IbanBible.xml` is one.
- Some files have two copyright attributes. `Gujarati2016Bible.xml` has
  `status` and `Copyright`.
- 874 files have a `link` to bible.com that ends in the short name such as
  `.../GEN.19.NTR`.
- Nine files were parsed in full. All 1048 headers were read.
- A GitHub release holds at most 1000 files.
- The token of a GitHub workflow may make 1000 requests per hour per
  repository.
- Lumen downloads a Bible only from the Bibles dialog. It loads every
  `*.json` in the bibles dir except `index.json`.
- Lumen finds a book by its position in the file. It finds a verse by its
  position in the chapter.

## Part 1. lumen-assets

### Layout

- `bibles/index.json` is the catalog and is committed. It is the source of
  truth and may be edited by hand.
- `bibles/beblia.pin` holds the Beblia commit that every build reads. The
  first pin is the head of `master` on the day of the build. The tree seen
  in research was `61622da8959f66266a977e50effd9534e9093384`.
- `tools/bibles.py` is the converter. Python 3 with the standard library
  only.
- `tools/test_bibles.py` holds its tests.
- `.github/workflows/bibles.yml` builds and publishes.

### One index entry

```json
{
  "code": "ro_ntr",
  "name": "Romanian 2021 (Noua Traducere Românească)",
  "abbreviation": "NTR",
  "language": "Romanian",
  "public_domain": false,
  "copyright": "Biblia, Noua Traducere Românească™ NTR™ Copyright © ...",
  "source": "Romanian2021Bible.xml",
  "release": "bibles-1"
}
```

- `code` uses only ASCII letters and digits and `_`. The part before the
  first `_` is the language code. Codes are unique.
- `release` names the GitHub release that holds the file. It is set once
  and never changes.
- The index is sorted by `language` and then by `code`.

### Command `discover`

`python3 tools/bibles.py discover <beblia checkout>`

It adds an entry for every XML file that no entry names as `source`. It
never changes an entry that exists. It lists every entry whose source file
is gone and exits with an error in that case.

Rules for a new entry:

- `language` is the leading words of the file name split on capitals.
  `Romanian2021Bible.xml` gives `Romanian`. `AdilabadGondiBible.xml` gives
  `Adilabad Gondi`. The rest of the name before `Bible` is the qualifier,
  `2021` or `NIV` or nothing.
- The language code comes from a table in the script. English is `en` and
  Romanian is `ro` and Italian is `it`. These three are required because
  Lumen has book names for them. The builder fills the table for other
  common languages with their two letter ISO code. A language with no row
  uses its name in lower case letters.
- `abbreviation` is the last dot part of a bible.com `link`. Else the
  qualifier. Else the language code in upper case.
- `code` is the language code plus `_` plus the abbreviation in lower case
  with other characters removed. On a clash the qualifier is appended. On a
  second clash a counter is appended.
- `name` is the first attribute present in this order: `bible` then `title`
  then `name` then `language` then `translation`. The ends are trimmed and
  a trailing ` - No Year` is removed.
- `copyright` joins with one space every attribute present in this order:
  `status` then `Copyright` then `copyright` then `version` then `info`.
  When the file has a `bible` attribute its `translation` is added last. It
  is an empty string when none is present. `site` is ignored.
- `public_domain` is `true` when the copyright text says public domain. It
  is `false` when the text states a copyright or a Creative Commons
  license or reserved rights. Else it is `null`.
- `release` is the first of `bibles-1` and `bibles-2` and so on that has
  fewer than 900 entries.
- Two codes are fixed by a small table so existing users keep them.
  `RomanianBible.xml` is `ro_vdc`. `EnglishKJBible.xml` is `en_kjv`.

### Command `build`

`python3 tools/bibles.py build <beblia checkout> <out dir>`

For every entry it writes `<out>/<release>/<code>.zip` that holds one file
`<code>.json`. It writes `<out>/bibles.json`. That is the index without
`source` and `release` and with a `url` per entry:

`https://github.com/AbelHristodor/lumen-assets/releases/download/<release>/<code>.zip`

A zip is byte for byte the same when its input is the same. So entry
times inside the zip are fixed.

Conversion rules:

- The JSON is an array of exactly 66 books in canon order. A book is
  `{"chapters": [[...]]}`. A chapter is an array of verse strings.
- Book number n sits at index n minus 1. A book the source lacks has
  `"chapters": []`.
- Chapter c sits at index c minus 1 and verse v at index v minus 1. A gap
  is filled with an empty chapter or an empty string.
- Verse text is all text inside the element with runs of white space made
  one space and the ends trimmed.
- A book number outside 1 to 66 is left out and counted in the log.
- A number that is not a whole number or a number that repeats inside its
  parent fails the file. A file with no verse text at all fails. A failed
  file fails the whole build. The builder then adds a rule for that case
  and says so. Nothing is skipped in silence.
- The build prints one summary line per odd case with its count.

### Workflow `bibles.yml`

It runs on a push to `main` that changes `bibles/**` or `tools/**` or the
workflow file. It also runs by hand.

1. Check out lumen-assets.
2. Fetch Beblia at the pin with depth 1.
3. Run `tools/test_bibles.py`.
4. Run `discover`. Fail when it would add an entry. The committed index
   must already be complete for the pin.
5. Run `build`.
6. Check out Lumen and run its test `bible_catalog_test` over the index and
   over the built files.
7. Publish.

Publish rules:

- Each release named in the index is created when it is missing.
- A file goes up only when the release lacks it or holds other bytes. The
  release reports a sha256 digest per file and that is compared.
- A release file that the index no longer lists is deleted.
- `bibles.json` goes to the release `catalog` next to `hymnals.json`. It
  goes up last.
- Publishing can stop on the hourly request limit. It then waits for the
  reset and goes on. A run that died can be started again and goes on
  where it stopped.

The workflow `publish.yml` gets a path filter so it runs only when
`hymnals/**` or its own file changes.

The README of lumen-assets gets a Bibles section. It names the source and
says that the copyright of each version belongs to its owner. Its
Publishing section is corrected. It says today that every push to `main`
publishes the hymnals.

## Part 2. Lumen

### Core

- `bible::VersionInfo` gains `url`. `parse_index` reads the flat list of
  `bibles.json`. It drops an entry whose code is not safe as a file name,
  the same rule as `hymnal::safe_code`.
- The index address is `bibles.json` under `Config.hymnals_url`.
- `PIN` and `RAW_BASE` and `version_url` and the built in `public_domain`
  list and the language prefix table go away. `public_domain` comes from
  the index.
- `Book` no longer needs `abbrev` and `name`. A file from thiagobodruk that
  has them still loads. A file from the new catalog loads.
- `bible::verses` leaves out a verse whose text is empty. So a slide and
  the verse list and a merge never show one.
- A download fetches the zip at `url` and leaves `<code>.json` in the
  bibles dir. A failed download leaves no half file. The stamp file works
  as today.

### App

- The Bibles dialog reads the new index. A saved index in the old shape is
  treated as no index and gives no error.
- The dialog lists the versions of the app language first. It draws at most
  200 rows and then one line that asks to narrow the filter. That is new
  text in all three languages.
- A book with no chapters does not crash anything. Picking it shows an
  empty state. Hiding such books in the book list is the choice of the
  builder.
- An installed file whose code the catalog does not list keeps working and
  is never deleted.

### Tests

Each test fails when its bug is present.

- Core: the new index parses and an unsafe code is dropped.
- Core: a new shape file and the old fixture `bible_mini.json` both load.
- Core: `verses` skips an empty verse and keeps the numbers of the others.
- Core: a New Testament only file answers Matthew 1 1 with its text and
  Genesis 1 1 with nothing.
- Core: the zip download leaves the JSON and no zip and no part file. A
  bad zip leaves nothing. It runs against the local server stub of the
  sync tests.
- Core: `bible_catalog_test` reads the checkout that `LUMEN_ASSETS` names,
  else one beside the repo, and skips with a message when there is none. It
  checks that codes are safe and unique and that every entry has its
  fields. When `LUMEN_BIBLES` names a build output it loads every file and
  checks 66 books and at least one verse with text.
- App: the dialog with 1048 entries draws 200 rows and the hint. A filter
  finds `ro_ntr`.
- Python: one small XML per rule in the conversion list and in the
  discover list.

### Docs

CLAUDE.md and README.md and CHANGELOG.md say where Bibles come from now.

## Order of work

1. lumen-assets: converter and tests and the index and the workflow.
2. Convert all 1048 files on this Mac at the pin. Fix every failure.
3. Put the converted `ro_ntr.json` in the app data folder of this Mac and
   read John 3 16 in the running app.
4. Push lumen-assets to `main` after the owner says go. That publishes.
5. Lumen: the app change on branch `feat/bible-catalog` and a pull request.

Released apps keep reading thiagobodruk. Nothing breaks for them.

## Calls made by the author and not by the owner

- Files are zipped. That cuts the library from about 4 GB to about 1.3 GB.
- Two or more releases hold the files because of the 1000 file limit.
- `name` keeps the Beblia header text. It can be cleaned by hand later.
- Only `ro_vdc` and `en_kjv` keep their old codes. Other old files stay on
  disk and keep working under their old code.
- Creative Commons counts as not public domain for the chip.
- The order of header attributes for `name` and `copyright`.
- The dialog caps the list at 200 rows.
- thiagobodruk is removed from the app and not kept as a second source.

## Left to the builder

- The shape of the Python code and of the Rust download function.
- The language code table beyond the three required rows.
- Whether empty books are hidden in the book list.
- How the workflow waits on the request limit.
