//! One time tool. Converts a folder of pptx hymns to text songs.
//! The files in `hymnals/ro_ic920` of the lumen-assets repo were fixed by
//! hand after the run, so never write its output over them.
//! Usage: cargo run -p sda-core --example convert_hymnal -- <pptx dir> <out dir>

use sda_core::model::{ParsedSong, Slide};
use sda_core::songtxt::{parse, write, Section, Song};
use std::path::Path;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/356.pptx");
const FIXTURE_START: &str = "Title: Ca un cerb setos de ape\nNumber: 356\n\n[Verse 1]\nCa un cerb setos de ape,\nDupă Tine eu suspin,\nVreau să-Ți fiu tot mai aproape,\nȚie, Doamne, să mă-nchin!\n\n[Chorus]\nScutul meu, tăria mea,\n";

/// What starts a slide.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Verse(String),
    Chorus,
    Plain,
}

/// Chrome of the pptx reader plus the footer, which is misspelled on a
/// few slides. Its year gives it away. The `Imnul 150` marker sits only on
/// the title slide, and one lyric starts with that word, so it stays.
fn is_chrome(line: &str) -> bool {
    line.ends_with("2013") || (sda_core::pptx::is_chrome(line) && !line.starts_with("Imnul"))
}

/// One line as the text file holds it: single spaces, comma letters, no
/// `continuare1.` marker.
fn clean(line: &str) -> String {
    let line: String = line
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .map(|c| match c {
            'ţ' => 'ț',
            'ş' => 'ș',
            'Ţ' => 'Ț',
            'Ş' => 'Ș',
            c => c,
        })
        .collect();
    if !line.to_lowercase().starts_with("continuare") {
        return line;
    }
    line["continuare".len()..]
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
        .trim_start()
        .to_string()
}

/// Split `12. words` or `12 . words` into the number and the words.
fn verse_number(line: &str) -> Option<(&str, &str)> {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = line[digits..].trim_start().strip_prefix('.')?.trim_start();
    (digits > 0 && !rest.is_empty()).then(|| (&line[..digits], rest))
}

/// The words after a refrain marker such as `R.`, `R .` or `Refren:`.
fn refrain(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("Refren")
        .or_else(|| line.strip_prefix('R'))?;
    Some(rest.trim_start().strip_prefix(['.', ':'])?.trim_start())
}

/// The cleaned lines of a slide that are not empty.
fn lines(slide: &Slide) -> Vec<String> {
    slide
        .boxes
        .iter()
        .flat_map(|b| b.paragraphs.iter())
        .map(|p| clean(&p.runs.iter().map(|r| r.text.as_str()).collect::<String>()))
        .filter(|l| !l.is_empty())
        .collect()
}

/// Every line of the title slide that is not chrome, joined by one space.
/// Some hymns split the title over two lines. The `Imnul 150` marker is
/// chrome here. A song with no such line keeps the title the reader picked.
fn title(parsed: &ParsedSong) -> String {
    let first = parsed.slides.first().map(lines).unwrap_or_default();
    let title = first
        .iter()
        .filter(|l| !sda_core::pptx::is_chrome(l))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if title.is_empty() {
        clean(&parsed.title)
    } else {
        title
    }
}

/// The song of one pptx hymn. The flag is true when a verse number split
/// a slide in two.
fn convert(parsed: &ParsedSong) -> (Song, bool) {
    let mut split = false;
    let mut slides: Vec<(Kind, Vec<String>)> = Vec::new();
    for slide in parsed.slides.iter().skip(1) {
        let lines = lines(slide).into_iter().filter(|l| !is_chrome(l));
        let mut current: Option<(Kind, Vec<String>)> = None;
        for (i, line) in lines.enumerate() {
            let start = match (verse_number(&line), refrain(&line)) {
                (Some((n, rest)), _) => Some((Kind::Verse(n.to_string()), rest)),
                (None, Some(rest)) => Some((Kind::Chorus, rest)),
                (None, None) => None,
            };
            match (start, &mut current) {
                (Some((kind, rest)), _) => {
                    split |= i > 0 && kind != Kind::Chorus;
                    slides.extend(current.take());
                    let first = Some(rest.to_string()).filter(|r| !r.is_empty());
                    current = Some((kind, first.into_iter().collect()));
                }
                (None, Some((_, lines))) => lines.push(line),
                (None, None) => current = Some((Kind::Plain, vec![line])),
            }
        }
        slides.extend(current);
    }

    let mut song = Song {
        title: title(parsed),
        number: parsed.number.clone(),
        sections: Vec::new(),
    };
    for (kind, lines) in slides.into_iter().filter(|(_, l)| !l.is_empty()) {
        let label = match kind {
            Kind::Verse(n) => Some(format!("Verse {n}")),
            Kind::Chorus => Some("Chorus".to_string()),
            Kind::Plain => None,
        };
        if label.is_some() || song.sections.is_empty() {
            song.sections.push(Section {
                label,
                slides: Vec::new(),
            });
        }
        if let Some(section) = song.sections.last_mut() {
            section.slides.push(lines);
        }
    }
    (song, split)
}

/// Verse numbers of a song in file order.
fn verses(song: &Song) -> Vec<String> {
    song.sections
        .iter()
        .filter_map(|s| s.label.as_deref()?.strip_prefix("Verse "))
        .map(str::to_string)
        .collect()
}

fn main() -> anyhow::Result<()> {
    let (start, _) = convert(&sda_core::pptx::extract(Path::new(FIXTURE))?);
    anyhow::ensure!(
        write(&start).starts_with(FIXTURE_START),
        "the fixture check failed"
    );

    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(
        args.len() == 3,
        "usage: convert_hymnal <pptx dir> <out dir>"
    );
    let (src, out) = (Path::new(&args[1]), Path::new(&args[2]));
    let mut paths: Vec<_> = walkdir::WalkDir::new(src)
        .into_iter()
        .filter_map(Result::ok)
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|e| e == "pptx"))
        .collect();
    paths.sort();

    let heads = [
        "no numbered verse",
        "verse numbers not 1 to n",
        "slide split at a verse number",
        "title joined from several lines",
    ];
    let mut report: [Vec<String>; 4] = Default::default();
    let mut chorus = 0;
    for path in &paths {
        let parsed = sda_core::pptx::extract(path)?;
        let (song, split) = convert(&parsed);
        let joined = song.title != clean(&parsed.title);
        let text = write(&song);
        anyhow::ensure!(
            parse(&text) == song,
            "{} does not read back the same",
            path.display()
        );
        let found = verses(&song);
        let in_order = found
            .iter()
            .enumerate()
            .all(|(i, n)| *n == (i + 1).to_string());
        chorus += usize::from(
            song.sections
                .iter()
                .any(|s| s.label.as_deref() == Some("Chorus")),
        );
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        for (list, on) in report
            .iter_mut()
            .zip([found.is_empty(), !in_order, split, joined])
        {
            if on {
                list.push(name.to_string());
            }
        }
        let dest = out.join(path.strip_prefix(src)?).with_extension("txt");
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(dest, text)?;
    }
    println!("{} hymns, {chorus} with a chorus", paths.len());
    for (head, list) in heads.iter().zip(&report) {
        println!("{head}: {} {}", list.len(), list.join(" "));
    }
    Ok(())
}
