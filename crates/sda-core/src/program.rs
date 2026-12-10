//! The saved program: an ordered list of hymns, Bible selections and files.
//! One JSON file per program in the `programs` folder, named by its id.

use crate::media::Kind;
use crate::richtext::Block;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What the projector shows while a sound point plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Screen {
    #[default]
    Black,
    Keep,
    Theme,
}

/// What a text point shows behind its words.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Look {
    /// The theme that is live.
    #[default]
    LiveTheme,
    /// A theme by name.
    Theme { name: String },
    /// The live theme over this picture.
    Picture { path: PathBuf },
}

/// One step of the service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Point {
    Hymn {
        path: PathBuf,
        number: Option<String>,
        title: String,
        library: String,
    },
    /// Empty `verses` means the whole chapter.
    Bible {
        version: String,
        book: usize,
        chapter: u32,
        verses: Vec<u32>,
    },
    File {
        path: PathBuf,
        kind: Kind,
        #[serde(default)]
        screen: Screen,
    },
    /// One slide of typed text.
    Text {
        #[serde(default)]
        title: Block,
        #[serde(default)]
        body: Block,
        #[serde(default)]
        look: Look,
    },
}

impl Point {
    pub fn file(path: PathBuf, kind: Kind) -> Point {
        Point::File {
            path,
            kind,
            screen: Screen::default(),
        }
    }

    pub fn text(title: &str) -> Point {
        Point::Text {
            title: Block {
                text: title.into(),
                spans: vec![],
            },
            body: Block::default(),
            look: Look::default(),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match self {
            Point::Hymn { path, .. } | Point::File { path, .. } => Some(path),
            Point::Bible { .. } | Point::Text { .. } => None,
        }
    }

    /// The title, else the first line of the body, else `None`.
    pub fn text_title(&self) -> Option<&str> {
        let Point::Text { title, body, .. } = self else {
            return None;
        };
        [title.text.as_str(), body.text.lines().next().unwrap_or("")]
            .into_iter()
            .find(|t| !t.trim().is_empty())
    }

    pub fn kind(&self) -> Option<Kind> {
        match self {
            Point::File { kind, .. } => Some(*kind),
            _ => None,
        }
    }
}

/// A saved program. `id` is the file stem and is not stored in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub points: Vec<Point>,
}

/// Every program in `dir`. A file that does not parse is logged and left on disk.
pub fn load_all(dir: &Path) -> Vec<Program> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("read {}: {e}", dir.display());
            }
            return Vec::new();
        }
    };
    let mut list = Vec::new();
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let parsed = std::fs::read_to_string(&path)
            .map_err(anyhow::Error::from)
            .and_then(|t| Ok(serde_json::from_str::<Program>(&t)?));
        match parsed {
            Ok(mut p) => {
                p.id = id.to_string();
                // A hand edited or older file may hold spans past the text.
                for point in &mut p.points {
                    if let Point::Text { title, body, .. } = point {
                        title.normalize();
                        body.normalize();
                    }
                }
                list.push(p);
            }
            Err(e) => log::warn!("skip program {}: {e}", path.display()),
        }
    }
    sort(&mut list);
    list
}

/// Write `p` to `dir/<id>.json`.
pub fn save(dir: &Path, p: &Program) -> anyhow::Result<()> {
    crate::store::json_save(&dir.join(format!("{}.json", p.id)), p)
}

/// Remove the file of program `id` from `dir`.
pub fn delete(dir: &Path, id: &str) -> anyhow::Result<()> {
    let path = dir.join(format!("{id}.json"));
    std::fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))
}

/// A new id: `p` plus the unix time in milliseconds, counted up past any taken id.
pub fn fresh_id(taken: &[Program]) -> String {
    let mut n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    loop {
        let id = format!("p{n}");
        if !taken.iter().any(|p| p.id == id) {
            return id;
        }
        n += 1;
    }
}

/// By folded name, then id, so the order never depends on case or accents.
pub fn sort(list: &mut [Program]) {
    list.sort_by_cached_key(|p| (crate::fold::fold(&p.name), p.id.clone()));
}
