//! Bible loader, localized references, verse search, and verse slides.
//!
//! Bibles come from the `bibles` folder of the lumen-assets repository. A
//! file holds 66 books in canon order. A book the version lacks has no
//! chapters and a verse it lacks is an empty string. An extra version with
//! another shape is left out of a slide, see [`same_chapter_shape`].

mod names;
mod reference;

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::fold::fold;
use crate::i18n::Language;
use crate::resolve::{SlideContent, FALLBACK_SPACING};
use crate::theme::{Prop, TextSize, Theme};

pub use names::{EN, IT, RO};
pub use reference::{book_name, format_reference, parse_reference, Reference};

/// One book. A book the version lacks has no chapters. Files of older
/// downloads also carry `abbrev` and `name`, which are ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub chapters: Vec<Vec<String>>,
}

/// A loaded Bible. `code` is the file stem, for example `en_kjv`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bible {
    pub code: String,
    pub books: Vec<Book>,
}

/// How much of the canon a version holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Coverage {
    Full,
    Nt,
    Partial,
    #[serde(other)]
    Other,
}

/// One downloadable version from the library index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    pub code: String,
    pub language: String,
    pub name: String,
    pub abbreviation: String,
    /// `None` when the index does not know.
    #[serde(default)]
    pub public_domain: Option<bool>,
    #[serde(default)]
    pub coverage: Option<Coverage>,
}

/// Address of the version index under `base`.
pub fn index_url(base: &str) -> String {
    format!("{}/index.json", base.trim_end_matches('/'))
}

/// Address of the zip of one version under `base`.
pub fn version_url(base: &str, code: &str) -> String {
    format!("{}/{code}.zip", base.trim_end_matches('/'))
}

/// Parse the index. An entry whose code is not safe as a file name is
/// dropped.
pub fn parse_index(json: &str) -> Result<Vec<VersionInfo>> {
    let all: Vec<VersionInfo> =
        serde_json::from_str(strip_bom(json)).context("bible index json")?;
    Ok(all
        .into_iter()
        .filter(|v| crate::hymnal::safe_code(&v.code))
        .collect())
}

/// True when a verse of `book` has text.
pub fn has_book(bible: &Bible, book: usize) -> bool {
    bible
        .books
        .get(book)
        .is_some_and(|b| b.chapters.iter().flatten().any(|v| !v.is_empty()))
}

/// The first book that has text, or 0.
pub fn first_book(bible: &Bible) -> usize {
    (0..bible.books.len())
        .find(|&b| has_book(bible, b))
        .unwrap_or(0)
}

fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

/// Load one version file. The code is the file stem.
pub fn load(path: &Path) -> Result<Bible> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let books: Vec<Book> = serde_json::from_str(strip_bom(&text))
        .with_context(|| format!("parse {}", path.display()))?;
    let code = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Bible { code, books })
}

/// Verses for a reference as `(number, text)`. The range is clamped to the
/// chapter. A missing book or chapter yields an empty list and an empty
/// verse is left out.
pub fn verses(bible: &Bible, r: &Reference) -> Vec<(u32, String)> {
    let Some(chapter) = bible
        .books
        .get(r.book)
        .and_then(|b| b.chapters.get(r.chapter.checked_sub(1)? as usize))
    else {
        return Vec::new();
    };
    let len = chapter.len() as u32;
    let (start, end) = match r.verses {
        Some((a, b)) => (a.max(1), b.min(len)),
        None => (1, len),
    };
    if start > end {
        return Vec::new();
    }
    (start..=end)
        .map(|n| (n, chapter[(n - 1) as usize].clone()))
        .filter(|(_, t)| !t.is_empty())
        .collect()
}

/// Every chapter and verse number of a book with text in reading order.
fn verses_with_text(
    bible: &Bible,
    book: usize,
) -> impl DoubleEndedIterator<Item = (u32, u32)> + '_ {
    let chapters = bible.books.get(book).map_or(&[][..], |b| &b.chapters[..]);
    chapters.iter().enumerate().flat_map(|(c, chapter)| {
        chapter
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.trim().is_empty())
            .map(move |(v, _)| (c as u32 + 1, v as u32 + 1))
    })
}

/// The nearest verse with text after this one in the same book.
pub fn next_verse(bible: &Bible, book: usize, chapter: u32, verse: u32) -> Option<(u32, u32)> {
    verses_with_text(bible, book).find(|&p| p > (chapter, verse))
}

/// The nearest verse with text before this one in the same book.
pub fn prev_verse(bible: &Bible, book: usize, chapter: u32, verse: u32) -> Option<(u32, u32)> {
    verses_with_text(bible, book)
        .rev()
        .find(|&p| p < (chapter, verse))
}

/// Case and accent insensitive substring search over every verse.
/// Stops after `limit` hits. Each hit is a single verse reference.
pub fn search(bible: &Bible, query: &str, limit: usize) -> Vec<(Reference, String)> {
    let q = fold(query.trim());
    let mut hits = Vec::new();
    if q.is_empty() || limit == 0 {
        return hits;
    }
    // ponytail: linear scan over every verse, build a folded index if it feels slow
    for (bi, book) in bible.books.iter().enumerate() {
        for (ci, chapter) in book.chapters.iter().enumerate() {
            for (vi, verse) in chapter.iter().enumerate() {
                if fold(verse).contains(&q) {
                    let n = vi as u32 + 1;
                    hits.push((
                        Reference {
                            book: bi,
                            chapter: ci as u32 + 1,
                            verses: Some((n, n)),
                        },
                        verse.clone(),
                    ));
                    if hits.len() >= limit {
                        return hits;
                    }
                }
            }
        }
    }
    hits
}

/// The most versions one slide shows.
pub const MAX_VERSIONS: usize = 3;

/// The separator that puts each version on its own line.
pub const SEPARATOR_LINE: &str = "\n";

/// The symbols the operator can pick as a separator.
pub const SEPARATOR_SYMBOLS: [&str; 4] = ["~", "/", "|", "•"];

/// True when `other` can stand next to `main` for the chapter of `r`. Both
/// need the same number of books and the same number of verses in that
/// chapter. A version with other books or another verse split would pair
/// the wrong text by index.
pub fn same_chapter_shape(main: &Bible, other: &Bible, r: &Reference) -> bool {
    let count = |b: &Bible| {
        b.books
            .get(r.book)
            .and_then(|book| book.chapters.get(r.chapter.checked_sub(1)? as usize))
            .map(Vec::len)
    };
    main.books.len() == other.books.len() && count(main) == count(other)
}

/// Join the text of each verse in `primary` with the text of the same
/// verse number in each of `others`. Each version starts on a new line.
/// `separator` is `SEPARATOR_LINE` or a symbol. A symbol and one space lead
/// the line of each following version. A version that lacks a verse is left
/// out for that verse. The verse numbers and their order come from
/// `primary`.
pub fn merge_versions(
    primary: &[(u32, String)],
    others: &[Vec<(u32, String)>],
    separator: &str,
) -> Vec<(u32, String)> {
    let join = if separator == SEPARATOR_LINE {
        SEPARATOR_LINE.to_string()
    } else {
        format!("{SEPARATOR_LINE}{separator} ")
    };
    primary
        .iter()
        .map(|(n, text)| {
            let mut merged = text.clone();
            for other in others {
                if let Some((_, t)) = other.iter().find(|(m, _)| m == n) {
                    merged.push_str(&join);
                    merged.push_str(t);
                }
            }
            (*n, merged)
        })
        .collect()
}

/// Greedy grouping. Adds verses to the current slide while `fits` holds,
/// then starts a new slide. A verse that does not fit alone still takes one
/// slide and shrinks at render time.
pub fn pack_verses(
    verses: &[(u32, String)],
    fits: impl Fn(&[(u32, String)]) -> bool,
) -> Vec<Vec<(u32, String)>> {
    let mut groups: Vec<Vec<(u32, String)>> = Vec::new();
    let mut current: Vec<(u32, String)> = Vec::new();
    for v in verses {
        current.push(v.clone());
        if current.len() > 1 && !fits(&current) {
            let last = current.pop().expect("just pushed");
            groups.push(std::mem::take(&mut current));
            current.push(last);
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

/// Character width as a fraction of the font size. Latin text averages
/// about half the em.
const CHAR_EM: f32 = 0.5;
/// Characters a verse number and its joining space take in front of the
/// text, plus the space between verses.
const NUMBER_CHARS: usize = 3;

/// Estimates whether a group of verses fits a box of `box_pt` points at the
/// theme's smallest verse size, or its fixed size when larger since fixed
/// size verses never shrink. Verses flow into one wrapped paragraph, see
/// `resolve::resolve_verses`. When `stacked`, each verse and each line break
/// inside a verse starts a new line. `box_pt` comes from
/// `resolve::verse_box_pt`.
// ponytail: character count heuristic. Upgrade is a cosmic-text measure
// from sda-render passed as the closure at the call site.
pub fn fits_heuristic(
    theme: &Theme,
    box_pt: (f32, f32),
    stacked: bool,
) -> impl Fn(&[(u32, String)]) -> bool {
    let fixed = match theme.text.size {
        Prop::Set(TextSize::Pt(p)) => p,
        _ => 0.0,
    };
    let size = theme.verses.min_size.max(fixed).max(1.0);
    let spacing = theme.text.line_spacing.resolve(None, FALLBACK_SPACING);
    let numbers = theme.verses.show_numbers;
    let chars_per_line = ((box_pt.0 / (CHAR_EM * size)).floor() as usize).max(1);
    let line_h = size * spacing;
    let rows = move |chars: usize| chars.div_ceil(chars_per_line).max(1);
    move |group: &[(u32, String)]| {
        if stacked {
            let number = if numbers { NUMBER_CHARS } else { 0 };
            let lines: usize = group
                .iter()
                .flat_map(|(_, v)| {
                    v.split('\n')
                        .enumerate()
                        .map(move |(i, seg)| seg.chars().count() + if i == 0 { number } else { 0 })
                })
                .map(rows)
                .sum();
            return lines as f32 * line_h <= box_pt.1;
        }
        let chars: usize = group
            .iter()
            .map(|(_, v)| v.chars().count() + if numbers { NUMBER_CHARS } else { 1 })
            .sum();
        rows(chars) as f32 * line_h <= box_pt.1
    }
}

/// One `SlideContent::Verses` per group. Each slide's reference is its own
/// range, so slide two of John 3:16-21 reads `John 3:19-21`.
pub fn verse_slides(
    r: &Reference,
    groups: &[Vec<(u32, String)>],
    lang: Language,
    stacked: bool,
) -> Vec<SlideContent> {
    groups
        .iter()
        .filter(|g| !g.is_empty())
        .map(|g| {
            let first = g.first().map(|v| v.0).unwrap_or(1);
            let last = g.last().map(|v| v.0).unwrap_or(first);
            let own = Reference {
                book: r.book,
                chapter: r.chapter,
                verses: Some((first, last)),
            };
            SlideContent::Verses {
                reference: format_reference(&own, lang),
                verses: g.clone(),
                stacked,
            }
        })
        .collect()
}
