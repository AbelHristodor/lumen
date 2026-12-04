//! The media deck. An ordered list of files. Each item goes live as its
//! own presentation. Pure, no I/O.

use crate::media::Kind;
use crate::resolve::SlideContent;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Stable for the life of the deck, so one file can be added twice.
    pub id: u64,
    pub path: PathBuf,
    pub kind: Kind,
    /// Empty while a pptx loads and after a load failed.
    pub slides: Vec<SlideContent>,
    /// Why the file gives no slides.
    pub error: Option<String>,
    /// A problem that still left slides, such as a failed pptx render.
    pub note: Option<String>,
}

impl Item {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deck {
    items: Vec<Item>,
    next_id: u64,
}

impl Deck {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Add `path` at the end. An image and a video have their one slide at
    /// once. A sound has no slide. It plays in the music player instead.
    /// A pptx gets its slides when it is parsed.
    pub fn push(&mut self, path: PathBuf, kind: Kind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let slides = match kind {
            Kind::Image => vec![SlideContent::Image(path.clone())],
            Kind::Video => vec![SlideContent::Video(path.clone())],
            Kind::Audio | Kind::Pptx => Vec::new(),
        };
        self.items.push(Item {
            id,
            path,
            kind,
            slides,
            error: None,
            note: None,
        });
        id
    }

    pub fn remove(&mut self, index: usize) -> Option<Item> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Move the item at `from` so it sits at `to`. Bad indexes do nothing.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to < self.items.len() && from != to {
            let item = self.items.remove(from);
            self.items.insert(to, item);
        }
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    pub fn ids(&self) -> Vec<u64> {
        self.items.iter().map(|i| i.id).collect()
    }

    /// Put the items in the order of `ids`. Items `ids` does not name keep
    /// their order at the end.
    pub fn reorder(&mut self, ids: &[u64]) {
        self.items
            .sort_by_key(|i| ids.iter().position(|id| *id == i.id).unwrap_or(usize::MAX));
    }
}
