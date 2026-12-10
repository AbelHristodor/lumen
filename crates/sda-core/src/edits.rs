//! Local fixes of hymn texts. A downloaded hymnal is replaced on every
//! update, so a fix never goes into the hymn file. It is a text song under
//! the edits folder that wins over its source.

use crate::hymnal::safe_code;
use crate::library::Library;
use crate::model::Hymn;
use crate::songtxt::{self, Section, Song};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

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

/// Why a save was refused. The number is the index of the slide in
/// `Hymn.slides`.
#[derive(Debug, Clone, PartialEq)]
pub enum SaveError {
    Empty(usize),
    /// A typed line reads back as a label, a header or a repeat mark.
    Structure(usize),
    Io(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Empty(i) => write!(f, "slide {i} is empty"),
            SaveError::Structure(i) => {
                write!(f, "slide {i} has a line the song format reads as a mark")
            }
            SaveError::Io(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for SaveError {}

/// Folder name of a library under the edits folder.
pub fn key(lib: &Library) -> String {
    match &lib.code {
        Some(code) if safe_code(code) => code.clone(),
        // Sha256 gives the same name on every run and every platform.
        _ => {
            let hash = Sha256::digest(folder_id(&lib.path, cfg!(windows)).as_bytes());
            let hex: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
            format!("folder-{hex}")
        }
    }
}

/// The text a user folder key hashes, so one folder gives one key. Windows
/// rules treat both slashes as one and ignore case. A trailing separator
/// is dropped under both rules.
pub fn folder_id(path: &str, windows: bool) -> String {
    if windows {
        let path = path.replace('/', "\\").to_lowercase();
        path.trim_end_matches('\\').to_string()
    } else {
        path.trim_end_matches('/').to_string()
    }
}

/// The fix file of `hymn`. `None` when the hymn is not under its library.
pub fn fix_path(edits: &Path, lib: &Library, hymn: &Path) -> Option<PathBuf> {
    let rel = hymn.strip_prefix(&lib.path).ok()?;
    let plain = rel.components().all(|c| matches!(c, Component::Normal(_)));
    if !plain || rel.as_os_str().is_empty() {
        return None;
    }
    Some(edits.join(key(lib)).join(rel).with_extension("txt"))
}

/// The fix file of `hymn`: `linked` when the overlay linked one, else its
/// own place.
fn fix_file(edits: &Path, lib: &Library, hymn: &Path, linked: Option<&Path>) -> Option<PathBuf> {
    linked
        .map(Path::to_path_buf)
        .or_else(|| fix_path(edits, lib, hymn))
}

/// The draft of `hymn`: from its fix when one exists and fits the hymn,
/// else from its source. `linked` is the fix the overlay used, see
/// `overlay`.
pub fn load(
    edits: &Path,
    lib: &Library,
    hymn: &Hymn,
    linked: Option<&Path>,
) -> anyhow::Result<Draft> {
    let fix = fix_file(edits, lib, &hymn.path, linked)
        .filter(|p| p.exists())
        .filter(|p| read_fix(p).is_some_and(|song| fits(p, &song, hymn)));
    let text_source = fix.as_deref().or(is_txt(&hymn.path).then_some(&*hymn.path));
    let mut song = match text_source {
        Some(path) => {
            let mut song = songtxt::parse(&songtxt::decode(&std::fs::read(path)?));
            // The reader shows a slide that repeats the title as the title slide.
            if songtxt::repeats_title(&song, &hymn.title) {
                song.sections[0].slides.remove(0);
                song.sections.retain(|s| !s.slides.is_empty());
            }
            song
        }
        // A pptx: its first slide is the title slide.
        None => Song {
            sections: vec![Section {
                label: None,
                slides: hymn
                    .slides
                    .iter()
                    .skip(1)
                    .map(|s| lines(&s.plain_text()))
                    .collect(),
            }],
            ..Song::default()
        },
    };
    song.title = hymn.title.clone();
    song.number = hymn.number.clone();
    let count: usize = song.sections.iter().map(|s| s.slides.len()).sum();
    let box_of = std::iter::once(None).chain((0..count).map(Some)).collect();
    Ok(Draft { song, box_of })
}

pub fn boxes(draft: &Draft) -> Vec<EditBox> {
    draft
        .song
        .sections
        .iter()
        .flat_map(|s| {
            s.slides.iter().map(|lines| EditBox {
                label: s.label.clone(),
                text: lines.join("\n"),
            })
        })
        .collect()
}

/// Put the texts of the boxes into the draft. Drops empty lines.
pub fn apply(draft: &mut Draft, texts: &[String]) -> Result<(), SaveError> {
    let new: Vec<Vec<String>> = (0..boxes(draft).len())
        .map(|b| lines(texts.get(b).map_or("", String::as_str)))
        .collect();
    if let Some(b) = new.iter().position(Vec::is_empty) {
        return Err(SaveError::Empty(slide_of(draft, b)));
    }
    let slides = draft
        .song
        .sections
        .iter_mut()
        .flat_map(|s| s.slides.iter_mut());
    for (slide, lines) in slides.zip(new) {
        *slide = lines;
    }
    Ok(())
}

/// Check by reading back, then write through a temp file and a rename.
/// A `linked` fix in another place is deleted after, so one fix is left.
pub fn save(
    edits: &Path,
    lib: &Library,
    hymn: &Hymn,
    draft: &Draft,
    linked: Option<&Path>,
) -> Result<(), SaveError> {
    let path = fix_path(edits, lib, &hymn.path)
        .ok_or_else(|| SaveError::Io(format!("{} is not in its library", hymn.path.display())))?;
    let boxes = boxes(draft);
    // A mark in the middle of a box reads as text today but turns into
    // structure once an edit moves it to the top.
    if let Some(b) = boxes
        .iter()
        .position(|b| b.text.lines().any(songtxt::is_mark))
    {
        return Err(SaveError::Structure(slide_of(draft, b)));
    }
    let song = Song {
        title: hymn.title.clone(),
        number: hymn.number.clone(),
        ..draft.song.clone()
    };
    let text = songtxt::write(&song);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    // The reader collapses spaces and takes a missing number from the file
    // name. The fix has the stem of its source, so both infer the same.
    let norm = |t: Option<&str>| t.map(songtxt::normalize);
    let back = songtxt::extract_text(&text, stem)
        .filter(|b| songtxt::normalize(&b.title) == songtxt::normalize(&hymn.title))
        .filter(|b| {
            hymn.number.is_none() || norm(b.number.as_deref()) == norm(hymn.number.as_deref())
        })
        .ok_or(SaveError::Structure(0))?;
    // A slide with no box must read back as the hymn shows it now.
    let want: Vec<_> = (0..hymn.slides.len())
        .map(|i| match draft.box_of.get(i) {
            Some(Some(b)) => boxes.get(*b).map(|b| (b.label.clone(), b.text.clone())),
            _ => Some((hymn.slides[i].label.clone(), plain(&hymn.slides[i]))),
        })
        .collect();
    let got: Vec<_> = back
        .slides
        .iter()
        .map(|s| Some((s.label.clone(), plain(s))))
        .collect();
    let count = want.len().max(got.len());
    if let Some(i) = (0..count).find(|&i| want.get(i) != got.get(i)) {
        return Err(SaveError::Structure(i.min(want.len().saturating_sub(1))));
    }
    crate::store::text_save(&path, &text).map_err(|e| SaveError::Io(format!("{e:#}")))?;
    match linked.filter(|old| *old != path) {
        Some(old) => remove(old)
            .map(|_| ())
            .map_err(|e| SaveError::Io(format!("{}: {e}", old.display()))),
        None => Ok(()),
    }
}

/// Delete the fix, the `linked` one when the overlay linked one. True when
/// one existed.
pub fn reset(
    edits: &Path,
    lib: &Library,
    hymn: &Path,
    linked: Option<&Path>,
) -> std::io::Result<bool> {
    match fix_file(edits, lib, hymn, linked) {
        Some(path) => remove(&path),
        None => Ok(false),
    }
}

/// Delete `path`. True when it existed.
fn remove(path: &Path) -> std::io::Result<bool> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Put the fixes over the slides of `hymns`. Gives the source path of each
/// hymn that got one with the fix file it got, which is not its own place
/// after a relink. Run it after the index cache is written, so a Reset
/// brings the hymnal text back.
pub fn overlay(
    hymns: &mut [Hymn],
    libraries: &[Library],
    edits: &Path,
) -> HashMap<PathBuf, PathBuf> {
    let mut edited = HashMap::new();
    if !edits.is_dir() {
        return edited;
    }
    for lib in libraries.iter().filter(|l| l.enabled) {
        let mut fixes: Vec<PathBuf> = WalkDir::new(edits.join(key(lib)))
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file() && is_txt(e.path()))
            .map(walkdir::DirEntry::into_path)
            .collect();
        if fixes.is_empty() {
            continue;
        }
        fixes.sort();
        let mine: Vec<usize> = (0..hymns.len())
            .filter(|&i| hymns[i].library == lib.name)
            .collect();
        let by_fix: HashMap<PathBuf, usize> = mine
            .iter()
            .filter_map(|&i| Some((fix_path(edits, lib, &hymns[i].path)?, i)))
            .collect();
        let (direct, loose): (Vec<_>, Vec<_>) =
            fixes.into_iter().partition(|f| by_fix.contains_key(f));
        for fix in &direct {
            if let Some(song) = read_fix(fix) {
                put(&mut hymns[by_fix[fix]], fix, song, &mut edited);
            }
        }
        // A fix whose hymn moved links by number and title, never to a hymn
        // that has its own fix. Several fixes for one hymn are as unclear as
        // several hymns for one fix, so both cases leave it alone.
        let taken: HashSet<usize> = direct.iter().map(|f| by_fix[f]).collect();
        let mut links: HashMap<usize, Vec<_>> = HashMap::new();
        for fix in loose {
            // `extract` guesses a missing title from the file name or the
            // first line, so the relink reads the headers as written.
            let Ok(bytes) = std::fs::read(&fix) else {
                continue;
            };
            let head = songtxt::parse(&songtxt::decode(&bytes));
            if head.title.is_empty() {
                log::debug!("fix {} has no title to link by", fix.display());
                continue;
            }
            let found: Vec<usize> = mine
                .iter()
                .copied()
                .filter(|&i| hymns[i].number == head.number && hymns[i].title == head.title)
                .collect();
            let Some(song) = read_fix(&fix) else { continue };
            match found[..] {
                [i] if !taken.contains(&i) => links.entry(i).or_default().push((fix, song)),
                _ => log::debug!("fix {} links to no single hymn", fix.display()),
            }
        }
        for (i, mut found) in links {
            if found.len() == 1 {
                let (fix, song) = found.remove(0);
                put(&mut hymns[i], &fix, song, &mut edited);
            } else {
                log::warn!("{} fixes link to {}", found.len(), hymns[i].path.display());
            }
        }
    }
    edited
}

fn read_fix(fix: &Path) -> Option<crate::model::ParsedSong> {
    songtxt::extract(fix)
        .inspect_err(|e| log::warn!("skip fix {}: {e:#}", fix.display()))
        .ok()
}

fn put(
    hymn: &mut Hymn,
    fix: &Path,
    song: crate::model::ParsedSong,
    edited: &mut HashMap<PathBuf, PathBuf>,
) {
    if !fits(fix, &song, hymn) {
        return;
    }
    hymn.slides = song.slides;
    edited.insert(hymn.path.clone(), fix.to_path_buf());
}

/// True when the fix has as many slides as the hymn. The overlay and the
/// editor both use it, so they never disagree on whether a fix counts.
fn fits(fix: &Path, song: &crate::model::ParsedSong, hymn: &Hymn) -> bool {
    let fits = song.slides.len() == hymn.slides.len();
    if !fits {
        log::warn!(
            "skip fix {}: {} slides, the hymn has {}",
            fix.display(),
            song.slides.len(),
            hymn.slides.len()
        );
    }
    fits
}

/// True when editing would lose something of the source. A text song
/// with chords loses them, since the reader drops chords and the fix is
/// written from what it read.
pub fn lossy(hymn: &Hymn) -> bool {
    is_txt(&hymn.path)
        && std::fs::read(&hymn.path).is_ok_and(|b| songtxt::has_chords(&songtxt::decode(&b)))
}

fn is_txt(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
}

/// The lines of a box as the reader stores them: spaces collapsed and no
/// empty line.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(songtxt::normalize)
        .filter(|l| !l.is_empty())
        .collect()
}

/// The text of a slide with its lines as the reader keeps them.
fn plain(slide: &crate::model::Slide) -> String {
    lines(&slide.plain_text()).join("\n")
}

/// The slide index of box `b`.
fn slide_of(draft: &Draft, b: usize) -> usize {
    draft
        .box_of
        .iter()
        .position(|x| *x == Some(b))
        .unwrap_or(b + 1)
}
