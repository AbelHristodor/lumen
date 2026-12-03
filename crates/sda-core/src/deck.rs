//! The media deck. An ordered list of files that flattens into the slides
//! of one presentation. Pure, no I/O.

use crate::media::Kind;
use crate::resolve::SlideContent;
use std::ops::Range;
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

    /// Add `path` at the end. An image, a video and a sound have their one
    /// slide at once. A sound is a `Video` slide so live plays it on black.
    /// A pptx gets its slides when it is parsed.
    pub fn push(&mut self, path: PathBuf, kind: Kind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let slides = match kind {
            Kind::Image => vec![SlideContent::Image(path.clone())],
            Kind::Video | Kind::Audio => vec![SlideContent::Video(path.clone())],
            Kind::Pptx => Vec::new(),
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

    /// Every slide of every item, in deck order.
    pub fn slides(&self) -> Vec<SlideContent> {
        self.items.iter().flat_map(|i| i.slides.clone()).collect()
    }

    /// The slide indexes of item `item`. Empty at the end for a bad index.
    pub fn slide_range(&self, item: usize) -> Range<usize> {
        let start: usize = self.items.iter().take(item).map(|i| i.slides.len()).sum();
        let len = self.items.get(item).map_or(0, |i| i.slides.len());
        start..start + len
    }

    pub fn item_of_slide(&self, slide: usize) -> Option<usize> {
        (0..self.items.len()).find(|i| self.slide_range(*i).contains(&slide))
    }

    /// The item id and the page inside it for slide `slide`.
    pub fn position_of(&self, slide: usize) -> Option<(u64, usize)> {
        let item = self.item_of_slide(slide)?;
        Some((self.items[item].id, slide - self.slide_range(item).start))
    }

    /// The slide index of page `page` of item `id`. A page past the end
    /// gives the last page. `None` when the item has no slides.
    pub fn slide_at(&self, id: u64, page: usize) -> Option<usize> {
        let range = self.slide_range(self.index_of(id)?);
        (!range.is_empty()).then(|| range.start + page.min(range.len() - 1))
    }
}
