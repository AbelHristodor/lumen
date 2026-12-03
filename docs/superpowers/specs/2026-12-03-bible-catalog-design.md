# Bible catalog in lumen-assets

Date: 2026-12-03

## Intent

Lumen reads its Bibles from the thiagobodruk/bible repository today. That
repository has about 150 versions and one Romanian version. A church asked
for NTR 2021 and it is not there.

The repository `Beblia/Holy-Bible-XML-Format` holds 1048 versions in more
than 200 languages as XML. We convert all of them once and commit the converted
files to `AbelHristodor/lumen-assets` as our own library. Lumen then reads
Bibles only from lumen-assets.

The owner asked on 2026-12-03 to convert once and to commit the result, so
the library does not depend on the Beblia repository after that day.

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
- After the one conversion nothing in lumen-assets or in Lumen reads the
  Beblia repository.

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
- Bible text committed to the Lumen app repository.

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
- The 1048 converted files are 1.0 GB as zips and about 4 GB as plain
  JSON. The largest zip is 2.1 MB. GitHub refuses a file over 100 MB and a
  push over 2 GB and asks to keep a repository under 5 GB.
- `raw.githubusercontent.com` serves a file of a public repository with an
  ETag and a cache time of five minutes. Lumen reads thiagobodruk that way
  today.
- Lumen downloads a Bible only from the Bibles dialog. It loads every
  `*.json` in the bibles dir except `index.json`.
- Lumen finds a book by its position in the file. It finds a verse by its
  position in the chapter.

## Part 1. lumen-assets

### Layout

- `bibles/index.json` is the catalog. Lumen downloads this file as it is.
- `bibles/<code>.zip` is one Bible. It holds one file `<code>.json`.
- `bibles/languages.json` maps a file name prefix to a language.
- `tools/bibles.py` is the converter. Python 3 with the standard library
  only. It is needed only to add a Bible.
- `tools/test_bibles.py` holds its tests.
- `.github/workflows/bibles.yml` checks the library.

Lumen reads from
`https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles`.
The index is `index.json` under it and a Bible is `<code>.zip`. A push to
`main` is the publish. There are no release files for Bibles and no
publish step.

The zips are committed. They add 1.0 GB to the repository. A zip that is
replaced later stays in the git history.

### One index entry

```json
{
  "code": "ro_ntr",
  "name": "Romanian 2021 (Noua Traducere Românească)",
  "abbreviation": "NTR",
  "language": "Romanian",
  "public_domain": false,
  "copyright": "Biblia, Noua Traducere Românească™ NTR™ Copyright © ...",
  "coverage": "full",
  "source": "Romanian2021Bible.xml"
}
```

- `coverage` is `full` or `nt` or `partial`. `build` sets it. An entry that
  has no zip yet has no `coverage`.
- `source` is the name of the XML file the Bible was made from. It is kept
  as a record and so `discover` knows which files it has seen.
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

`python3 tools/bibles.py discover <xml dir>`

It adds an entry for every file in the folder whose name ends in
`Bible.xml` and that no entry names as `source`. It never changes an entry
that exists. An entry whose source file is not in the folder is fine. It
fails and lists every file whose prefix and stem have no row in
`languages.json`. It always writes the index in one canonical form: indent
2, no ASCII escapes, sorted, one newline at the end.

Rules for a new entry:

- `language` comes from `languages.json`.
- `abbreviation` is what people see on a slide. It is the bible.com short
  name with URL escapes decoded and it may be in any script. The short
  name is the text after the second dot of the last path part of the
  link. Else the version word plus the qualifier. Else it is left empty.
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

### Finishing the index by hand

The builder fills every empty `code` and `abbreviation`. The order of
choice for the version part is a short name the version is known by, then
the year of the edition, then a short word from its name. An abbreviation
left empty becomes the version part in upper case.

The builder gives the owner the full list of codes for Romanian and
Italian and English to read before the push.

### Command `check`

`python3 tools/bibles.py check`

It reads only the repository. It fails when a code does not match the
pattern or repeats, when the language part of a code is not a `code` of
`languages.json`, when a field is missing or empty apart from `copyright`,
when `public_domain` is not true or false or null, when `coverage` is not
one of the three values, when a `source` repeats, when the index is not
sorted, when an entry has no `bibles/<code>.zip` or when a zip in `bibles`
has no entry.

### Command `build`

`python3 tools/bibles.py build <xml dir>`

For every entry that has no `bibles/<code>.zip` or no `coverage` it
converts the source file from the folder, writes the zip into `bibles` and
sets `coverage` in the index. A zip with no `coverage` is what a build that
died half way leaves. Every other entry is left alone and its source file
is not needed. `--all` converts every entry again. An entry with an empty
code or a missing source file fails the build before anything is written.

A zip is byte for byte the same when its input is the same. So entry
times inside the zip are fixed.

Coverage. A book counts when one of its verses has text.

- `full` when all 66 books count.
- `nt` when books 40 to 66 all count and no other book does.
- `partial` in every other case.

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
- A book that holds other books and no chapters is a wrapper. Its inner
  books are read and it is counted in the log. One real file has one.
- A number that is not a whole number or a number that repeats inside its
  parent fails the file. A file with no verse text at all fails. A failed
  file fails the whole build. Nothing is skipped in silence.
- The build prints one summary line per odd case with its count.

### The one conversion

The Beblia checkout of commit `61622da8959f66266a977e50effd9534e9093384`
on this Mac is the input. `build` writes the 1048 zips and they are
committed. The checkout is deleted after the app was checked against the
files. To add a Bible later a person puts its XML file in any folder and
runs `discover` and fills the code and runs `build`.

### Workflow `bibles.yml`

It is named Check Bibles. It runs on a pull request and on a push to
`main` that change `bibles/**` or `tools/**` or the workflow file. It
publishes nothing.

1. Check out lumen-assets.
2. Run `tools/test_bibles.py`.
3. Run `check`.
4. Check out Lumen and run its test `bible_catalog_test` over the checkout.
   The test loads every zip.

The workflow `publish.yml` gets a path filter so it runs only when
`hymnals/**` or its own file changes. Its checkout takes only the
`hymnals` folder so it does not download the Bibles.

The README of lumen-assets gets a Bibles section. It names the source and
says that the copyright of each version belongs to its owner. Its
Publishing section says the hymnal workflow overwrites the hymnal files of
the release and leaves the others.

## Part 2. Lumen

### Core

- `bible::VersionInfo` gains `coverage`. `parse_index` reads the flat list
  of the index. It drops an entry whose code is not safe as a file name,
  the same rule as `hymnal::safe_code`.
- `Config` gains `bibles_url`. Its default is
  `https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles`.
  The index is `index.json` under it and a Bible is `<code>.zip` under it.
- `PIN` and `RAW_BASE` and `version_url` and the built in `public_domain`
  list and the language prefix table go away. `public_domain` comes from
  the index.
- `Book` no longer needs `abbrev` and `name`. A file from thiagobodruk that
  has them still loads. A file from the new catalog loads.
- `bible::verses` leaves out a verse whose text is empty. So a slide and
  the verse list and a merge never show one.
- A download fetches `<code>.zip` and leaves `<code>.json` in the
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
  fields. It loads every zip of `bibles` and checks 66 books and that the
  books with text agree with `coverage`.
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
   finished by hand. Done.
2. lumen-assets: change the commands to the committed layout, run the one
   conversion and commit the 1048 zips. Nothing is pushed.
3. Lumen: the app change on branch `feat/bible-catalog`.
4. Serve the `bibles` folder from this Mac and download `ro_ntr` in the app
   built from the branch. Read John 3 16.
5. The owner reads the codes for Romanian and Italian and English.
6. Open the Lumen pull request. The owner merges it.
7. Push lumen-assets to `main` after the owner says go. That publishes.
   It comes after the merge because the check workflow runs a test that
   the pull request adds.

Released apps keep reading thiagobodruk. Nothing breaks for them. A build
from `main` between step 6 and step 7 shows an error in the Bibles dialog.

## Calls made by the author and not by the owner

- Files are zipped. That cuts the library from about 4 GB to 1.0 GB.
- Lumen reads the committed files through `raw.githubusercontent.com`. So
  there are no release files and no publish step for Bibles.
- The converter stays in the repository so a Bible can be added later.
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
