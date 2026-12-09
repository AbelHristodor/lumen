//! Plain text songs, one song per file. This is the format FreeShow and
//! ProPresenter exchange. The reader is tolerant and the writer is strict.

use crate::fold::fold;
use crate::model::{Paragraph, ParsedSong, Run, Slide, TextBox};
use crate::pptx::hymn_number_from_stem;
use anyhow::Context;
use std::path::Path;

/// A song as its text file describes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub number: Option<String>,
    pub sections: Vec<Section>,
}

/// Slides that share one label. Each slide is its lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Section {
    pub label: Option<String>,
    pub slides: Vec<Vec<String>>,
}

/// Words that name a section when they stand alone at the top of a block.
const KNOWN_LABELS: [&str; 19] = [
    "verse",
    "chorus",
    "pre-chorus",
    "prechorus",
    "bridge",
    "intro",
    "outro",
    "interlude",
    "instrumental",
    "tag",
    "ending",
    "refrain",
    "strofa",
    "strofe",
    "refren",
    "cor",
    "final",
    "ritornello",
    "ponte",
];

/// Metadata keys other tools write. Only title and number are kept.
const META_KEYS: [&str; 8] = [
    "title",
    "number",
    "author",
    "artist",
    "copyright",
    "ccli",
    "key",
    "notes",
];

/// Bytes of a text file as a string. Handles a byte order mark for UTF-8
/// and UTF-16. Anything else is read as UTF-8 with bad bytes replaced.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |big: bool| {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs
            .iter()
            .map(|p| {
                if big {
                    u16::from_be_bytes(*p)
                } else {
                    u16::from_le_bytes(*p)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Read a song. Never fails. Text with no lyric line gives no sections.
pub fn parse(text: &str) -> Song {
    let text = text
        .replace("\r\n", "\n")
        .replace(['\r', '\u{000B}', '\u{2028}', '\u{2029}'], "\n");
    let mut song = Song::default();
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut block: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = normalize(raw);
        if line.is_empty() {
            if !block.is_empty() {
                blocks.push(std::mem::take(&mut block));
            }
            continue;
        }
        match key_value(&line, '=') {
            Some((k, v)) if META_KEYS.contains(&k.as_str()) => set_meta(&mut song, &k, v),
            _ => block.push(line),
        }
    }
    if !block.is_empty() {
        blocks.push(block);
    }

    // Every line needs a key and a colon. One known key makes it a header.
    let header = blocks.first().is_some_and(|b| {
        let keyed = |l: &String| l.split_once(':').is_some_and(|(k, _)| !k.trim().is_empty());
        let known =
            |l: &String| key_value(l, ':').is_some_and(|(k, _)| META_KEYS.contains(&k.as_str()));
        b.iter().all(keyed) && b.iter().any(known)
    });
    if header {
        for line in blocks.remove(0) {
            if let Some((k, v)) = key_value(&line, ':') {
                set_meta(&mut song, &k, v);
            }
        }
    }

    // A web address on the last line, then a copyright block, are not lyrics.
    if let Some(last) = blocks.last_mut() {
        let web = last.last().is_some_and(|l| {
            let l = l.to_lowercase();
            l.starts_with("http://") || l.starts_with("https://") || l.starts_with("www.")
        });
        if web {
            last.pop();
        }
        if last.is_empty() {
            blocks.pop();
        }
    }
    if blocks.len() > 1 && blocks.last().is_some_and(|b| is_footer(b)) {
        blocks.pop();
    }

    for block in &blocks {
        let mut slide: Vec<String> = Vec::new();
        for (i, line) in block.iter().enumerate() {
            if let Some(name) = label(line, i == 0) {
                push_slide(&mut song.sections, &mut slide);
                song.sections.push(Section {
                    label: Some(name),
                    slides: Vec::new(),
                });
                continue;
            }
            let lyric = strip_chords(line);
            if !lyric.is_empty() {
                slide.push(lyric);
            }
        }
        push_slide(&mut song.sections, &mut slide);
    }
    song.sections.retain(|s| !s.slides.is_empty());

    // A first slide that only repeats the title is a title slide.
    if repeats_title(&song, &song.title) {
        song.sections[0].slides.remove(0);
        song.sections.retain(|s| !s.slides.is_empty());
    }
    song
}

/// True when the first slide only repeats `title` and another slide
/// follows. The reader then makes it the title slide.
pub fn repeats_title(song: &Song, title: &str) -> bool {
    let total: usize = song.sections.iter().map(|s| s.slides.len()).sum();
    let first = song.sections.first().and_then(|s| s.slides.first());
    first.is_some_and(|f| f.len() == 1 && !title.is_empty() && fold(&f[0]) == fold(title))
        && total > 1
}

/// True when `line` reads as a label at the top of a block, as a header
/// line or as a repeat mark.
pub fn is_mark(line: &str) -> bool {
    let meta = |sep| key_value(line, sep).is_some_and(|(k, _)| META_KEYS.contains(&k.as_str()));
    label(line, true).is_some() || meta(':') || meta('=') || repeat(line).is_some()
}

/// True when a line of `text` holds a chord that the reader drops.
pub fn has_chords(text: &str) -> bool {
    text.lines().any(|l| strip_chords(l) != normalize(l))
}

/// A line as the reader keeps it: no space at the ends and every run of
/// white space, tabs and no break spaces too, made one space.
pub fn normalize(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Write a song in the strict form: header, bracket labels, one blank line
/// between slides.
/// `parse` reads the text back as the same song when no lyric line looks
/// like a label and every section after the first has a label.
pub fn write(song: &Song) -> String {
    let mut out = String::new();
    if !song.title.is_empty() {
        out += &format!("Title: {}\n", song.title);
    }
    if let Some(n) = &song.number {
        out += &format!("Number: {n}\n");
    }
    for section in &song.sections {
        for (i, slide) in section.slides.iter().enumerate() {
            out.push('\n');
            if let (0, Some(l)) = (i, &section.label) {
                out += &format!("[{l}]\n");
            }
            for line in slide {
                out += line;
                out.push('\n');
            }
        }
    }
    out
}

/// Read a text song file into slides. Slide 0 is a title slide. No style
/// is set, so the theme decides the look. A file with no lyric line is an
/// error.
pub fn extract(path: &Path) -> anyhow::Result<ParsedSong> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let Some(parsed) = extract_text(&decode(&bytes), stem) else {
        anyhow::bail!("no lyrics in {}", path.display());
    };
    Ok(parsed)
}

/// `extract` on text in memory. `stem` is the file name with no extension.
/// `None` when the text has no lyric line.
pub fn extract_text(text: &str, stem: &str) -> Option<ParsedSong> {
    let song = parse(text);
    let (stem_number, name) = split_stem(stem);
    let first = song.sections.first()?.slides.first()?.first()?;
    let title = [song.title.as_str(), name, first.as_str()]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or_default()
        .to_string();
    // A first slide that only repeats the title is the title slide.
    let skip = usize::from(repeats_title(&song, &title));
    let mut slides = vec![slide(std::slice::from_ref(&title), None)];
    let lyrics = song
        .sections
        .iter()
        .flat_map(|s| s.slides.iter().map(move |lines| (lines, &s.label)));
    for (lines, label) in lyrics.skip(skip) {
        slides.push(slide(lines, label.clone()));
    }
    Some(ParsedSong {
        number: song.number.or(stem_number),
        title,
        slides,
    })
}

/// Split a file stem into a hymn number and a name. `150 Cerul` gives
/// `150` and `Cerul`. A stem that does not start with a digit is all name.
fn split_stem(stem: &str) -> (Option<String>, &str) {
    if !stem.starts_with(|c: char| c.is_ascii_digit()) {
        return (None, stem);
    }
    let (head, rest) = stem.split_once(' ').unwrap_or((stem, ""));
    (Some(hymn_number_from_stem(head)), rest.trim())
}

/// One slide with one box, one paragraph per line and no style.
fn slide(lines: &[String], label: Option<String>) -> Slide {
    let paragraphs = lines
        .iter()
        .map(|line| Paragraph {
            align: None,
            line_spacing: None,
            runs: vec![Run {
                text: line.clone(),
                ..Run::default()
            }],
        })
        .collect();
    Slide {
        label,
        boxes: vec![TextBox {
            frame: None,
            paragraphs,
        }],
        ..Slide::default()
    }
}

fn set_meta(song: &mut Song, key: &str, value: &str) {
    match key {
        "title" => song.title = value.to_string(),
        "number" => song.number = Some(value.to_string()),
        _ => {}
    }
}

/// Split `Key: Value` or `Key=Value`. The key is one word of letters and
/// comes back in lower case. The value is not empty.
fn key_value(line: &str, sep: char) -> Option<(String, &str)> {
    let (k, v) = line.split_once(sep)?;
    let (k, v) = (k.trim(), v.trim());
    if k.is_empty() || v.is_empty() || !k.chars().all(char::is_alphabetic) {
        return None;
    }
    Some((k.to_lowercase(), v))
}

fn is_footer(block: &[String]) -> bool {
    let first = block[0].to_lowercase();
    let all = block.join(" ").to_lowercase();
    first.starts_with('©')
        || first.starts_with("copyright")
        || all.contains("songselect")
        || (all.contains("ccli") && all.chars().any(|c| c.is_ascii_digit()))
}

/// The section name when `line` is a label. A bracket label counts on any
/// line. A known word, with or without a colon, counts only at the top of
/// a block.
fn label(line: &str, top: bool) -> Option<String> {
    if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
        let inner = inner.trim();
        let plain = !inner.is_empty() && !inner.contains(['[', ']']);
        return (plain && !is_chord(inner)).then(|| inner.to_string());
    }
    if !top {
        return None;
    }
    let name = line.trim_end_matches(':').trim_end();
    let mut words = name.split_whitespace();
    let first = fold(words.next()?);
    let counter = match words.next() {
        None => true,
        Some(n) => n.chars().all(char::is_alphanumeric) && n.chars().any(|c| c.is_ascii_digit()),
    };
    let known = KNOWN_LABELS.contains(&first.as_str()) && counter && words.next().is_none();
    known.then(|| name.to_string())
}

/// End the slide in progress and add it to the last section. A last line
/// `x2` to `x9` repeats the slide that many times.
fn push_slide(sections: &mut Vec<Section>, slide: &mut Vec<String>) {
    let mut lines = std::mem::take(slide);
    let times = lines.last().and_then(|l| repeat(l));
    if times.is_some() {
        lines.pop();
    }
    if lines.is_empty() {
        return;
    }
    if sections.is_empty() {
        sections.push(Section::default());
    }
    if let Some(section) = sections.last_mut() {
        for _ in 0..times.unwrap_or(1) {
            section.slides.push(lines.clone());
        }
    }
}

/// The count of a repeat mark `x2` to `x9`.
fn repeat(line: &str) -> Option<usize> {
    line.strip_prefix(['x', 'X'])
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (2..=9).contains(n))
}

/// Remove chords in brackets such as `[G]` and `[D/F#]`. Other brackets
/// stay. Spaces are collapsed, so a line of chords only comes back empty.
fn strip_chords(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(len) = rest[open..].find(']') else {
            break;
        };
        out.push_str(&rest[..open]);
        if !is_chord(&rest[open + 1..open + len]) {
            out.push_str(&rest[open..=open + len]);
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    normalize(&out)
}

/// True for a chord name such as `G`, `Am7`, `F#sus4` or `D/F#`.
fn is_chord(s: &str) -> bool {
    fn after_note(s: &str) -> Option<&str> {
        let rest = s.strip_prefix(['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'])?;
        Some(rest.strip_prefix(['#', 'b']).unwrap_or(rest))
    }
    let (main, bass) = match s.split_once('/') {
        Some((m, b)) => (m, Some(b)),
        None => (s, None),
    };
    let Some(mut quality) = after_note(main) else {
        return false;
    };
    while !quality.is_empty() {
        let word = ["maj", "min", "dim", "aug", "sus", "add", "m", "M"]
            .iter()
            .find_map(|w| quality.strip_prefix(w));
        let digit = quality.strip_prefix(|c: char| c.is_ascii_digit() || "+-#b".contains(c));
        match word.or(digit) {
            Some(rest) => quality = rest,
            None => return false,
        }
    }
    bass.is_none_or(|b| after_note(b) == Some(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "Title: Cerul, pământul\nNumber: 150\n\n[Verse 1]\nCerul, pământul se vor topi!\nÎn veci Cuvântul, în veci Cuvântul,\nÎn veci Cuvântul nu va pieri!\n";

    fn lines(song: &Song) -> Vec<&str> {
        song.sections
            .iter()
            .flat_map(|s| s.slides.iter().flatten())
            .map(String::as_str)
            .collect()
    }

    #[test]
    fn example_parses_and_round_trips() {
        let song = parse(EXAMPLE);
        assert_eq!(song.title, "Cerul, pământul");
        assert_eq!(song.number.as_deref(), Some("150"));
        assert_eq!(song.sections.len(), 1);
        assert_eq!(song.sections[0].label.as_deref(), Some("Verse 1"));
        assert_eq!(song.sections[0].slides.len(), 1);
        assert_eq!(song.sections[0].slides[0].len(), 3);
        assert_eq!(write(&song), EXAMPLE);
    }

    #[test]
    fn three_sections_round_trip() {
        let song = Song {
            title: "T".into(),
            number: Some("7".into()),
            sections: vec![
                Section {
                    label: Some("Verse 1".into()),
                    slides: vec![vec!["a".into(), "b".into()], vec!["c".into()]],
                },
                Section {
                    label: Some("Chorus".into()),
                    slides: vec![vec!["d".into()]],
                },
                Section {
                    label: Some("Verse 2".into()),
                    slides: vec![vec!["e".into()]],
                },
            ],
        };
        assert_eq!(parse(&write(&song)), song);
    }

    #[test]
    fn labels_in_three_styles() {
        let song = parse("[Strofa 1]\na\n\nVerse 2:\nb\n\nRefren\nc\n\nChorus 2\nd\n");
        let labels: Vec<_> = song
            .sections
            .iter()
            .map(|s| s.label.clone().unwrap())
            .collect();
        assert_eq!(labels, ["Strofa 1", "Verse 2", "Refren", "Chorus 2"]);
        assert_eq!(lines(&song), ["a", "b", "c", "d"]);
    }

    #[test]
    fn lyric_that_looks_like_a_label_stays() {
        let song = parse("Vino:\nDoamne\n\nline one\nRefren\n\nFinal de drum\nx\n");
        assert!(song.sections.iter().all(|s| s.label.is_none()));
        assert_eq!(
            lines(&song),
            [
                "Vino:",
                "Doamne",
                "line one",
                "Refren",
                "Final de drum",
                "x"
            ]
        );
    }

    #[test]
    fn label_names_the_next_block_and_an_empty_one_is_dropped() {
        let song = parse("[Intro]\n\n[Verse 1]\n\na\n\nb\n");
        assert_eq!(song.sections.len(), 1);
        assert_eq!(song.sections[0].label.as_deref(), Some("Verse 1"));
        assert_eq!(song.sections[0].slides.len(), 2);
    }

    #[test]
    fn chords_are_removed() {
        let song = parse("[Verse]\n[G]Slavă [D/F#]Ție\n[G] [Am7]\n[Em]Doam[C]ne [bis]\n");
        assert_eq!(song.sections[0].label.as_deref(), Some("Verse"));
        assert_eq!(lines(&song), ["Slavă Ție", "Doamne [bis]"]);
        for c in ["G", "Am7", "F#sus4", "D/F#", "Bb", "Cmaj7", "H"] {
            assert!(is_chord(c), "{c}");
        }
        for c in [
            "Verse", "Bridge", "Cor", "Final", "Ending", "Coda", "A/x", "",
        ] {
            assert!(!is_chord(c), "{c}");
        }
    }

    #[test]
    fn repeat_marker_repeats_the_slide() {
        let song = parse("a\nx2\n\nb\nx0\n\nc\nx12\n");
        assert_eq!(lines(&song), ["a", "a", "b", "x0", "c", "x12"]);
    }

    #[test]
    fn metadata_footer_and_address_are_not_slides() {
        let song = parse("Title=Har\nauthor=X\n\nHar mare\n\n© 2001 Someone\nCCLI Song # 123\n\nhttps://example.com/x\n");
        assert_eq!(song.title, "Har");
        assert_eq!(lines(&song), ["Har mare"]);
        let song = parse("a\n\nCCLI License # 55\n");
        assert_eq!(lines(&song), ["a"]);
    }

    #[test]
    fn header_needs_a_known_key() {
        let song = parse("Doamne: ajută\nIsus: vino\n\nb\n");
        assert_eq!(lines(&song), ["Doamne: ajută", "Isus: vino", "b"]);
        let song = parse("TITLE: X\nTempo: 90\n\nb\n");
        assert_eq!(song.title, "X");
        assert_eq!(lines(&song), ["b"]);
    }

    #[test]
    fn title_slide_is_dropped() {
        let song = parse("Title: Har Mare\n\nhar mare\n\na\nb\n");
        assert_eq!(lines(&song), ["a", "b"]);
        let only = parse("Title: Har\n\nHar\n");
        assert_eq!(lines(&only), ["Har"]);
    }

    #[test]
    fn encodings_and_line_ends_read_the_same() {
        let want = parse(EXAMPLE);
        assert_eq!(parse(&EXAMPLE.replace('\n', "\r\n")), want);
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend(EXAMPLE.as_bytes());
        assert_eq!(parse(&decode(&bom)), want);
        let mut le = vec![0xFF, 0xFE];
        let mut be = vec![0xFE, 0xFF];
        for u in EXAMPLE.encode_utf16() {
            le.extend(u.to_le_bytes());
            be.extend(u.to_be_bytes());
        }
        assert_eq!(parse(&decode(&le)), want);
        assert_eq!(parse(&decode(&be)), want);
        assert_eq!(
            parse(&decode(b"a\xFFb\n")).sections[0].slides[0][0],
            "a\u{FFFD}b"
        );
    }

    #[test]
    fn no_lyrics_gives_no_sections() {
        assert!(parse("Title: X\nNumber: 1\n").sections.is_empty());
        assert!(parse("").sections.is_empty());
    }

    fn file(name: &str, text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    #[test]
    fn extract_builds_a_title_slide_and_plain_slides() {
        let (_dir, path) = file("150.txt", EXAMPLE);
        let parsed = extract(&path).unwrap();
        assert_eq!(parsed.number.as_deref(), Some("150"));
        assert_eq!(parsed.title, "Cerul, pământul");
        assert_eq!(parsed.slides.len(), 2);
        assert_eq!(parsed.slides[0].plain_text(), "Cerul, pământul");
        assert_eq!(parsed.slides[0].label, None);
        assert_eq!(parsed.slides[1].label.as_deref(), Some("Verse 1"));
        assert_eq!(parsed.slides[1].plain_text().lines().count(), 3);
        for slide in &parsed.slides {
            assert_eq!(slide.background, None);
            assert_eq!(slide.boxes.len(), 1);
            assert_eq!(slide.boxes[0].frame, None);
            for p in &slide.boxes[0].paragraphs {
                assert_eq!((p.align, p.line_spacing, p.runs.len()), (None, None, 1));
                let bare = crate::model::Run {
                    text: p.runs[0].text.clone(),
                    ..Default::default()
                };
                assert_eq!(p.runs[0], bare);
            }
        }
    }

    #[test]
    fn number_and_title_fall_back_to_the_file_name() {
        let cases = [
            ("007.txt", "a\nb\n", Some("7"), "a"),
            ("664b.txt", "a\n", Some("664b"), "a"),
            ("150 Cerul.txt", "a\n", Some("150"), "Cerul"),
            ("Amazing Grace.txt", "a\n", None, "Amazing Grace"),
            ("12.txt", "Number: 99\n\na\n", Some("99"), "a"),
            ("12 Name.txt", "Title: Real\n\na\n", Some("12"), "Real"),
        ];
        for (name, text, number, title) in cases {
            let (_dir, path) = file(name, text);
            let parsed = extract(&path).unwrap();
            assert_eq!(parsed.number.as_deref(), number, "{name}");
            assert_eq!(parsed.title, title, "{name}");
        }
    }

    #[test]
    fn file_without_lyrics_is_an_error() {
        let (_dir, path) = file("1.txt", "Title: X\n");
        assert!(extract(&path).is_err());
    }

    #[test]
    fn a_first_slide_that_repeats_the_file_name_is_dropped() {
        let text = "Amazing Grace\n\nAmazing grace, how sweet\nthe sound\n";
        let (_dir, path) = file("Amazing Grace.txt", text);
        let parsed = extract(&path).unwrap();
        assert_eq!(parsed.title, "Amazing Grace");
        assert_eq!(parsed.slides.len(), 2);
        assert!(parsed.slides[1]
            .plain_text()
            .starts_with("Amazing grace, how sweet"));
        let (_dir, path) = file("Har.txt", "Har\n");
        assert_eq!(extract(&path).unwrap().slides.len(), 2);
    }

    #[test]
    fn cr_and_unicode_line_breaks_split_lines() {
        assert_eq!(parse(&EXAMPLE.replace('\n', "\r")), parse(EXAMPLE));
        let song = parse("a\u{000B}b\n\nc\u{2028}d\n");
        assert_eq!(song.sections[0].slides.len(), 2);
        assert_eq!(lines(&song), ["a", "b", "c", "d"]);
    }

    #[test]
    fn header_keys_may_hold_spaces_and_digits() {
        let song = parse("Title: X\nCCLI Number: 123\nCopyright Year: 2001\nNotes:\n\nb\n");
        assert_eq!(song.title, "X");
        assert_eq!(lines(&song), ["b"]);
    }

    #[test]
    fn pre_chorus_is_a_label() {
        let song = parse("Pre-Chorus\na\n\nInterlude\nb\n");
        assert_eq!(song.sections[0].label.as_deref(), Some("Pre-Chorus"));
        assert_eq!(song.sections[1].label.as_deref(), Some("Interlude"));
        assert_eq!(lines(&song), ["a", "b"]);
    }
}
