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
- Codes keep the form `<lang>_<version>` that Lumen uses today.
- A New Testament only version works and shows only its books.
- A version that lacks some verses works.
- The Bibles dialog flags a version that is New Testament only or
  incomplete.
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
- `bibles/languages.json` maps a file name prefix to a language.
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

- `release` names the GitHub release that holds the file. It is set once
  and never changes.
- The index is sorted by `language` and then by `code`.

### The code system

The owner asked on 2026-12-03 to keep the codes of today.

- A code is `<lang>_<version>` and matches `^[a-z]{2,3}_[a-z0-9]+$`. Codes
  are unique.
- `<lang>` is the two letter ISO 639-1 code of the language. A language
  with no two letter code uses its three letter ISO 639-3 code. This is
  what thiagobodruk does, as in `ro_vdc` and `ckb_okss`.
- `<version>` is the short name of the version in lower case ASCII letters
  and digits, as in `ntr` or `niv` or `rvr1960`.
- A version that thiagobodruk also has keeps the thiagobodruk code. The
  builder matches these by hand for English and Romanian and Italian and
  for any other language where the match is plain. `RomanianBible.xml` is
  `ro_vdc`. `EnglishKJBible.xml` is `en_kjv`.

Facts about the file names:

- The part of a file name before the qualifier has 376 distinct values.
  Many are a plain language such as `Romanian`. Many others hold a script
  or a region or a version word, such as `UyghurCyrillic` and
  `ArabicMorocco` and `GermanLuther` and `EnglishAmplified`.
- 724 files have a bible.com short name. Some of those are not ASCII, such
  as the Amharic and Arabic and Cyrillic ones.
- 182 files have only a qualifier in the file name such as `NIV` or `2021`.
- 142 files have neither.
- Six pairs of files give the same language and short name.

So the codes cannot all come from a rule. The first index is made by rule
and then finished by hand.

### `bibles/languages.json`

A committed table. One row per file name prefix:

```json
{ "GermanLuther": { "code": "de", "language": "German", "version": "luther" } }
```

- `code` is the ISO code. The builder checks every row against the ISO 639
  code tables of SIL and says so in the pull request.
- `language` is the English name people see in the dialog. It keeps a
  script or a region when that tells two entries apart, as in
  `Uyghur Cyrillic`.
- `version` is the version word of the prefix in lower case or is absent.
- English is `en` and Romanian is `ro` and Italian is `it`. Lumen has book
  names for these three.
- A key may also be a prefix plus its qualifier, such as `Greek1550`. That
  row wins over the row of the plain prefix. 20 prefixes hold files in
  more than one language. `Greek` holds Modern Greek and Koine files. The
  plain row fits the file with no qualifier and each other file of another
  language gets its own row.
- `MoldovianCyrillic` and `MoldovianLatin` are Gagauz, `gag`. The text of
  the files showed that.

### Command `discover`

`python3 tools/bibles.py discover <beblia checkout>`

It adds an entry for every XML file that no entry names as `source`. It
never changes an entry that exists. It fails and lists every entry whose
source file is gone. It fails and lists every file whose prefix has no row
in `languages.json`.

Rules for a new entry:

- `language` comes from `languages.json`.
- `abbreviation` is what people see on a slide. It is the bible.com short
  name with URL escapes decoded and it may be in any script. Else the
  version word plus the qualifier. Else it is left empty.
- The version part of `code` is the first of these that has a letter or a
  digit once it is lower case with all but ASCII letters and digits
  removed: the bible.com short name, then the version word plus the
  qualifier. When neither gives one the code is left empty. When the code
  is taken the qualifier is appended. When that is taken too the code is
  left empty.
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

### Finishing the index by hand

The builder fills every empty `code` and `abbreviation`. The order of
choice for the version part is a short name the version is known by, then
the year of the edition, then a short word from its name. An abbreviation
left empty becomes the version part in upper case.

The builder gives the owner the full list of codes for Romanian and
Italian and English to read before the push.

### Command `check`

`python3 tools/bibles.py check`

It needs no Beblia checkout. It fails when a code does not match the
pattern or repeats, when the language part of a code is not a `code` of
`languages.json`, when a field is missing or empty apart from `copyright`,
when a `source` repeats, when a release has more than 900 entries or when
the index is not sorted. `build` runs it first.

### Command `build`

`python3 tools/bibles.py build <beblia checkout> <out dir> [--base-url URL]`

`--base-url` replaces the GitHub address in every `url`. It serves a check
against a local server.

For every entry it writes `<out>/<release>/<code>.zip` that holds one file
`<code>.json`. It writes `<out>/bibles.json`. That is the index without
`source` and `release` and with a `url` per entry:

`https://github.com/AbelHristodor/lumen-assets/releases/download/<release>/<code>.zip`

Each entry of `bibles.json` also gets `coverage`. A book counts when one
of its verses has text.

- `full` when all 66 books count.
- `nt` when books 40 to 66 all count and no other book does.
- `partial` in every other case.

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

- `bible::VersionInfo` gains `url` and `coverage`. `parse_index` reads the flat list of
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
- A row of the dialog shows a chip for coverage. `nt` reads New Testament
  and `partial` reads Incomplete. `full` shows no chip. That is new text in
  all three languages. An entry with no `coverage` shows no chip.
- The book list shows only the books the main version has. A reference
  typed for a book it lacks finds nothing and shows the empty state.
- With more than one version selected the main version drives the books.
  An extra version is shown for a chapter when it has that chapter with
  the same number of verses as the main version. That is the rule of
  today. Inside such a chapter a verse the extra lacks is left out for
  that extra and the others still show. An extra that lacks the book or
  the chapter is left out and the slide shows the versions that have it.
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
- App: a row with `nt` shows the New Testament chip and a row with `full`
  shows none.
- App: with a New Testament only main version the book list starts at
  Matthew and has 27 books.
- Core: a full main version with a New Testament only extra gives a
  Genesis slide with the main text alone and a Matthew slide with both.
- Core: an extra that lacks one verse of a chapter is left out for that
  verse only.
- Python: one small XML per rule in the conversion list and in the
  discover list. One case per coverage value. One case per failure of
  `check`.

### Docs

CLAUDE.md and README.md and CHANGELOG.md say where Bibles come from now.

## Order of work

1. lumen-assets: converter and tests and the language table and the index
   finished by hand and the workflow. Nothing is pushed.
2. Convert all 1048 files on this Mac at the pin. Fix every failure.
3. Lumen: the app change on branch `feat/bible-catalog`.
4. Serve the converted files from this Mac and download `ro_ntr` in the
   app built from the branch. Read John 3 16.
5. The owner reads the codes for Romanian and Italian and English.
6. Open the Lumen pull request. The owner merges it.
7. Push lumen-assets to `main` after the owner says go. That publishes.
   It comes after the merge because the workflow runs a test that the
   pull request adds.

Released apps keep reading thiagobodruk. Nothing breaks for them. A build
from `main` between step 6 and step 7 shows an error in the Bibles dialog.

## Calls made by the author and not by the owner

- Files are zipped. That cuts the library from about 4 GB to about 1.3 GB.
- Two or more releases hold the files because of the 1000 file limit.
- `name` keeps the Beblia header text. It can be cleaned by hand later.
- An old file whose version got another code stays on disk and keeps
  working under its old code.
- Coverage looks at books only. A version that has every book and lacks
  some verses counts as `full`.
- An extra version still needs the same verse count in a chapter as the
  main version. Another count often means another verse numbering and the
  texts would pair wrong.
- Creative Commons counts as not public domain for the chip.
- The order of header attributes for `name` and `copyright`.
- The dialog caps the list at 200 rows.
- thiagobodruk is removed from the app and not kept as a second source.

## Left to the builder

- The shape of the Python code and of the Rust download function.
- How the workflow waits on the request limit.
