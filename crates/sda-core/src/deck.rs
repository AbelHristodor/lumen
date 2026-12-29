//! The deck. The runtime list of the open program. Each item goes live as
//! its own presentation. Pure, no I/O.

use crate::media::Kind;
use crate::program::Point;
use crate::resolve::SlideContent;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Stable for the life of the deck, so one file can be added twice.
    pub id: u64,
    pub point: Point,
    /// Empty while a pptx loads and after a load failed.
    pub slides: Vec<SlideContent>,
    /// Why the file gives no slides.
    pub error: Option<String>,
    /// A problem that still left slides, such as a failed pptx render.
    pub note: Option<String>,
    /// The file, hymn or Bible version of the point is gone.
    pub missing: bool,
}

impl Item {
    pub fn path(&self) -> Option<&Path> {
        self.point.path()
    }

    pub fn kind(&self) -> Option<Kind> {
        self.point.kind()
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

    /// The deck of `points` in order, with ids from `first_id` up.
    pub fn from_points(points: Vec<Point>, first_id: u64) -> Deck {
        let mut deck = Deck {
            items: Vec::new(),
            next_id: first_id,
        };
        for p in points {
            deck.insert(usize::MAX, p);
        }
        deck
    }

    pub fn points(&self) -> Vec<Point> {
        self.items.iter().map(|i| i.point.clone()).collect()
    }

    /// The id the next new item gets. Ids never repeat in one deck.
    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Hand out the next id. No item of this deck ever gets it later.
    pub fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Put `point` at index `at`, or at the end when `at` is past it. An
    /// image and a video have their one slide at once. A sound has no
    /// slide. It plays in the music player instead. A pptx, a hymn and a
    /// Bible point get their slides when they load.
    pub fn insert(&mut self, at: usize, point: Point) -> u64 {
        let id = self.take_id();
        let slides = match &point {
            Point::File {
                path,
                kind: Kind::Image,
                ..
            } => vec![SlideContent::Image(path.clone())],
            Point::File {
                path,
                kind: Kind::Video,
                ..
            } => vec![SlideContent::Video(path.clone())],
            _ => Vec::new(),
        };
        let at = at.min(self.items.len());
        self.items.insert(
            at,
            Item {
                id,
                point,
                slides,
                error: None,
                note: None,
                missing: false,
            },
        );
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
