# Accompaniments are release files and not git files

The accompaniments of `ro_ic920` are 921 mp3 files at 3.2 GB. They live as files of a release of lumen-assets named `audio-<code>` with one file per hymn. A small index in git lists them. They are uploaded from a developer machine with `gh release upload`. Release files have no limit on total size or on downloads and one release takes up to 1000 files.

## Considered Options

- **Plain git.** Rejected. GitHub refuses a push over 2 GB and asks for a repo under 1 GB.
- **Git LFS.** Rejected. The free plan gives 10 GB of LFS download per month for the whole account. Three full downloads use it up and GitHub then blocks every download until the next month.
- **One zip per hymnal.** Rejected. A release file must be under 2 GB and a single hymn could not be downloaded on its own.

## Consequences

- The mp3 files have no history. The developer keeps a backup copy.
- A hymnal with more than 1000 accompaniments needs a second release.
- LFS can be added later as a backup with no change to the app.
