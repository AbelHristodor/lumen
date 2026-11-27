# Media Deck Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the Videos tab into a Media tab that presents an ordered deck of images, videos and pptx files with the same live controls as hymns.

**Architecture:** A pure `Deck` in `sda-core` flattens into the slides of one `Presentation`. `LiveState` keeps one video player and opens it when a video slide becomes current. The tab state owns the deck, loads files one at a time on workers and keeps a live deck in step with every edit.

**Tech Stack:** Rust 1.88, Iced 0.14, wgpu 27, the `image` crate 0.25, ffmpeg as a child process, `iced_test` for app tests.

**Spec:** `docs/superpowers/specs/2026-11-27-media-deck-design.md`

## Global Constraints

- No new crates. The `image` dependency of `sda-app` gains the `bmp` and `tiff` features only.
- `cargo clippy --workspace --all-targets -- -D warnings` stays clean after every task.
- Every UI string exists in English, Italian and Romanian. `as_fields` lists it and the count in `crates/sda-core/tests/i18n_test.rs` matches.
- Code names stay: `Tab::Videos`, `VideosMsg`, `state/videos.rs`, `view/videos.rs`.
- Comments are short plain sentences. No parentheses and no dashes in comments or docs.
- Workers never touch the UI. Each returns a `Task` that ends in one `Msg`.
- Tests that open a `Player` are `#[cfg(unix)]`, hold `env_lock` and use `crates/sda-media/tests/fixtures/fake_ffmpeg.sh`.
- Commit steps run only when the owner allowed commits for this run.
- Image extensions: jpg, jpeg, png, gif, webp, bmp, tif, tiff.
- Video extensions: mp4, mkv, mov, webm, avi, m4v, mpg, mpeg, wmv, flv, ts, 3gp, ogv.

## File Structure

| File | Role |
|---|---|
| `crates/sda-core/src/media.rs` | `Kind`, `kind_of`, `list_media` |
| `crates/sda-core/src/deck.rs` | new, the pure deck model |
| `crates/sda-core/src/resolve.rs` | `SlideContent::Image` |
| `crates/sda-core/src/present.rs` | `Source::Deck` replaces `Source::Video` |
| `crates/sda-core/src/index.rs` | `mtime_secs` becomes public |
| `crates/sda-render/src/scene.rs`, `lib.rs` | `Layer::Image`, drawn contained |
| `crates/sda-media/src/thumb.rs` | new, one frame of a video |
| `crates/sda-app/src/state/live.rs` | one lazy player per video slide |
| `crates/sda-app/src/state/videos.rs` | deck state and every deck message |
| `crates/sda-app/src/msg/videos.rs` | new `VideosMsg` variants |
| `crates/sda-app/src/view/videos.rs` | deck card, rows, preview |
| `crates/sda-app/src/workers.rs` | image, video and pptx loaders, `live_video` |
| `crates/sda-app/src/app.rs` | live moves, file drop events |
| `crates/sda-app/src/shortcuts.rs` | Media tab keys |
| `crates/sda-core/src/i18n.rs` | new strings, Media label |
| `crates/sda-app/tests/media_deck_test.rs` | new, deck tests |
| `crates/sda-app/tests/media_live_test.rs` | new, live state tests |

---

### Task 1: File kinds

**Files:**
- Modify: `crates/sda-core/src/media.rs:1-37`
- Test: `crates/sda-core/tests/media_test.rs`

**Interfaces:**
- Produces: `sda_core::media::Kind { Image, Video, Pptx }`, `kind_of(&Path) -> Option<Kind>`, `list_media(&Path) -> Vec<PathBuf>`, `is_video_file(&Path) -> bool`. `list_videos` is removed. It has no caller outside its test.

- [ ] **Step 1: Write the failing tests**

Replace the first two tests of `crates/sda-core/tests/media_test.rs` with:

```rust
#[test]
fn kind_of_reads_the_extension_in_any_case() {
    let cases = [
        ("a.JPG", Kind::Image),
        ("b.jpeg", Kind::Image),
        ("c.png", Kind::Image),
        ("d.gif", Kind::Image),
        ("e.webp", Kind::Image),
        ("f.bmp", Kind::Image),
        ("g.tif", Kind::Image),
        ("h.TIFF", Kind::Image),
        ("i.mp4", Kind::Video),
        ("j.MKV", Kind::Video),
        ("k.mov", Kind::Video),
        ("l.webm", Kind::Video),
        ("m.avi", Kind::Video),
        ("n.m4v", Kind::Video),
        ("o.mpg", Kind::Video),
        ("p.mpeg", Kind::Video),
        ("q.wmv", Kind::Video),
        ("r.flv", Kind::Video),
        ("s.ts", Kind::Video),
        ("t.3gp", Kind::Video),
        ("u.ogv", Kind::Video),
        ("v.pptx", Kind::Pptx),
        ("w.PPTX", Kind::Pptx),
    ];
    for (name, kind) in cases {
        assert_eq!(kind_of(Path::new(name)), Some(kind), "{name}");
    }
    for no in ["a.mp3", "b.txt", "c.ppt", "noext", "d.heic", ".mp4.part"] {
        assert_eq!(kind_of(Path::new(no)), None, "{no}");
    }
    assert!(is_video_file(Path::new("x.MP4")));
    assert!(!is_video_file(Path::new("x.png")));
}

#[test]
fn list_media_sorts_by_name_and_skips_others() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["zeta.mp4", "Alpha.jpg", "notes.txt", "beta.PPTX"] {
        std::fs::write(dir.path().join(f), b"").unwrap();
    }
    std::fs::create_dir(dir.path().join("sub.mp4")).unwrap();
    let names: Vec<String> = list_media(dir.path())
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["Alpha.jpg", "beta.PPTX", "zeta.mp4"]);
    assert!(list_media(Path::new("/definitely/missing")).is_empty());
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sda-core --test media_test`
Expected: FAIL, `cannot find type Kind` and `cannot find function list_media`.

- [ ] **Step 3: Implement**

In `crates/sda-core/src/media.rs` replace `EXTENSIONS`, `is_video_file` and `list_videos` with:

```rust
/// What a deck file is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Video,
    Pptx,
}

const VIDEO_EXTENSIONS: [&str; 13] = [
    "mp4", "mkv", "mov", "webm", "avi", "m4v", "mpg", "mpeg", "wmv", "flv", "ts", "3gp", "ogv",
];
const IMAGE_EXTENSIONS: [&str; 8] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff"];

/// The kind of `path` by extension, any case. `None` for anything else.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let ext = ext.as_str();
    if VIDEO_EXTENSIONS.contains(&ext) {
        Some(Kind::Video)
    } else if IMAGE_EXTENSIONS.contains(&ext) {
        Some(Kind::Image)
    } else if ext == "pptx" {
        Some(Kind::Pptx)
    } else {
        None
    }
}

/// True for the container extensions ffmpeg is asked to play.
pub fn is_video_file(path: &Path) -> bool {
    kind_of(path) == Some(Kind::Video)
}

/// Media files directly in `dir`, sorted by name without case. A missing
/// or unreadable dir gives an empty list.
pub fn list_media(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && kind_of(p).is_some())
        .collect();
    out.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    out
}
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sda-core --test media_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-core/src/media.rs crates/sda-core/tests/media_test.rs
git commit -m "feat(core): media kinds for images, videos and pptx"
```

---

### Task 2: The deck model

**Files:**
- Create: `crates/sda-core/src/deck.rs`
- Modify: `crates/sda-core/src/lib.rs` add `pub mod deck;` after `pub mod bible;`
- Modify: `crates/sda-core/src/resolve.rs:14-23` and `:95`
- Test: `crates/sda-core/tests/deck_test.rs`

**Interfaces:**
- Consumes: `sda_core::media::Kind` from Task 1.
- Produces: `SlideContent::Image(PathBuf)`. `sda_core::deck::Item { id: u64, path: PathBuf, kind: Kind, slides: Vec<SlideContent>, error: Option<String>, note: Option<String> }` with `name() -> String`. `sda_core::deck::Deck` with `items() -> &[Item]`, `len()`, `is_empty()`, `push(PathBuf, Kind) -> u64`, `remove(usize) -> Option<Item>`, `clear()`, `move_item(from, to)`, `index_of(id) -> Option<usize>`, `item_mut(id) -> Option<&mut Item>`, `ids() -> Vec<u64>`, `reorder(&[u64])`, `slides() -> Vec<SlideContent>`, `slide_range(item) -> Range<usize>`, `item_of_slide(slide) -> Option<usize>`, `position_of(slide) -> Option<(u64, usize)>`, `slide_at(id, page) -> Option<usize>`.

- [ ] **Step 1: Add the slide variant**

In `crates/sda-core/src/resolve.rs` add to `SlideContent` after `Bitmap`:

```rust
    /// A photo or picture. Drawn inside the screen on black, no theme applies.
    Image(PathBuf),
```

and change the first arm of the match at line 95 to:

```rust
        SlideContent::Bitmap(_) | SlideContent::Image(_) | SlideContent::Video(_) => None,
```

- [ ] **Step 2: Write the failing tests**

Create `crates/sda-core/tests/deck_test.rs`:

```rust
use sda_core::deck::Deck;
use sda_core::media::Kind;
use sda_core::model::Slide;
use sda_core::resolve::SlideContent;
use std::path::PathBuf;

fn deck() -> Deck {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    d.push(PathBuf::from("b.mp4"), Kind::Video);
    let id = d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    d.item_mut(id).unwrap().slides = vec![
        SlideContent::Styled(Slide::default()),
        SlideContent::Styled(Slide::default()),
        SlideContent::Styled(Slide::default()),
    ];
    d
}

#[test]
fn an_image_and_a_video_are_one_slide_and_a_pptx_starts_empty() {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    d.push(PathBuf::from("b.mp4"), Kind::Video);
    d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    assert_eq!(
        d.slides(),
        vec![
            SlideContent::Image(PathBuf::from("a.jpg")),
            SlideContent::Video(PathBuf::from("b.mp4")),
        ]
    );
    assert_eq!(d.items()[2].name(), "c.pptx");
}

#[test]
fn slides_flatten_in_item_order_with_ranges() {
    let d = deck();
    assert_eq!(d.slides().len(), 5);
    assert_eq!(d.slide_range(0), 0..1);
    assert_eq!(d.slide_range(1), 1..2);
    assert_eq!(d.slide_range(2), 2..5);
    assert_eq!(d.slide_range(9), 5..5);
    assert_eq!(d.item_of_slide(0), Some(0));
    assert_eq!(d.item_of_slide(4), Some(2));
    assert_eq!(d.item_of_slide(5), None);
}

#[test]
fn the_same_file_can_be_added_twice() {
    let mut d = Deck::default();
    let a = d.push(PathBuf::from("a.jpg"), Kind::Image);
    let b = d.push(PathBuf::from("a.jpg"), Kind::Image);
    assert_ne!(a, b);
    assert_eq!(d.len(), 2);
}

#[test]
fn move_item_works_at_both_ends_and_ignores_bad_indexes() {
    let mut d = deck();
    let ids = d.ids();
    d.move_item(0, 2);
    assert_eq!(d.ids(), [ids[1], ids[2], ids[0]]);
    d.move_item(2, 0);
    assert_eq!(d.ids(), ids);
    d.move_item(0, 7);
    d.move_item(7, 0);
    assert_eq!(d.ids(), ids);
}

#[test]
fn reorder_restores_an_earlier_order() {
    let mut d = deck();
    let before = d.ids();
    d.move_item(2, 0);
    d.reorder(&before);
    assert_eq!(d.ids(), before);
}

#[test]
fn a_slide_keeps_its_place_through_a_move() {
    let mut d = deck();
    let at = d.position_of(3).unwrap();
    assert_eq!(at.1, 1, "second page of the pptx");
    d.move_item(2, 0);
    assert_eq!(d.slide_at(at.0, at.1), Some(1));
    // A page past the end lands on the last page of the item.
    assert_eq!(d.slide_at(at.0, 9), Some(2));
}

#[test]
fn an_item_without_slides_has_no_slide_position() {
    let mut d = Deck::default();
    let id = d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    assert_eq!(d.slide_at(id, 0), None);
    assert_eq!(d.remove(0).map(|i| i.id), Some(id));
    assert!(d.is_empty());
    assert!(d.remove(0).is_none());
}
```

`Slide` needs `Default`. Check `crates/sda-core/src/model.rs`. When `Slide` has no `Default` derive, add `Default` to its derive list and to the derives of the types it contains.

- [ ] **Step 3: Run the tests to see them fail**

Run: `cargo test -p sda-core --test deck_test`
Expected: FAIL, `could not find deck in sda_core`.

- [ ] **Step 4: Implement**

Create `crates/sda-core/src/deck.rs`:

```rust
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

    /// Add `path` at the end. An image and a video have their one slide at
    /// once. A pptx gets its slides when it is parsed.
    pub fn push(&mut self, path: PathBuf, kind: Kind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let slides = match kind {
            Kind::Image => vec![SlideContent::Image(path.clone())],
            Kind::Video => vec![SlideContent::Video(path.clone())],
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
```

Add `pub mod deck;` to `crates/sda-core/src/lib.rs`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-core --test deck_test && cargo build --workspace`
Expected: PASS. The workspace build shows every `match` on `SlideContent` that needs an `Image` arm. Add `SlideContent::Image(_)` next to `SlideContent::Bitmap(_)` in each one the compiler names. `crates/sda-app/src/state/live.rs` is handled in Task 4, so there add a temporary arm that returns `None` in `layer`.

- [ ] **Step 6: Commit**

```bash
git add crates/sda-core
git commit -m "feat(core): the media deck model and image slides"
```

---

### Task 3: Image layer and video thumbnail

**Files:**
- Modify: `crates/sda-render/src/scene.rs:33-38`
- Modify: `crates/sda-render/src/lib.rs:246-299`, `:426-434`, `:451-469`
- Test: `crates/sda-render/tests/golden_test.rs`
- Create: `crates/sda-media/src/thumb.rs`
- Modify: `crates/sda-media/src/lib.rs`
- Test: `crates/sda-media/tests/thumb_test.rs`

**Interfaces:**
- Produces: `sda_render::Layer::Image(Arc<RgbaImage>)`. `sda_media::thumb(ffmpeg: &Path, file: &Path, max: (u32, u32)) -> anyhow::Result<(Info, RgbaImage)>`.

- [ ] **Step 1: Write the failing render test**

Append to `crates/sda-render/tests/golden_test.rs`:

```rust
#[test]
fn image_contain() {
    // A portrait image on a landscape output keeps black bars at the sides.
    let mut img = image::RgbaImage::new(90, 160);
    for p in img.pixels_mut() {
        *p = image::Rgba([255, 0, 0, 255]);
    }
    let mut s = base();
    s.current = Some(Layer::Image(Arc::new(img)));
    let Some(out) = headless::render_to_image(&s) else {
        eprintln!("no GPU adapter, skipping image_contain");
        return;
    };
    assert_eq!(out.get_pixel(5, 90)[0], 0, "the left bar is black");
    assert!(out.get_pixel(160, 90)[0] > 250, "the center is the image");
    check("image_contain", &s);
}
```

Run: `cargo test -p sda-render image_contain`
Expected: FAIL, `no variant named Image`.

- [ ] **Step 2: Implement the layer**

In `crates/sda-render/src/scene.rs` add to `Layer`:

```rust
    /// A still picture. Drawn letterboxed, never cropped.
    Image(Arc<RgbaImage>),
```

In `crates/sda-render/src/lib.rs`, in `prepare`, add an arm to the outgoing match before `other =>`:

```rust
                    Layer::Image(img) => {
                        (Some(Layer::Bitmap(img.clone())), composite::Fit::Contain)
                    }
```

and an arm to the current match before `other =>`:

```rust
                    Layer::Image(img) => {
                        self.queue_draw(
                            device,
                            queue,
                            &mut p,
                            composite::CURRENT,
                            &Layer::Bitmap(img.clone()),
                            cur_params,
                            composite::Fit::Contain,
                            scene.size,
                        );
                    }
```

In `queue_draw` change the first arm to:

```rust
            (Layer::Text(_), _) | (Layer::Video(_), _) | (Layer::Image(_), _) => params,
```

In `texture` change both `Layer::Bitmap` arms:

```rust
            Layer::Bitmap(b) | Layer::Image(b) => (Arc::as_ptr(b) as usize).hash(&mut h),
```

```rust
                Layer::Bitmap(img) | Layer::Image(img) => self.layer.upload(device, queue, img),
```

- [ ] **Step 3: Run the render tests**

Run: `cargo test -p sda-render`
Expected: PASS. The first run writes `tests/golden/image_contain.png`.

- [ ] **Step 4: Write the failing thumbnail test**

Create `crates/sda-media/tests/thumb_test.rs`:

```rust
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::Duration;

fn fake() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_ffmpeg.sh"
    ))
}

#[test]
fn thumb_reads_the_info_and_one_frame_fitted_inside_max() {
    let (info, frame) = sda_media::thumb(&fake(), Path::new("clip.mp4"), (80, 80)).unwrap();
    assert_eq!(info.duration, Duration::from_secs(2));
    assert_eq!(frame.dimensions(), (80, 44));
    assert_eq!(frame.get_pixel(0, 0).0, [1, 1, 1, 1], "the first frame");
}
```

Run: `cargo test -p sda-media --test thumb_test`
Expected: FAIL, `cannot find function thumb`.

- [ ] **Step 5: Implement the thumbnail**

Create `crates/sda-media/src/thumb.rs`:

```rust
//! One still frame of a video, for a list row.

use crate::decode::fit_size;
use crate::probe::{Info, probe};
use image::RgbaImage;
use std::path::Path;
use std::process::{Command, Stdio};

/// Probe `file` and grab one frame near its start, fitted inside `max`.
pub fn thumb(ffmpeg: &Path, file: &Path, max: (u32, u32)) -> anyhow::Result<(Info, RgbaImage)> {
    let info = probe(ffmpeg, file)?;
    let (w, h) = fit_size(info.size, max);
    // A tenth in, at most 5 s, skips the black frames most clips open with.
    let at = (info.duration.as_secs_f64() / 10.0).min(5.0);
    let mut cmd = Command::new(ffmpeg);
    sda_render::hide_console(&mut cmd);
    let out = cmd
        .args(["-hide_banner", "-loglevel", "error", "-ss"])
        .arg(format!("{at:.3}"))
        .arg("-i")
        .arg(file)
        .args(["-an", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{w}x{h}"))
        .arg("-")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let bytes = (w * h * 4) as usize;
    anyhow::ensure!(
        out.stdout.len() >= bytes,
        "ffmpeg wrote no frame for {}",
        file.display()
    );
    let frame = RgbaImage::from_raw(w, h, out.stdout[..bytes].to_vec())
        .ok_or_else(|| anyhow::anyhow!("frame size mismatch"))?;
    Ok((info, frame))
}
```

In `crates/sda-media/src/lib.rs` add `pub mod thumb;` after `pub mod probe;` and `pub use thumb::thumb;` after `pub use probe::Info;`.

- [ ] **Step 6: Run the media tests**

Run: `cargo test -p sda-media -- --test-threads=1`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-render crates/sda-media
git commit -m "feat(render,media): contained image layer and video thumbnails"
```

---

### Task 4: One lazy player in the live state

**Files:**
- Modify: `crates/sda-core/src/present.rs:8-19`
- Modify: `crates/sda-app/src/state/live.rs`
- Modify: `crates/sda-app/src/workers.rs:203-215`
- Modify: `crates/sda-app/src/msg.rs`
- Modify: `crates/sda-app/src/app.rs:353-360`
- Modify: `crates/sda-app/src/state/videos.rs:83` and `:318-328`
- Modify: `crates/sda-app/tests/views_test.rs:676-730`, `crates/sda-app/tests/videos_test.rs:327-331`
- Test: `crates/sda-app/tests/media_live_test.rs`

**Interfaces:**
- Consumes: `SlideContent::Image`, `Layer::Image`.
- Produces: `Source::Deck`. `Source::Video` is removed. `LiveState::go_deck(Presentation, Option<Arc<Player>>)`, `on_video() -> bool`, `video_pending() -> Option<PathBuf>`, `video_started(PathBuf)`, `install_player(&Path, Result<Arc<Player>, String>) -> Option<String>`, `replace_slides(Vec<SlideContent>, usize)`. `go_video` is removed. `Msg::LiveVideoOpened(PathBuf, Result<Arc<sda_media::Player>, String>)`. `workers::live_video(&mut LiveState, (u32, u32)) -> Task<Msg>`. `state::videos::projector_size(&App) -> (u32, u32)` is public.

- [ ] **Step 1: Write the failing tests**

Create `crates/sda-app/tests/media_live_test.rs`:

```rust
//! Live state with a media deck: one player, opened when its slide is
//! current.

use sda_app::{App, Msg};
use sda_core::present::{Presentation, Source};
use sda_core::resolve::SlideContent;
use sda_core::theme::Rgba;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

fn deck(slides: Vec<SlideContent>) -> Presentation {
    let mut p = Presentation::default();
    p.load("deck".into(), None, slides, Source::Deck);
    p
}

fn image(name: &str) -> SlideContent {
    SlideContent::Image(PathBuf::from(name))
}

fn video(name: &str) -> SlideContent {
    SlideContent::Video(PathBuf::from(name))
}

#[test]
fn a_video_slide_without_a_player_is_pending_until_a_worker_starts() {
    let mut app = App::for_test();
    app.live.go_deck(deck(vec![image("a.png"), video("b.mp4")]), None);
    assert_eq!(app.live.video_pending(), None, "an image needs no player");
    app.live.next();
    assert_eq!(app.live.video_pending(), Some(PathBuf::from("b.mp4")));
    app.live.video_started(PathBuf::from("b.mp4"));
    assert_eq!(app.live.video_pending(), None);
}

#[test]
fn a_failed_open_is_not_retried_until_the_slide_is_entered_again() {
    let mut app = App::for_test();
    app.live.go_deck(deck(vec![image("a.png"), video("b.mp4")]), None);
    app.live.next();
    app.live.video_started(PathBuf::from("b.mp4"));
    let e = app
        .live
        .install_player(Path::new("b.mp4"), Err("Invalid data".into()));
    assert_eq!(e.as_deref(), Some("Invalid data"));
    assert_eq!(app.live.video_pending(), None);
    app.live.prev();
    app.live.next();
    assert_eq!(app.live.video_pending(), Some(PathBuf::from("b.mp4")));
}

#[test]
fn arrows_change_the_slide_and_space_waits_for_an_opening_video() {
    let mut app = App::for_test();
    app.live.go_deck(deck(vec![video("a.mp4"), image("b.png")]), None);
    let _ = app.update(Msg::LiveSpace);
    assert_eq!(app.live.present.index, 0, "space never skips a video");
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.index, 0);
}

#[test]
fn image_slides_draw_on_black_whatever_the_theme_says() {
    let mut app = App::for_test();
    app.live
        .bitmaps
        .insert(PathBuf::from("a.png"), Arc::new(image::RgbaImage::new(4, 4)));
    app.live.go_deck(deck(vec![image("a.png")]), None);
    let scene = app.live.scene((160, 90), Instant::now());
    assert!(matches!(scene.current, Some(sda_render::Layer::Image(_))));
    assert!(matches!(
        scene.background,
        sda_render::BackgroundState::Solid(c) if c == Rgba::BLACK
    ));
    assert_eq!(scene.background_opacity, 1.0);
}

#[test]
fn replace_slides_keeps_the_index_in_range_and_stops_on_empty() {
    let mut app = App::for_test();
    app.live.go_deck(
        deck(vec![image("a.png"), image("b.png"), image("c.png")]),
        None,
    );
    app.live.jump(3);
    app.live.replace_slides(vec![image("a.png"), image("b.png")], 5);
    assert_eq!(app.live.present.index, 1);
    app.live.replace_slides(Vec::new(), 0);
    assert!(!app.live.present.is_loaded());
}

#[cfg(unix)]
mod with_fake_ffmpeg {
    use super::*;
    use sda_media::{Player, State};

    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A paused player on the fake ffmpeg. The caller holds `ENV`.
    fn player(name: &str) -> Arc<Player> {
        let fake = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
        ));
        // SAFETY: every test in this module holds `ENV`.
        unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
        unsafe { std::env::set_var("FAKE_FRAMES", "60") };
        let p = Arc::new(Player::open(&fake, Path::new(name), (320, 180)).unwrap());
        unsafe { std::env::remove_var("FAKE_FRAMES") };
        p
    }

    #[test]
    fn right_on_a_live_video_goes_to_the_next_slide_and_drops_the_player() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(
            deck(vec![video("clip.mp4"), image("a.png")]),
            Some(p.clone()),
        );
        assert_eq!(p.state(), State::Playing, "going live starts the video");
        let _ = app.update(Msg::LiveNext);
        assert_eq!(app.live.present.index, 1);
        assert!(app.live.player.is_none());
        assert_eq!(p.state(), State::Paused);
    }

    #[test]
    fn a_late_player_for_another_slide_is_dropped() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live
            .go_deck(deck(vec![video("clip.mp4"), image("a.png")]), None);
        app.live.video_started(PathBuf::from("clip.mp4"));
        app.live.next();
        assert_eq!(app.live.install_player(Path::new("clip.mp4"), Ok(p)), None);
        assert!(app.live.player.is_none());
    }

    #[test]
    fn a_player_installed_on_its_slide_plays() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(deck(vec![video("clip.mp4")]), None);
        app.live.video_started(PathBuf::from("clip.mp4"));
        let _ = app.update(Msg::LiveVideoOpened(
            PathBuf::from("clip.mp4"),
            Ok(p.clone()),
        ));
        assert!(Arc::ptr_eq(app.live.player.as_ref().unwrap(), &p));
        assert_eq!(p.state(), State::Playing);
    }

    #[test]
    fn a_player_that_lands_on_a_blank_screen_waits_for_unblank() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(deck(vec![video("clip.mp4")]), None);
        app.live.blank();
        app.live.install_player(Path::new("clip.mp4"), Ok(p.clone()));
        assert_eq!(p.state(), State::Paused);
        app.live.blank();
        assert_eq!(p.state(), State::Playing);
    }
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sda-app --test media_live_test`
Expected: FAIL, `no variant Deck` and `no method named go_deck`.

- [ ] **Step 3: Core source**

In `crates/sda-core/src/present.rs` replace `Video(PathBuf),` in `Source` with:

```rust
    /// The media deck of the Media tab.
    Deck,
```

- [ ] **Step 4: Live state**

In `crates/sda-app/src/state/live.rs`:

Change `use std::path::PathBuf;` to `use std::path::{Path, PathBuf};`.

Replace the doc of `player` and add two fields after `paused_by_blank`:

```rust
    /// The player of the current video slide. Set by `go_deck` and
    /// `install_player`. Dropped when the slide changes, by `stop` and by
    /// any `go`. The Media tab may share the Arc, so it is paused first.
    pub player: Option<Arc<Player>>,
    /// Blank paused the live video. Only then does unblank resume it.
    paused_by_blank: bool,
    /// The video slide a worker is opening a player for.
    opening: Option<PathBuf>,
    /// The video slide whose last open failed. Cleared on a slide change.
    open_failed: Option<PathBuf>,
```

Add `opening: None, open_failed: None,` to `LiveState::new`.

In `prune_bitmaps` change the slide test to:

```rust
                    .any(|s| matches!(s, SlideContent::Bitmap(p) | SlideContent::Image(p) if p == path))
```

In `go` add after `self.paused_by_blank = false;`:

```rust
        self.opening = None;
        self.open_failed = None;
```

Replace `go_video` with:

```rust
    /// Put a media deck live. `player` is taken when it plays the video of
    /// the start slide, so a previewed video goes live where it stands.
    pub fn go_deck(&mut self, presentation: Presentation, player: Option<Arc<Player>>) {
        self.go(presentation);
        let fits = match (&player, self.current_video()) {
            (Some(p), Some(path)) => p.file() == path,
            _ => false,
        };
        if fits && let Some(p) = player {
            p.play();
            self.player = Some(p);
        }
    }

    fn current_video(&self) -> Option<&Path> {
        match self.present.current() {
            Some(SlideContent::Video(p)) => Some(p),
            _ => None,
        }
    }

    /// True when the current slide is a video, with or without a player.
    pub fn on_video(&self) -> bool {
        self.current_video().is_some()
    }

    /// After a slide change. Drops a player whose video is not the current
    /// slide and forgets an open that ran or failed for another slide.
    fn sync_player(&mut self) {
        let current = self.current_video().map(Path::to_path_buf);
        if self.player.as_ref().map(|p| p.file()) != current.as_deref()
            && let Some(p) = self.player.take()
        {
            p.pause();
            self.paused_by_blank = false;
        }
        if self.opening != current {
            self.opening = None;
        }
        self.open_failed = None;
    }

    /// The video of the current slide when it needs a worker: no player,
    /// none opening and no failed open for it.
    pub fn video_pending(&self) -> Option<PathBuf> {
        let path = self.current_video()?;
        let busy = self.player.is_some()
            || self.opening.as_deref() == Some(path)
            || self.open_failed.as_deref() == Some(path);
        (!busy).then(|| path.to_path_buf())
    }

    /// A worker was started for the video at `path`.
    pub fn video_started(&mut self, path: PathBuf) {
        self.opening = Some(path);
    }

    /// Put a worker result in place and play it. A result for a slide that
    /// is no longer current is dropped. Returns the error of a failed open
    /// for the current slide.
    pub fn install_player(
        &mut self,
        path: &Path,
        result: Result<Arc<Player>, String>,
    ) -> Option<String> {
        if self.opening.as_deref() == Some(path) {
            self.opening = None;
        }
        if self.current_video() != Some(path) || self.player.is_some() {
            return None;
        }
        match result {
            Ok(p) => {
                if self.present.blank {
                    self.paused_by_blank = true;
                } else {
                    p.play();
                }
                self.player = Some(p);
                None
            }
            Err(e) => {
                self.open_failed = Some(path.to_path_buf());
                Some(e)
            }
        }
    }

    /// Swap the slides of what is live and show slide `index`. No
    /// transition runs. An empty list stops the output.
    pub fn replace_slides(&mut self, slides: Vec<SlideContent>, index: usize) {
        if slides.is_empty() {
            self.stop();
            return;
        }
        self.present.index = index.min(slides.len() - 1);
        self.present.slides = slides;
        self.clear_cache();
        self.prune_bitmaps();
        self.sync_player();
    }
```

Replace `next`, `prev` and `jump` with:

```rust
    pub fn next(&mut self) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.next();
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }

    pub fn prev(&mut self) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.prev();
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }

    pub fn jump(&mut self, n: usize) {
        let prev = self.snapshot();
        let before = self.present.index;
        self.present.jump(n);
        if self.present.index != before {
            self.sync_player();
            self.step(prev);
        }
    }
```

In `stop` add after `self.paused_by_blank = false;`:

```rust
        self.opening = None;
        self.open_failed = None;
```

In `layer` add before the `Bitmap` test:

```rust
        if let SlideContent::Image(path) = content {
            return self.bitmaps.get(path).map(|b| Layer::Image(b.clone()));
        }
```

In `scene` replace the `is_video` line and its comment with:

```rust
        // A video and an image ignore the theme and fill black around them.
        let is_video = matches!(
            self.present.current(),
            Some(SlideContent::Video(_) | SlideContent::Image(_))
        );
```

- [ ] **Step 5: Worker and message**

In `crates/sda-app/src/workers.rs` replace `open_video` with:

```rust
fn open_player(file: &Path, max: (u32, u32)) -> Result<Arc<sda_media::Player>, String> {
    let ffmpeg = downloader::ensure_ffmpeg().map_err(|e| e.to_string())?;
    sda_media::Player::open(&ffmpeg, file, max)
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

/// Open `file` in a preview player sized for `max`. Downloads ffmpeg first
/// when it is missing, the same way the downloader does.
pub fn open_video(file: PathBuf, max: (u32, u32)) -> Task<Msg> {
    Task::perform(blocking(move || open_player(&file, max)), |r| {
        Msg::Videos(crate::msg::VideosMsg::Opened(r.and_then(|inner| inner)))
    })
}

/// Open the player the live video slide waits for. `Task::none()` when no
/// slide waits.
pub fn live_video(live: &mut LiveState, max: (u32, u32)) -> Task<Msg> {
    let Some(path) = live.video_pending() else {
        return Task::none();
    };
    live.video_started(path.clone());
    let file = path.clone();
    Task::perform(blocking(move || open_player(&file, max)), move |r| {
        Msg::LiveVideoOpened(path.clone(), r.and_then(|inner| inner))
    })
}
```

In `crates/sda-app/src/msg.rs` add to `Msg` after `LiveStop`:

```rust
    /// The player for the live video slide at this path, or why it failed.
    LiveVideoOpened(PathBuf, Result<Arc<sda_media::Player>, String>),
```

- [ ] **Step 6: App wiring**

In `crates/sda-app/src/state/videos.rs` make `projector_size` public: `pub fn projector_size(app: &App) -> (u32, u32)`.

In the same file replace the `VideosMsg::Present` arm. Task 5 replaces it again with the deck.

```rust
        VideosMsg::Present => {
            if let Some(p) = v.player.clone() {
                let path = p.file().to_path_buf();
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mut one = sda_core::present::Presentation::default();
                one.load(
                    title,
                    None,
                    vec![sda_core::resolve::SlideContent::Video(path)],
                    sda_core::present::Source::Deck,
                );
                app.live.go_deck(one, Some(p));
            }
        }
```

In `crates/sda-app/src/app.rs` add to `impl App` before `update`:

```rust
    /// Run after every live slide change. Opens the player a video slide
    /// waits for.
    fn after_live_move(&mut self) -> Task<Msg> {
        let max = videos::projector_size(self);
        workers::live_video(&mut self.live, max)
    }
```

and replace the `LiveNext`, `LiveSpace`, `LivePrev` and `LiveJump` arms:

```rust
            Msg::LiveNext => {
                self.live.next();
                return self.after_live_move();
            }
            Msg::LiveSpace => {
                match &self.live.player {
                    Some(p) => p.toggle(),
                    // A video that is still opening is not skipped.
                    None if self.live.on_video() => {}
                    None => self.live.next(),
                }
                return self.after_live_move();
            }
            Msg::LivePrev => {
                self.live.prev();
                return self.after_live_move();
            }
            Msg::LiveJump(n) => {
                self.live.jump(n);
                return self.after_live_move();
            }
            Msg::LiveVideoOpened(path, result) => {
                if let Ok(p) = &result {
                    p.set_volume(self.videos.volume);
                }
                if let Some(e) = self.live.install_player(&path, result) {
                    log::warn!("live video {} failed: {e}", path.display());
                    self.status.notice = Some(e);
                }
            }
```

- [ ] **Step 7: Fix the tests that used the old model**

In `crates/sda-app/tests/views_test.rs` change `source: Source::Video(path),` to `source: Source::Deck,` and drop the `.clone()` on `path` in the line above it. Replace the whole test `live_video_seeks_on_next_and_prev_and_pauses_on_blank` with:

```rust
#[cfg(unix)]
#[test]
fn live_video_plays_on_go_and_pauses_on_blank() {
    use sda_media::{Player, State};
    use std::sync::Arc;
    let _env = env_lock();
    let fake = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
    ));
    // SAFETY: every test that touches env vars holds the env lock.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    unsafe { std::env::set_var("FAKE_FRAMES", "60") };
    let player =
        Arc::new(Player::open(&fake, std::path::Path::new("clip.mp4"), (320, 180)).unwrap());
    unsafe { std::env::remove_var("FAKE_FRAMES") };
    let mut app = app();
    let mut one = Presentation::default();
    one.load(
        "clip.mp4".into(),
        None,
        vec![SlideContent::Video("clip.mp4".into())],
        Source::Deck,
    );
    app.live.go_deck(one, Some(player.clone()));
    assert_eq!(player.state(), State::Playing, "going live starts playback");
    assert!(
        app.live.animating(),
        "a playing video keeps the frame clock on"
    );
    // One slide. Next has nowhere to go and the player stays.
    let _ = app.update(Msg::LiveNext);
    assert!(Arc::ptr_eq(app.live.player.as_ref().unwrap(), &player));
    let _ = app.update(Msg::LiveBlank);
    assert_eq!(player.state(), State::Paused, "blank pauses the video");
    let _ = app.update(Msg::LiveBlank);
    assert_eq!(player.state(), State::Playing, "unblank resumes it");
    let _ = app.update(Msg::LiveStop);
    assert_eq!(player.state(), State::Paused);
    assert!(app.live.player.is_none());
}
```

In `crates/sda-app/tests/videos_test.rs` replace the `assert!(matches!(app.live.present.source, ...))` block at lines 328 to 331 with:

```rust
        assert_eq!(app.live.present.source, sda_core::present::Source::Deck);
```

- [ ] **Step 8: Run the tests**

Run: `cargo test -p sda-app && cargo test -p sda-core`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
git add crates
git commit -m "feat(app): one lazy player per live video slide, arrows change the slide"
```

---

### Task 5: Deck state in the tab

**Files:**
- Modify: `crates/sda-app/Cargo.toml` the `image` line
- Modify: `crates/sda-app/src/msg/videos.rs`
- Modify: `crates/sda-app/src/state/videos.rs`
- Modify: `crates/sda-app/src/workers.rs`
- Modify: `crates/sda-app/src/app.rs`
- Modify: `crates/sda-app/src/view/videos.rs:39-75` the `picker` function
- Modify: `crates/sda-app/tests/videos_test.rs:194-218`, `:250-253`, `:309-317`
- Test: `crates/sda-app/tests/media_deck_test.rs`

**Interfaces:**
- Consumes: `Deck`, `Kind`, `kind_of`, `list_media`, `sda_media::thumb`, `LiveState::go_deck`, `replace_slides`, `workers::live_video`.
- Produces: `msg::videos::LoadedImage { full: Arc<RgbaImage>, thumb: Arc<RgbaImage> }`. `VideosMsg::{Add, FilesChosen(Vec<PathBuf>), Select(usize), MoveSelection(i32), MoveSelected(i32), Remove(usize), RemoveSelected, Clear, PresentFrom(usize), ImageLoaded(u64, Result<LoadedImage, String>), VideoProbed(u64, Result<(Duration, Arc<RgbaImage>), String>)}`. `OpenFile` and `FileChosen` are removed. `VideosState` fields `deck`, `selected`, `images`, `thumbs`, `durations`, `skipped`, `confirm_clear`. `picked` is removed. `state::videos::{deck_live(&App) -> bool, live_item(&App) -> Option<usize>, follow_live(&mut App), note_live(&mut App, String)}`. `pub(super) fn edit_deck(&mut App, impl FnOnce(&mut Deck))`. `workers::{load_image, video_meta, THUMB}`.

- [ ] **Step 1: Write the failing tests**

Create `crates/sda-app/tests/media_deck_test.rs`:

```rust
//! The media deck of the Media tab: add, select, remove, clear, present
//! and how a live deck follows edits.

use sda_app::msg::VideosMsg;
use sda_app::msg::videos::LoadedImage;
use sda_app::{App, Msg, Tab};
use sda_core::present::Source;
use std::path::PathBuf;
use std::sync::Arc;

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Videos));
    app
}

fn v(m: VideosMsg) -> Msg {
    Msg::Videos(m)
}

fn add(app: &mut App, names: &[&str]) {
    let paths = names.iter().map(PathBuf::from).collect();
    let _ = app.update(v(VideosMsg::FilesChosen(paths)));
}

fn loaded() -> LoadedImage {
    let px = Arc::new(image::RgbaImage::new(4, 4));
    LoadedImage {
        full: px.clone(),
        thumb: px,
    }
}

fn names(app: &App) -> Vec<String> {
    app.videos.deck.items().iter().map(|i| i.name()).collect()
}

fn abc() -> App {
    let mut app = app();
    add(&mut app, &["a.jpg", "b.jpg", "c.jpg"]);
    app
}

#[test]
fn files_chosen_become_rows_in_order_and_unknown_files_are_counted() {
    let mut app = app();
    add(&mut app, &["b.jpg", "a.mp4", "notes.txt"]);
    assert_eq!(names(&app), ["b.jpg", "a.mp4"]);
    assert_eq!(app.videos.skipped, 1);
    assert_eq!(app.videos.selected, Some(0));
}

#[test]
fn a_folder_adds_its_media_sorted_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["z.png", "A.jpg", "x.txt"] {
        std::fs::write(dir.path().join(f), b"").unwrap();
    }
    let mut app = app();
    let _ = app.update(v(VideosMsg::FilesChosen(vec![dir.path().to_path_buf()])));
    assert_eq!(names(&app), ["A.jpg", "z.png"]);
    assert_eq!(app.videos.skipped, 0);
}

#[test]
fn a_failed_image_keeps_its_row_and_gives_no_slide() {
    let mut app = abc();
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    assert_eq!(app.videos.deck.len(), 3);
    assert_eq!(app.videos.deck.items()[0].error.as_deref(), Some("bad file"));
    assert_eq!(app.videos.deck.slides().len(), 2);
}

#[test]
fn present_sends_the_deck_live_from_the_selected_item() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::Present));
    assert_eq!(app.live.present.source, Source::Deck);
    assert_eq!(app.live.present.slide_count(), 3);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.live.present.title, "b.jpg");
}

#[test]
fn the_selection_and_the_title_follow_the_live_slide() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.videos.selected, Some(1));
    assert_eq!(app.live.present.title, "b.jpg");
    let _ = app.update(Msg::LiveJump(3));
    assert_eq!(app.videos.selected, Some(2));
    assert_eq!(app.live.present.title, "c.jpg");
}

#[test]
fn the_live_item_cannot_be_removed_and_clear_is_off_while_live() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(v(VideosMsg::Remove(1)));
    assert_eq!(app.videos.deck.len(), 3);
    let _ = app.update(v(VideosMsg::Clear));
    let _ = app.update(v(VideosMsg::Clear));
    assert_eq!(app.videos.deck.len(), 3);
    // Removing the item before it keeps the live slide on screen.
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slide_count(), 2);
}

#[test]
fn a_deck_edit_while_live_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(v(VideosMsg::MoveSelected(-1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    assert_eq!(app.live.present.index, 0, "b.jpg is still on screen");
    assert_eq!(app.videos.selected, Some(0));
    add(&mut app, &["d.jpg"]);
    assert_eq!(app.live.present.slide_count(), 4);
}

#[test]
fn clear_asks_once() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.confirm_clear);
    assert_eq!(app.videos.deck.len(), 3);
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.deck.is_empty());
    assert_eq!(app.videos.selected, None);
    assert!(!app.videos.confirm_clear);
}

#[test]
fn a_loaded_image_reaches_a_live_deck() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Ok(loaded()))));
    assert!(app.live.bitmaps.contains_key(&PathBuf::from("a.jpg")));
    assert!(app.videos.thumbs.contains_key(&id));
}

#[test]
fn remove_selected_moves_the_selection_to_the_next_row() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(names(&app), ["a.jpg", "c.jpg"]);
    assert_eq!(app.videos.selected, Some(1));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(app.videos.selected, Some(0));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(app.videos.selected, None);
}

#[test]
fn move_selection_clamps_at_both_ends() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::MoveSelection(-1)));
    assert_eq!(app.videos.selected, Some(0));
    let _ = app.update(v(VideosMsg::MoveSelection(5)));
    assert_eq!(app.videos.selected, Some(2));
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sda-app --test media_deck_test`
Expected: FAIL, `no variant FilesChosen` and `could not find LoadedImage`.

- [ ] **Step 3: Messages**

In `crates/sda-app/Cargo.toml` change the `image` features to `["png", "jpeg", "gif", "webp", "bmp", "tiff"]`.

In `crates/sda-app/src/msg/videos.rs` add the imports and the struct, remove `OpenFile` and `FileChosen`, and add the new variants before `Opened`:

```rust
use image::RgbaImage;
use std::time::Duration;

/// A decoded deck image and its row thumbnail.
#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub full: Arc<RgbaImage>,
    pub thumb: Arc<RgbaImage>,
}
```

```rust
    /// Open the picker for files to add to the deck.
    Add,
    /// Files and folders to add, from the picker or a drop.
    FilesChosen(Vec<PathBuf>),
    Select(usize),
    /// Move the selection by rows, the Up and Down keys.
    MoveSelection(i32),
    /// Move the selected item by rows.
    MoveSelected(i32),
    Remove(usize),
    RemoveSelected,
    /// Empty the deck. The first press asks, the second clears.
    Clear,
    /// Send the deck live starting at this item.
    PresentFrom(usize),
    /// The decoded image of the item with this id.
    ImageLoaded(u64, Result<LoadedImage, String>),
    /// Duration and one frame of the video with this id.
    VideoProbed(u64, Result<(Duration, Arc<RgbaImage>), String>),
```

Change the doc of `Present` to `/// Send the deck live starting at the selected item.`

- [ ] **Step 4: Workers**

In `crates/sda-app/src/workers.rs` add:

```rust
/// The size of a row thumbnail.
pub const THUMB: (u32, u32) = (160, 90);

/// Decode the image of deck item `id` and scale it down to fit `max`.
pub fn load_image(id: u64, path: PathBuf, max: (u32, u32)) -> Task<Msg> {
    Task::perform(blocking(move || decode_image(&path, max)), move |r| {
        Msg::Videos(crate::msg::VideosMsg::ImageLoaded(
            id,
            r.and_then(|inner| inner),
        ))
    })
}

/// Decode `path`, turn it by its EXIF orientation and fit it inside `max`.
/// A smaller image keeps its size.
fn decode_image(path: &Path, max: (u32, u32)) -> Result<crate::msg::videos::LoadedImage, String> {
    use image::ImageDecoder;
    let text = |e: image::ImageError| format!("{}: {e}", path.display());
    let mut decoder = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_decoder()
        .map_err(text)?;
    let orientation = decoder.orientation().map_err(text)?;
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(text)?;
    img.apply_orientation(orientation);
    if img.width() > max.0 || img.height() > max.1 {
        img = img.resize(max.0, max.1, image::imageops::FilterType::Triangle);
    }
    let thumb = img.thumbnail(THUMB.0, THUMB.1).into_rgba8();
    Ok(crate::msg::videos::LoadedImage {
        full: Arc::new(img.into_rgba8()),
        thumb: Arc::new(thumb),
    })
}

/// Probe the video of deck item `id` and grab one frame for its row.
pub fn video_meta(id: u64, path: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let ffmpeg = downloader::ensure_ffmpeg().map_err(|e| e.to_string())?;
            sda_media::thumb(&ffmpeg, &path, THUMB)
                .map(|(info, frame)| (info.duration, Arc::new(frame)))
                .map_err(|e| e.to_string())
        }),
        move |r| {
            Msg::Videos(crate::msg::VideosMsg::VideoProbed(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_image_fits_inside_max_and_never_upscales() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.png");
        image::RgbaImage::new(400, 100).save(&big).unwrap();
        let out = decode_image(&big, (200, 200)).unwrap();
        assert_eq!(out.full.dimensions(), (200, 50));
        assert!(out.thumb.width() <= THUMB.0 && out.thumb.height() <= THUMB.1);
        let small = dir.path().join("small.png");
        image::RgbaImage::new(8, 6).save(&small).unwrap();
        assert_eq!(decode_image(&small, (200, 200)).unwrap().full.dimensions(), (8, 6));
        assert!(decode_image(&dir.path().join("missing.png"), (200, 200)).is_err());
    }
}
```

- [ ] **Step 5: State**

In `crates/sda-app/src/state/videos.rs`:

Add the imports:

```rust
use ::image::RgbaImage;
use sda_core::deck::Deck;
use sda_core::media::{self, Kind};
use sda_core::present::{Presentation, Source};
use std::collections::{HashMap, VecDeque};
```

In `VideosState` remove `picked` and add:

```rust
    /// The media deck. Lives for the session only.
    pub deck: Deck,
    /// Index of the selected deck row.
    pub selected: Option<usize>,
    /// Decoded deck images by path. The live state prunes its own map, so
    /// the deck keeps these and shares the `Arc` on Present.
    pub images: HashMap<PathBuf, Arc<RgbaImage>>,
    /// Row thumbnails by item id.
    pub thumbs: HashMap<u64, image::Handle>,
    /// Video durations by item id.
    pub durations: HashMap<u64, Duration>,
    /// Item ids waiting for their loader.
    queue: VecDeque<u64>,
    /// True while one loader runs.
    loading: bool,
    /// Files of the last add that are not media.
    pub skipped: usize,
    /// Clear was pressed once and waits for the second press.
    pub confirm_clear: bool,
```

In `Default` remove `picked: None,` and add:

```rust
            deck: Deck::default(),
            selected: None,
            images: HashMap::new(),
            thumbs: HashMap::new(),
            durations: HashMap::new(),
            queue: VecDeque::new(),
            loading: false,
            skipped: 0,
            confirm_clear: false,
```

Add these functions after `release_preview`:

```rust
/// True while the media deck is what is live.
pub fn deck_live(app: &App) -> bool {
    app.live.present.source == Source::Deck
}

/// The deck item the live slide belongs to.
pub fn live_item(app: &App) -> Option<usize> {
    if !deck_live(app) {
        return None;
    }
    app.videos.deck.item_of_slide(app.live.present.index)
}

fn selected_path(app: &App) -> Option<PathBuf> {
    let v = &app.videos;
    v.deck.items().get(v.selected?).map(|i| i.path.clone())
}

/// Hand the decoded deck images to the live state. Clones of an `Arc`.
fn share_images(app: &mut App) {
    let images = app
        .videos
        .images
        .iter()
        .map(|(p, i)| (p.clone(), i.clone()));
    app.live.bitmaps.extend(images);
}

/// Change the deck through `f`. A live deck gets the new slides at once
/// and keeps the slide on screen, found again by item and page.
pub(super) fn edit_deck(app: &mut App, f: impl FnOnce(&mut Deck)) {
    let live = deck_live(app);
    let at = live
        .then(|| app.videos.deck.position_of(app.live.present.index))
        .flatten();
    f(&mut app.videos.deck);
    if !live {
        return;
    }
    let deck = &app.videos.deck;
    let index = at.and_then(|(id, page)| deck.slide_at(id, page)).unwrap_or(0);
    let slides = deck.slides();
    share_images(app);
    app.live.replace_slides(slides, index);
}

/// After a live slide change on the deck. The selection, the Live strip
/// title and the transport follow the live slide.
pub fn follow_live(app: &mut App) {
    let Some(i) = live_item(app) else {
        return;
    };
    let item = &app.videos.deck.items()[i];
    let (name, path) = (item.name(), item.path.clone());
    app.live.present.title = name;
    let v = &mut app.videos;
    v.selected = Some(i);
    v.scrub = None;
    v.opening = false;
    v.error = None;
    v.player = app.live.player.clone().filter(|p| p.file() == path);
}

/// Show `error` on the row of the live item.
pub fn note_live(app: &mut App, error: String) {
    let Some(i) = live_item(app) else {
        return;
    };
    let id = app.videos.deck.items()[i].id;
    if let Some(item) = app.videos.deck.item_mut(id) {
        item.note = Some(error);
    }
}

fn thumb_handle(img: &RgbaImage) -> image::Handle {
    image::Handle::from_rgba(img.width(), img.height(), img.as_raw().clone())
}

/// Mark item `id` as failed. It keeps its row and loses its slides.
fn fail(app: &mut App, id: u64, error: String) {
    log::warn!("media item failed to load: {error}");
    edit_deck(app, |deck| {
        if let Some(item) = deck.item_mut(id) {
            item.slides.clear();
            item.error = Some(error);
        }
    });
}

/// Add files and the media inside folders to the end of the deck.
fn add(app: &mut App, paths: Vec<PathBuf>) -> Task<Msg> {
    let mut files = Vec::new();
    for p in paths {
        if p.is_dir() {
            files.extend(media::list_media(&p));
        } else {
            files.push(p);
        }
    }
    let mut ids = Vec::new();
    let mut skipped = 0;
    edit_deck(app, |deck| {
        for p in files {
            match media::kind_of(&p) {
                Some(kind) => ids.push(deck.push(p, kind)),
                None => skipped += 1,
            }
        }
    });
    let v = &mut app.videos;
    v.skipped += skipped;
    v.confirm_clear = false;
    v.queue.extend(ids);
    let first = v.selected.is_none() && !v.deck.is_empty();
    let selected = if first { select(app, 0) } else { Task::none() };
    Task::batch([selected, load_next(app)])
}

/// Start the loader of the next queued item. One file loads at a time, so
/// a drop of 200 photos never decodes them all at once.
fn load_next(app: &mut App) -> Task<Msg> {
    if app.videos.loading {
        return Task::none();
    }
    let max = projector_size(app);
    let v = &mut app.videos;
    while let Some(id) = v.queue.pop_front() {
        let Some(item) = v.deck.items().iter().find(|i| i.id == id) else {
            continue;
        };
        let path = item.path.clone();
        let task = match item.kind {
            Kind::Image => crate::workers::load_image(id, path, max),
            Kind::Video => crate::workers::video_meta(id, path),
            // Task 9 loads pptx files. Until then the row has no slides.
            Kind::Pptx => continue,
        };
        v.loading = true;
        return task;
    }
    Task::none()
}

/// Select row `i` and get its preview ready. A video opens a preview
/// player, or shares the live one when it is the live slide.
fn select(app: &mut App, i: usize) -> Task<Msg> {
    let Some(item) = app.videos.deck.items().get(i) else {
        return Task::none();
    };
    let video = item.kind == Kind::Video && item.error.is_none();
    let path = item.path.clone();
    let live = app
        .live
        .player
        .clone()
        .filter(|p| live_item(app) == Some(i) && p.file() == path);
    let max = projector_size(app);
    let v = &mut app.videos;
    v.selected = Some(i);
    v.scrub = None;
    v.error = None;
    if !video {
        v.player = None;
        v.opening = false;
        return Task::none();
    }
    if let Some(p) = live {
        v.player = Some(p);
        v.opening = false;
        return Task::none();
    }
    if v.player.as_ref().is_some_and(|p| p.file() == path) {
        return Task::none();
    }
    v.player = None;
    v.opening = true;
    crate::workers::open_video(path, max)
}

/// Remove row `i`. The live item stays.
fn remove(app: &mut App, i: usize) -> Task<Msg> {
    if live_item(app) == Some(i) {
        return Task::none();
    }
    let mut gone = None;
    edit_deck(app, |deck| gone = deck.remove(i));
    let Some(item) = gone else {
        return Task::none();
    };
    let v = &mut app.videos;
    v.confirm_clear = false;
    v.thumbs.remove(&item.id);
    v.durations.remove(&item.id);
    if !v.deck.items().iter().any(|other| other.path == item.path) {
        v.images.remove(&item.path);
    }
    let Some(sel) = v.selected else {
        return Task::none();
    };
    if v.deck.is_empty() {
        v.selected = None;
        v.player = None;
        v.opening = false;
        return Task::none();
    }
    if sel == i {
        let next = i.min(v.deck.len() - 1);
        return select(app, next);
    }
    if sel > i {
        v.selected = Some(sel - 1);
    }
    Task::none()
}

/// Send the deck live, starting at the first slide of item `item`.
fn present_from(app: &mut App, item: usize) -> Task<Msg> {
    let deck = &app.videos.deck;
    let slides = deck.slides();
    if slides.is_empty() {
        return Task::none();
    }
    let start = deck.slide_range(item).start.min(slides.len() - 1);
    let mut p = Presentation::default();
    p.load(String::new(), None, slides, Source::Deck);
    p.jump(start + 1);
    share_images(app);
    let player = app.videos.player.clone();
    app.live.go_deck(p, player);
    follow_live(app);
    let max = projector_size(app);
    crate::workers::live_video(&mut app.live, max)
}
```

In `update` replace the `OpenFile`, `FileChosen(None)`, `FileChosen(Some(path))`, both `Opened` arms and the `Present` arm with:

```rust
        VideosMsg::Add => {
            v.skipped = 0;
            let start = selected_path(app)
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| dir(app));
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_directory(start)
                        .pick_files()
                        .await
                        .map(|hs| hs.iter().map(|h| h.path().to_path_buf()).collect())
                        .unwrap_or_default()
                },
                |p: Vec<PathBuf>| Msg::Videos(VideosMsg::FilesChosen(p)),
            );
        }
        VideosMsg::FilesChosen(paths) => return add(app, paths),
        VideosMsg::Select(i) => {
            v.confirm_clear = false;
            return select(app, i);
        }
        VideosMsg::MoveSelection(by) => {
            let len = v.deck.len();
            if len == 0 {
                return Task::none();
            }
            let cur = v.selected.unwrap_or(0) as i64;
            let next = (cur + by as i64).clamp(0, len as i64 - 1) as usize;
            return select(app, next);
        }
        VideosMsg::MoveSelected(by) => {
            let Some(from) = v.selected else {
                return Task::none();
            };
            let to = (from as i64 + by as i64).clamp(0, v.deck.len() as i64 - 1) as usize;
            edit_deck(app, |deck| deck.move_item(from, to));
            app.videos.selected = Some(to);
        }
        VideosMsg::Remove(i) => return remove(app, i),
        VideosMsg::RemoveSelected => {
            if let Some(i) = v.selected {
                return remove(app, i);
            }
        }
        VideosMsg::Clear => {
            if deck_live(app) || app.videos.deck.is_empty() {
                return Task::none();
            }
            let v = &mut app.videos;
            if !v.confirm_clear {
                v.confirm_clear = true;
                return Task::none();
            }
            v.deck.clear();
            v.selected = None;
            v.images.clear();
            v.thumbs.clear();
            v.durations.clear();
            v.queue.clear();
            v.skipped = 0;
            v.confirm_clear = false;
            v.player = None;
            v.opening = false;
            v.error = None;
        }
        VideosMsg::ImageLoaded(id, result) => {
            v.loading = false;
            match result {
                Ok(img) => {
                    if let Some(i) = v.deck.index_of(id) {
                        let path = v.deck.items()[i].path.clone();
                        v.images.insert(path, img.full);
                        v.thumbs.insert(id, thumb_handle(&img.thumb));
                        // A live deck draws the image as soon as it is decoded.
                        edit_deck(app, |_| {});
                    }
                }
                Err(e) => fail(app, id, e),
            }
            return load_next(app);
        }
        VideosMsg::VideoProbed(id, result) => {
            v.loading = false;
            match result {
                Ok((duration, frame)) => {
                    v.durations.insert(id, duration);
                    v.thumbs.insert(id, thumb_handle(&frame));
                }
                Err(e) => fail(app, id, e),
            }
            return load_next(app);
        }
        // A result for an older selection is dropped. The newer one is
        // still opening.
        VideosMsg::Opened(Ok(player)) => {
            let wanted = selected_path(app).as_deref() == Some(player.file());
            let v = &mut app.videos;
            if v.opening && wanted {
                v.opening = false;
                v.scrub = None;
                player.set_volume(v.volume);
                v.player = Some(player);
            }
        }
        VideosMsg::Opened(Err(e)) => {
            v.scrub = None;
            if v.opening {
                v.opening = false;
                v.error = Some(e);
            }
        }
        VideosMsg::Present => {
            let i = v.selected.unwrap_or(0);
            return present_from(app, i);
        }
        VideosMsg::PresentFrom(i) => return present_from(app, i),
```

Delete `release_preview`. Nothing calls it now.

- [ ] **Step 6: App wiring**

In `crates/sda-app/src/app.rs` make `after_live_move` follow the deck:

```rust
    fn after_live_move(&mut self) -> Task<Msg> {
        videos::follow_live(self);
        let max = videos::projector_size(self);
        workers::live_video(&mut self.live, max)
    }
```

and replace the body of the `LiveVideoOpened` arm:

```rust
            Msg::LiveVideoOpened(path, result) => {
                if let Ok(p) = &result {
                    p.set_volume(self.videos.volume);
                }
                if let Some(e) = self.live.install_player(&path, result) {
                    log::warn!("live video {} failed: {e}", path.display());
                    videos::note_live(self, e);
                }
                videos::follow_live(self);
            }
```

- [ ] **Step 7: Keep the view compiling**

Task 6 rebuilds the view. For now, in `picker` in `crates/sda-app/src/view/videos.rs` change `VideosMsg::OpenFile` to `VideosMsg::Add` and replace `match &v.picked { Some(p) => {` and its name lookup with:

```rust
    match v.selected.and_then(|i| v.deck.items().get(i)) {
        Some(item) => {
            let name = item.name();
```

- [ ] **Step 8: Move the old picker tests to the deck**

In `crates/sda-app/tests/videos_test.rs`:

Replace the body of `choosing_a_file_marks_it_opening_and_a_failure_shows_the_reason` with:

```rust
    let mut app = app();
    let path = PathBuf::from("/clips/intro.mp4");
    let _ = app.update(Msg::Videos(VideosMsg::FilesChosen(vec![path])));
    assert_eq!(app.videos.selected, Some(0));
    assert!(app.videos.opening);
    let _ = app.update(Msg::Videos(VideosMsg::Opened(Err("Invalid data".into()))));
    assert!(!app.videos.opening);
    assert_eq!(app.videos.error.as_deref(), Some("Invalid data"));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Invalid data").is_ok());
    assert!(ui.find("intro.mp4").is_ok());
```

In `opened_app` replace the `FileChosen` update with:

```rust
        let _ = app.update(Msg::Videos(VideosMsg::FilesChosen(vec![PathBuf::from(
            "clip.mp4",
        )])));
```

In `a_late_open_for_an_older_pick_is_dropped` replace the two `FileChosen` updates with:

```rust
        let _ = app.update(Msg::Videos(VideosMsg::FilesChosen(vec![
            PathBuf::from("clip.mp4"),
            PathBuf::from("other.mp4"),
        ])));
        let _ = app.update(Msg::Videos(VideosMsg::Select(1)));
```

- [ ] **Step 9: Run the tests**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 10: Commit**

```bash
git add crates
git commit -m "feat(app): the media deck state, loaders and live sync"
```

---

### Task 6: The deck card and the preview

**Files:**
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-core/tests/i18n_test.rs:60`
- Modify: `crates/sda-app/src/state/videos.rs`
- Modify: `crates/sda-app/src/view/videos.rs:1-204`
- Modify: `crates/sda-app/tests/videos_test.rs:194-203`
- Test: `crates/sda-app/tests/media_deck_test.rs`

**Interfaces:**
- Consumes: everything Task 5 produces.
- Produces: strings `media_add`, `media_clear`, `media_clear_confirm`, `media_drop_hint`, `media_skipped_fmt`. `videos_open_file` and `videos_pick_hint` are removed. `state::videos::preview_scene(&App) -> Option<Arc<sda_render::Scene>>`. `view::videos::slide_label(Range<usize>) -> String`.

- [ ] **Step 1: Write the failing tests**

Add to the imports of `crates/sda-app/tests/media_deck_test.rs`:

```rust
use iced_test::Simulator;
```

and append:

```rust
fn drain(app: &mut App, ui: Simulator<'_, Msg>) {
    let msgs: Vec<Msg> = ui.into_messages().collect();
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn an_empty_deck_shows_the_drop_hint_and_add_files() {
    let app = app();
    let mut ui = Simulator::new(app.view_operator());
    let s = &app.core.strings;
    assert!(ui.find(&*s.media_add).is_ok());
    assert!(ui.find(&*s.media_drop_hint).is_ok());
    assert!(ui.find(&*s.play).is_err());
    assert!(ui.find(&*s.videos_download.to_uppercase()).is_ok());
}

#[test]
fn rows_show_the_name_and_the_load_error() {
    let mut app = abc();
    let id = app.videos.deck.items()[1].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("a.jpg").is_ok());
    assert!(ui.find("b.jpg").is_ok());
    assert!(ui.find("bad file").is_ok());
    assert!(ui.find(&*app.core.strings.media_drop_hint).is_err());
}

#[test]
fn clicking_a_row_selects_it() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click("c.jpg").unwrap();
    drain(&mut app, ui);
    assert_eq!(app.videos.selected, Some(2));
}

#[test]
fn the_clear_button_asks_before_it_clears() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.media_clear).unwrap();
    drain(&mut app, ui);
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.media_clear_confirm).unwrap();
    drain(&mut app, ui);
    assert!(app.videos.deck.is_empty());
}

#[test]
fn the_skipped_count_is_shown() {
    let mut app = app();
    add(&mut app, &["a.jpg", "notes.txt", "todo.md"]);
    let line = app.core.strings.media_skipped_fmt.replace("{}", "2");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*line).is_ok());
}
```

Delete the test `empty_tab_offers_open_file_and_no_transport` from `crates/sda-app/tests/videos_test.rs`. The first new test replaces it.

Run: `cargo test -p sda-app --test media_deck_test`
Expected: FAIL, `no field media_add`.

- [ ] **Step 2: Strings**

In `crates/sda-core/src/i18n.rs` remove `videos_open_file` and `videos_pick_hint` from the struct, from `as_fields` and from the three language blocks. Add five fields after `videos_ended` in the struct and in `as_fields`:

```rust
    pub media_add: String,
    pub media_clear: String,
    pub media_clear_confirm: String,
    pub media_drop_hint: String,
    pub media_skipped_fmt: String, // one `{}` = file count
```

```rust
            &self.media_add,
            &self.media_clear,
            &self.media_clear_confirm,
            &self.media_drop_hint,
            &self.media_skipped_fmt,
```

English, after `videos_ended`:

```rust
            media_add: "Add files…".into(),
            media_clear: "Clear".into(),
            media_clear_confirm: "Clear the deck?".into(),
            media_drop_hint: "Drop photos, videos or presentations here.".into(),
            media_skipped_fmt: "{} files skipped, not media.".into(),
```

Italian:

```rust
            media_add: "Aggiungi file…".into(),
            media_clear: "Svuota".into(),
            media_clear_confirm: "Svuotare la lista?".into(),
            media_drop_hint: "Trascina qui foto, video o presentazioni.".into(),
            media_skipped_fmt: "{} file ignorati, non sono media.".into(),
```

Romanian:

```rust
            media_add: "Adaugă fișiere…".into(),
            media_clear: "Golește".into(),
            media_clear_confirm: "Golești lista?".into(),
            media_drop_hint: "Trage aici fotografii, videoclipuri sau prezentări.".into(),
            media_skipped_fmt: "{} fișiere omise, nu sunt media.".into(),
```

In `crates/sda-core/tests/i18n_test.rs` change the count from `216` to `219`.

- [ ] **Step 3: The preview scene**

Add to `crates/sda-app/src/state/videos.rs`:

```rust
/// The frame the preview card draws for the selected item. `None` while
/// its image or its player is not ready.
pub fn preview_scene(app: &App) -> Option<Arc<sda_render::Scene>> {
    use sda_core::resolve::SlideContent;
    use sda_render::{BackgroundState, Layer, Scene};
    let v = &app.videos;
    let item = v.deck.items().get(v.selected?)?;
    let layer = match item.slides.first()? {
        SlideContent::Image(p) => Layer::Image(v.images.get(p)?.clone()),
        SlideContent::Video(_) => Layer::Video(v.player.as_ref()?.frames()),
        // Task 9 previews pptx pages.
        _ => return None,
    };
    Some(Arc::new(Scene {
        size: (1280, 720),
        background: BackgroundState::Solid(sda_core::theme::Rgba::BLACK),
        background_opacity: 1.0,
        current: Some(layer),
        outgoing: None,
        transition: sda_core::theme::Transition::default(),
        blank: false,
        now_secs: 0.0,
    }))
}
```

- [ ] **Step 4: The view**

In `crates/sda-app/src/view/videos.rs`:

Change the module doc to:

```rust
//! Media tab view. Owned by the Media tab task. The deck on the left, the
//! preview and its transport in the middle, the downloader and its history
//! on the right.
```

Add `mouse_area` to the `iced::widget` import list and add:

```rust
use sda_core::deck::Item;
use sda_core::media::Kind;
```

Replace `PICKER_W` with `const DECK_W: f32 = 300.0;` and in `show` replace `picker(app)` with `deck(app)`.

Replace `picker` and `preview` with:

```rust
/// The slide numbers of a row: `3`, `4-9`, or nothing for no slides.
pub fn slide_label(range: std::ops::Range<usize>) -> String {
    match range.len() {
        0 => String::new(),
        1 => (range.start + 1).to_string(),
        _ => format!("{}-{}", range.start + 1, range.end),
    }
}

fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Image => Icon::Monitor,
        Kind::Video => Icon::Play,
        Kind::Pptx => Icon::BookOpen,
    }
}

/// The deck: its head, then the rows, or the drop hint when it is empty.
fn deck(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let muted = ui_theme::palette().muted;
    let add = button(labeled(None, &s.media_add, 13.0, None))
        .padding([6, 12])
        .style(ui_theme::accent_button)
        .on_press(Msg::Videos(VideosMsg::Add));
    let clear_label = if v.confirm_clear {
        &s.media_clear_confirm
    } else {
        &s.media_clear
    };
    let can_clear = !v.deck.is_empty() && !videos::deck_live(app);
    let head = row![
        ui_theme::section_label(&s.tab_videos),
        space::horizontal(),
        add,
        ghost(
            clear_label,
            can_clear.then_some(Msg::Videos(VideosMsg::Clear))
        ),
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_y(Alignment::Center);
    let body: Element<'_, Msg> = if v.deck.is_empty() {
        container(text(&s.media_drop_hint).size(13).color(muted).center())
            .center(Fill)
            .into()
    } else {
        let mut rows = column![].spacing(4);
        for (i, item) in v.deck.items().iter().enumerate() {
            rows = rows.push(deck_row(app, i, item));
        }
        scrollable(container(rows).padding(iced::Padding::ZERO.right(10)))
            .height(Fill)
            .into()
    };
    let mut col = column![head, body].spacing(ui_theme::SPACING);
    if v.skipped > 0 {
        let line = s.media_skipped_fmt.replace("{}", &v.skipped.to_string());
        col = col.push(text(line).size(12).color(muted));
    }
    card(col).width(DECK_W).height(Fill).into()
}

/// One deck row: slide number, thumbnail, name, then the remove button.
fn deck_row<'a>(app: &'a App, i: usize, item: &'a Item) -> Element<'a, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let muted = ui_theme::palette().muted;
    let thumb: Element<'a, Msg> = match v.thumbs.get(&item.id) {
        Some(h) => image(h.clone()).width(64).height(36).into(),
        None => icon(kind_icon(item.kind), 16.0).color(muted).center().into(),
    };
    let mut meta = column![
        text(item.name())
            .size(13)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(2)
    .width(Fill);
    if let Some(e) = item.error.as_ref().or(item.note.as_ref()) {
        let danger = ui_theme::theme().palette().danger;
        meta = meta.push(text(e.as_str()).size(11).color(danger));
    } else if let Some(d) = v.durations.get(&item.id) {
        meta = meta.push(text(format_time(*d)).size(11).color(muted));
    }
    let is_live = videos::live_item(app) == Some(i);
    let mut line = row![
        text(slide_label(v.deck.slide_range(i)))
            .size(12)
            .color(muted)
            .width(34),
        container(thumb)
            .width(64)
            .height(36)
            .align_x(iced::Center)
            .align_y(iced::Center)
            .style(ui_theme::thumb_frame),
        meta,
    ]
    .spacing(ui_theme::SPACING / 2.0)
    .align_y(Alignment::Center);
    if is_live {
        line = line.push(
            container(text(&s.live).size(11))
                .padding([2, 6])
                .style(ui_theme::chip),
        );
    }
    let body = container(line)
        .padding(6)
        .width(Fill)
        .style(ui_theme::verse_row(v.selected == Some(i)));
    let area = mouse_area(body)
        .on_press(Msg::Videos(VideosMsg::Select(i)))
        .on_double_click(Msg::Videos(VideosMsg::PresentFrom(i)));
    let remove = button(icon(Icon::X, 13.0))
        .padding(6)
        .style(ui_theme::ghost_button)
        .on_press_maybe((!is_live).then_some(Msg::Videos(VideosMsg::Remove(i))));
    row![area, remove]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// The preview frame, the transport of a video and the Present button.
fn preview(app: &App) -> Element<'_, Msg> {
    let s = &app.core.strings;
    let v = &app.videos;
    let frame: Element<'_, Msg> = match (videos::preview_scene(app), app.gpu_ok) {
        (Some(scene), true) => scene_view(key("video_preview"), scene),
        (Some(_), false) => text(&s.gpu_unavailable).size(13).center().into(),
        (None, _) if v.selected.is_some() => text(&s.videos_opening)
            .size(13)
            .color(ui_theme::palette().muted)
            .center()
            .into(),
        (None, _) => space::horizontal().into(),
    };
    let frame = container(frame)
        .width(Fill)
        .height(Fill)
        .align_x(iced::Center)
        .align_y(iced::Center)
        .style(ui_theme::thumb_frame);
    let mut col = column![ui_theme::section_label(&s.preview), frame].spacing(ui_theme::SPACING);
    if let Some(e) = &v.error {
        let danger = ui_theme::theme().palette().danger;
        col = col.push(text(e.as_str()).size(12).color(danger));
    }
    if let Some(p) = &v.player {
        col = col.push(transport(app, p));
    }
    let has_slides = v.deck.items().iter().any(|i| !i.slides.is_empty());
    let present = button(labeled(
        Some(Icon::Play),
        &s.bible_present_selected,
        13.0,
        Some(Action::Present),
    ))
    .padding([6, 14])
    .style(ui_theme::accent_button)
    .on_press_maybe(has_slides.then_some(Msg::Videos(VideosMsg::Present)));
    col = col.push(row![space::horizontal(), present]);
    card(col).width(Fill).height(Fill).into()
}
```

In `transport` delete the `present` button and take `present` out of the last `row!`, so it reads `row![back, toggle, fwd, state_hint, vol_row]`.

Add to the `tests` module at the end of the file:

```rust
    #[test]
    fn slide_label_reads_one_slide_a_range_and_nothing() {
        use super::slide_label;
        assert_eq!(slide_label(2..3), "3");
        assert_eq!(slide_label(3..9), "4-9");
        assert_eq!(slide_label(4..4), "");
    }
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app && cargo test -p sda-core --test i18n_test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat(app): deck card with thumbnails and a preview for every item"
```

---

### Task 7: Drag to reorder and file drop

**Files:**
- Modify: `crates/sda-app/src/msg/videos.rs`
- Modify: `crates/sda-app/src/msg.rs`
- Modify: `crates/sda-app/src/state/videos.rs`
- Modify: `crates/sda-app/src/view/videos.rs` the `deck` and `deck_row` functions
- Modify: `crates/sda-app/src/ui_theme.rs` after `card`
- Modify: `crates/sda-app/src/shortcuts.rs:160-164`
- Modify: `crates/sda-app/src/app.rs:59-67`, `:258`, `:338-351`
- Test: `crates/sda-app/tests/media_deck_test.rs`

**Interfaces:**
- Consumes: `edit_deck`, `Deck::ids`, `Deck::reorder`, `Deck::index_of`.
- Produces: `VideosMsg::{Press(usize), Enter(usize), Release, CancelDrag}`. `state::videos::Drag { id: u64, before: Vec<u64> }`. `VideosState::{drag: Option<Drag>, hover: bool}`. `Msg::FileDropped(window::Id, PathBuf)`, `Msg::FilesHover(window::Id, bool)`. `ui_theme::card_hover`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/sda-app/tests/media_deck_test.rs`:

```rust
#[test]
fn dragging_a_row_reorders_at_once_and_release_ends_the_drag() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    assert!(app.videos.drag.is_some());
    let _ = app.update(v(VideosMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(app.videos.selected, Some(2));
    let _ = app.update(v(VideosMsg::Enter(1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let _ = app.update(v(VideosMsg::Release));
    assert!(app.videos.drag.is_none());
    // No drag runs, so entering a row does nothing.
    let _ = app.update(v(VideosMsg::Enter(0)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
}

#[test]
fn escape_cancels_a_drag_and_restores_the_order() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Enter(2)));
    let _ = app.update(Msg::Clear);
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
    assert!(app.videos.drag.is_none());
    assert_eq!(app.videos.selected, Some(0));
}

#[test]
fn a_press_without_a_move_is_a_plain_select() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(1)));
    let _ = app.update(v(VideosMsg::Release));
    assert_eq!(app.videos.selected, Some(1));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn a_drag_on_a_live_deck_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(app.live.present.index, 1, "c.jpg is still on screen");
}

#[test]
fn a_dropped_file_adds_a_row_and_opens_the_media_tab() {
    let mut app = App::for_test();
    let operator = app.operator;
    let _ = app.update(Msg::FilesHover(operator, true));
    assert!(app.videos.hover);
    let _ = app.update(Msg::FileDropped(operator, PathBuf::from("a.jpg")));
    assert_eq!(app.tab, Tab::Videos);
    assert_eq!(names(&app), ["a.jpg"]);
    assert!(!app.videos.hover);
    // A drop on another window is ignored.
    let other = iced::window::Id::unique();
    let _ = app.update(Msg::FileDropped(other, PathBuf::from("b.jpg")));
    assert_eq!(app.videos.deck.len(), 1);
}

#[test]
fn a_left_release_ends_the_row_drag_on_the_media_tab_only() {
    use sda_app::msg::BibleMsg;
    let release = || {
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
            iced::mouse::Button::Left,
        ))
    };
    let id = iced::window::Id::unique();
    let status = iced::event::Status::Ignored;
    assert!(matches!(
        sda_app::shortcuts::filter(release(), status, id, Tab::Videos),
        Some(Msg::Videos(VideosMsg::Release))
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(release(), status, id, Tab::Bible),
        Some(Msg::Bible(BibleMsg::Release))
    ));
}
```

Run: `cargo test -p sda-app --test media_deck_test`
Expected: FAIL, `no variant Press` and `no variant FileDropped`.

- [ ] **Step 2: Messages and state**

In `crates/sda-app/src/msg/videos.rs` add after `Select`:

```rust
    /// The left button went down on a row. Selects it and starts a drag.
    Press(usize),
    /// The pointer entered a row. Moves the dragged item there.
    Enter(usize),
    /// The left button came up anywhere. Ends a drag.
    Release,
    /// Esc. Ends a drag and restores the order from before the press.
    CancelDrag,
```

In `crates/sda-app/src/msg.rs` add to `Msg` after `WindowResized`:

```rust
    /// A file was dropped on this window.
    FileDropped(window::Id, PathBuf),
    /// Files hover over this window, or left it.
    FilesHover(window::Id, bool),
```

In `crates/sda-app/src/state/videos.rs` add:

```rust
/// A row drag in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    /// The dragged item.
    pub id: u64,
    /// The item order from before the press, for Esc.
    pub before: Vec<u64>,
}
```

Add to `VideosState`:

```rust
    /// The row drag in progress.
    pub drag: Option<Drag>,
    /// Files hover over the window. The deck card shows an accent edge.
    pub hover: bool,
```

with `drag: None, hover: false,` in `Default`.

Add the arms to `update`:

```rust
        VideosMsg::Press(i) => {
            v.confirm_clear = false;
            let Some(id) = v.deck.items().get(i).map(|item| item.id) else {
                return Task::none();
            };
            v.drag = Some(Drag {
                id,
                before: v.deck.ids(),
            });
            return select(app, i);
        }
        VideosMsg::Enter(to) => {
            let Some(from) = v.drag.as_ref().and_then(|d| v.deck.index_of(d.id)) else {
                return Task::none();
            };
            if from != to && to < v.deck.len() {
                edit_deck(app, |deck| deck.move_item(from, to));
                app.videos.selected = Some(to);
            }
        }
        VideosMsg::Release => v.drag = None,
        VideosMsg::CancelDrag => {
            v.confirm_clear = false;
            if let Some(drag) = v.drag.take() {
                edit_deck(app, |deck| deck.reorder(&drag.before));
                app.videos.selected = app.videos.deck.index_of(drag.id);
            }
        }
```

In the `Clear` arm add `v.drag = None;` next to the other resets.

- [ ] **Step 3: The global release, Esc and the window events**

In `crates/sda-app/src/shortcuts.rs` replace the release block in `filter` with:

```rust
    // A release can land outside every row. It must still end a drag. Both
    // messages do nothing when no drag runs.
    if let Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) = event {
        return Some(if tab == Tab::Videos {
            Msg::Videos(VideosMsg::Release)
        } else {
            Msg::Bible(BibleMsg::Release)
        });
    }
```

In `crates/sda-app/src/app.rs` replace `window_geometry` and its doc with:

```rust
/// Operator window moves, resizes and file drops. Other window events are
/// dropped here so `update` never sees a redraw stream.
fn window_events(event: iced::Event, _: event::Status, id: window::Id) -> Option<Msg> {
    match event {
        iced::Event::Window(window::Event::Moved(p)) => Some(Msg::WindowMoved(id, p)),
        iced::Event::Window(window::Event::Resized(s)) => Some(Msg::WindowResized(id, s)),
        iced::Event::Window(window::Event::FileDropped(p)) => Some(Msg::FileDropped(id, p)),
        iced::Event::Window(window::Event::FileHovered(_)) => Some(Msg::FilesHover(id, true)),
        iced::Event::Window(window::Event::FilesHoveredLeft) => Some(Msg::FilesHover(id, false)),
        _ => None,
    }
}
```

and change `event::listen_with(window_geometry)` to `event::listen_with(window_events)`.

In the `Msg::Clear` arm add a `Tab::Videos` case before `_ => {}`:

```rust
                        Tab::Videos => {
                            return videos::update(self, crate::msg::VideosMsg::CancelDrag);
                        }
```

Add two arms to `update` after `WindowResized`:

```rust
            Msg::FileDropped(id, path) => {
                if id == self.operator {
                    self.tab = Tab::Videos;
                    self.videos.hover = false;
                    return videos::update(self, crate::msg::VideosMsg::FilesChosen(vec![path]));
                }
            }
            Msg::FilesHover(id, on) => {
                if id == self.operator {
                    self.videos.hover = on;
                    // A new drop starts a new skipped count.
                    if on {
                        self.videos.skipped = 0;
                    }
                }
            }
```

- [ ] **Step 4: The view**

In `crates/sda-app/src/ui_theme.rs` add after `card`:

```rust
/// A card with an accent edge, shown while files hover over the window.
pub fn card_hover(theme: &Theme) -> container::Style {
    let mut style = card(theme);
    style.border = style.border.color(palette().accent).width(2.0);
    style
}
```

In `deck` in `crates/sda-app/src/view/videos.rs` replace the last line with:

```rust
    let style = if v.hover {
        ui_theme::card_hover
    } else {
        ui_theme::card
    };
    card(col).width(DECK_W).height(Fill).style(style).into()
```

In `deck_row` replace the `body` and `area` bindings with:

```rust
    let dragged = v.drag.as_ref().is_some_and(|d| d.id == item.id);
    let body = container(line)
        .padding(6)
        .width(Fill)
        .style(ui_theme::verse_row(v.selected == Some(i) || dragged));
    let cursor = if v.drag.is_some() {
        iced::mouse::Interaction::Grabbing
    } else {
        iced::mouse::Interaction::Grab
    };
    let area = mouse_area(body)
        .on_press(Msg::Videos(VideosMsg::Press(i)))
        .on_enter(Msg::Videos(VideosMsg::Enter(i)))
        .on_double_click(Msg::Videos(VideosMsg::PresentFrom(i)))
        .interaction(cursor);
```

The test `clicking_a_row_selects_it` from Task 6 still passes. A click now sends `Press` then the global `Release`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat(app): drag rows to reorder the deck, drop files on the window"
```

---

### Task 8: Keys on the Media tab

**Files:**
- Modify: `crates/sda-app/src/shortcuts.rs`
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-core/tests/i18n_test.rs:60`
- Modify: `crates/sda-app/src/view/videos.rs` the `add` button in `deck`
- Test: `crates/sda-app/tests/media_deck_test.rs`

**Interfaces:**
- Consumes: `VideosMsg::{MoveSelection, MoveSelected, RemoveSelected, Add, Step}`.
- Produces: `Action::{ItemUp, ItemDown, Remove, AddFiles}`. `Scope::{Lists, Preview, Media}` replace `Scope::{Present, Bible}`. Strings `sc_item_move`, `sc_remove`, `sc_add_files`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/sda-app/tests/media_deck_test.rs`:

```rust
use iced::keyboard::{self, Key, key::Named};

fn key(key: Key, modifiers: keyboard::Modifiers, tab: Tab) -> Option<Msg> {
    let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    });
    sda_app::shortcuts::filter(
        event,
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
        tab,
    )
}

#[test]
fn media_tab_keys_map_to_deck_messages() {
    let none = keyboard::Modifiers::default();
    let cmd = keyboard::Modifiers::COMMAND;
    let media = Tab::Videos;
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), none, media),
        Some(Msg::Videos(VideosMsg::MoveSelection(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), none, media),
        Some(Msg::Videos(VideosMsg::MoveSelection(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), cmd, media),
        Some(Msg::Videos(VideosMsg::MoveSelected(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), cmd, media),
        Some(Msg::Videos(VideosMsg::MoveSelected(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::Delete), none, media),
        Some(Msg::Videos(VideosMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Named(Named::Backspace), none, media),
        Some(Msg::Videos(VideosMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Character("i".into()), cmd, media),
        Some(Msg::Videos(VideosMsg::Add))
    ));
    assert!(matches!(
        key(Key::Character("[".into()), none, media),
        Some(Msg::Videos(VideosMsg::Step(-10)))
    ));
    assert!(matches!(
        key(Key::Character("]".into()), none, media),
        Some(Msg::Videos(VideosMsg::Step(10)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowRight), none, media),
        Some(Msg::LiveNext)
    ));
}

#[test]
fn the_other_tabs_keep_their_keys() {
    let none = keyboard::Modifiers::default();
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), none, Tab::Present),
        Some(Msg::MoveSelection(-1))
    ));
    assert!(key(Key::Named(Named::Delete), none, Tab::Present).is_none());
    assert!(key(Key::Named(Named::ArrowUp), none, Tab::Bible).is_none());
    assert!(matches!(
        key(Key::Character("[".into()), none, Tab::Bible),
        Some(Msg::Bible(_))
    ));
}

#[test]
fn keyboard_reorder_and_remove_work_on_the_deck() {
    let mut app = abc();
    let cmd = keyboard::Modifiers::COMMAND;
    let none = keyboard::Modifiers::default();
    let down = key(Key::Named(Named::ArrowDown), cmd, Tab::Videos).unwrap();
    let _ = app.update(down);
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let delete = key(Key::Named(Named::Delete), none, Tab::Videos).unwrap();
    let _ = app.update(delete);
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
}
```

Run: `cargo test -p sda-app --test media_deck_test`
Expected: FAIL. Up and Down give `Msg::MoveSelection` or nothing on the Media tab.

- [ ] **Step 2: Strings**

In `crates/sda-core/src/i18n.rs` add three fields after `sc_preview_step` in the struct and in `as_fields`:

```rust
    pub sc_item_move: String,
    pub sc_remove: String,
    pub sc_add_files: String,
```

```rust
            &self.sc_item_move,
            &self.sc_remove,
            &self.sc_add_files,
```

English. The first two lines replace the current values:

```rust
            sc_move: "Move the selection".into(),
            sc_preview_step: "Step the preview".into(),
            sc_item_move: "Move the selected item".into(),
            sc_remove: "Remove the selected item".into(),
            sc_add_files: "Add files to the deck".into(),
```

Italian:

```rust
            sc_move: "Sposta la selezione".into(),
            sc_preview_step: "Avanza o arretra l'anteprima".into(),
            sc_item_move: "Sposta l'elemento selezionato".into(),
            sc_remove: "Rimuovi l'elemento selezionato".into(),
            sc_add_files: "Aggiungi file alla lista".into(),
```

Romanian:

```rust
            sc_move: "Mută selecția".into(),
            sc_preview_step: "Pas înainte sau înapoi în previzualizare".into(),
            sc_item_move: "Mută elementul selectat".into(),
            sc_remove: "Elimină elementul selectat".into(),
            sc_add_files: "Adaugă fișiere în listă".into(),
```

In `crates/sda-core/tests/i18n_test.rs` change the count from `219` to `222`.

- [ ] **Step 3: The shortcut table**

In `crates/sda-app/src/shortcuts.rs`:

Add to `Action` after `Down`:

```rust
    /// Move the selected deck item up or down.
    ItemUp,
    ItemDown,
    /// Remove the selected deck item.
    Remove,
    AddFiles,
```

Replace `Scope` and `covers`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Everywhere,
    /// The tabs with a list the arrows move in: Present and Media.
    Lists,
    /// The tabs whose preview steps with the bracket keys: Bible and Media.
    Preview,
    Media,
    /// The tabs that present content: Present, Bible, Media.
    Content,
}

impl Scope {
    fn covers(self, tab: Tab) -> bool {
        match self {
            Scope::Everywhere => true,
            Scope::Lists => matches!(tab, Tab::Present | Tab::Videos),
            Scope::Preview => matches!(tab, Tab::Bible | Tab::Videos),
            Scope::Media => tab == Tab::Videos,
            Scope::Content => matches!(tab, Tab::Present | Tab::Bible | Tab::Videos),
        }
    }
}
```

In `TABLE` change the scope of the `Up` and `Down` rows to `Scope::Lists` and of the `PreviewPrev` and `PreviewNext` rows to `Scope::Preview`. Add after the `Down` row:

```rust
    sc(
        Action::ItemUp,
        KeyDef::Named(Named::ArrowUp),
        true,
        Scope::Media,
    ),
    sc(
        Action::ItemDown,
        KeyDef::Named(Named::ArrowDown),
        true,
        Scope::Media,
    ),
    sc(
        Action::Remove,
        KeyDef::Named(Named::Delete),
        false,
        Scope::Media,
    ),
    sc(
        Action::Remove,
        KeyDef::Named(Named::Backspace),
        false,
        Scope::Media,
    ),
    sc(Action::AddFiles, KeyDef::Char("i"), true, Scope::Media),
```

In `message` replace the `Up`, `Down`, `PreviewPrev` and `PreviewNext` arms with:

```rust
        Action::Up if tab == Tab::Videos => Msg::Videos(VideosMsg::MoveSelection(-1)),
        Action::Down if tab == Tab::Videos => Msg::Videos(VideosMsg::MoveSelection(1)),
        Action::Up => Msg::MoveSelection(-1),
        Action::Down => Msg::MoveSelection(1),
        Action::ItemUp => Msg::Videos(VideosMsg::MoveSelected(-1)),
        Action::ItemDown => Msg::Videos(VideosMsg::MoveSelected(1)),
        Action::Remove => Msg::Videos(VideosMsg::RemoveSelected),
        Action::AddFiles => Msg::Videos(VideosMsg::Add),
        Action::PreviewPrev if tab == Tab::Videos => Msg::Videos(VideosMsg::Step(-10)),
        Action::PreviewNext if tab == Tab::Videos => Msg::Videos(VideosMsg::Step(10)),
        Action::PreviewPrev => Msg::Bible(BibleMsg::PreviewStep(-1)),
        Action::PreviewNext => Msg::Bible(BibleMsg::PreviewStep(1)),
```

In `key_label` add before `KeyDef::Named(n) =>`:

```rust
        KeyDef::Named(Named::Delete) => "Del".into(),
        KeyDef::Named(Named::Backspace) => "⌫".into(),
```

In `label` add:

```rust
        Action::ItemUp | Action::ItemDown => &s.sc_item_move,
        Action::Remove => &s.sc_remove,
        Action::AddFiles => &s.sc_add_files,
```

No other file names `Scope::Present` or `Scope::Bible`, so nothing else changes.

- [ ] **Step 4: The key pill on Add files**

In `deck` in `crates/sda-app/src/view/videos.rs` change the `add` label to:

```rust
    let add = button(labeled(None, &s.media_add, 13.0, Some(Action::AddFiles)))
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app && cargo test -p sda-core --test i18n_test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat(app): keys for the media deck"
```

---

### Task 9: pptx items

**Files:**
- Modify: `crates/sda-core/src/index.rs:26` make `mtime_secs` public
- Modify: `crates/sda-app/src/state/present.rs:173` make `decode` `pub(crate)`
- Modify: `crates/sda-app/src/msg/videos.rs`
- Modify: `crates/sda-app/src/workers.rs`
- Modify: `crates/sda-app/src/state/videos.rs`
- Test: `crates/sda-app/tests/media_deck_test.rs`

**Interfaces:**
- Consumes: `sda_core::pptx::extract`, `sda_core::asis::{cache_dir_for, cached, render, Converter}`, `state::present::{ASIS_SIZE, decode, still}`, `msg::present::Bitmap`, `edit_deck`, `fail`, `load_next`, `thumb_handle`.
- Produces: `VideosMsg::{PptxParsed(u64, Result<Vec<Slide>, String>), PptxRendered(u64, Result<Vec<Bitmap>, String>)}`. `workers::{deck_pptx, deck_pptx_render}`. `sda_core::index::mtime_secs` is public.

- [ ] **Step 1: Write the failing tests**

Append to `crates/sda-app/tests/media_deck_test.rs`:

```rust
use sda_core::resolve::SlideContent;
use std::path::Path;

/// A hymn with five pages.
fn pptx() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/001.pptx"
    ))
}

/// A deck of `a.jpg` and the parsed fixture. Returns the pptx item id and
/// its page count.
fn with_pptx() -> (App, u64, usize) {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(VideosMsg::FilesChosen(vec![pptx()])));
    let id = app.videos.deck.items()[1].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let pages = slides.len();
    assert!(pages > 1, "the fixture needs two pages");
    let _ = app.update(v(VideosMsg::PptxParsed(id, Ok(slides))));
    (app, id, pages)
}

fn rendered(pages: usize) -> Vec<(PathBuf, Arc<image::RgbaImage>)> {
    (0..pages)
        .map(|i| {
            (
                PathBuf::from(format!("/cache/{i}.png")),
                Arc::new(image::RgbaImage::new(16, 9)),
            )
        })
        .collect()
}

#[test]
fn a_parsed_pptx_adds_one_slide_per_page() {
    let (mut app, _, pages) = with_pptx();
    assert_eq!(app.videos.deck.slide_range(1), 1..1 + pages);
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    assert_eq!(app.live.present.slide_count(), 1 + pages);
    assert_eq!(app.live.present.index, 1);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Styled(_))
    ));
}

#[test]
fn rendered_pages_replace_the_parsed_ones_and_keep_the_live_page() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 2);
    let _ = app.update(v(VideosMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(matches!(
        app.videos.deck.items()[1].slides[0],
        SlideContent::Bitmap(_)
    ));
    assert_eq!(app.live.present.index, 2);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Bitmap(p)) if p.ends_with("1.png")
    ));
    assert!(app.live.bitmaps.contains_key(Path::new("/cache/1.png")));
    assert!(app.videos.thumbs.contains_key(&id));
}

#[test]
fn a_failed_render_keeps_the_parsed_pages_and_notes_the_reason() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PptxRendered(id, Err("no converter".into()))));
    let item = &app.videos.deck.items()[1];
    assert_eq!(item.slides.len(), pages);
    assert_eq!(item.note.as_deref(), Some("no converter"));
    assert!(item.error.is_none());
}

#[test]
fn a_pptx_that_cannot_be_parsed_keeps_its_row_with_the_error() {
    let mut app = app();
    let _ = app.update(v(VideosMsg::FilesChosen(vec![PathBuf::from("broken.pptx")])));
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::PptxParsed(id, Err("read zip".into()))));
    assert_eq!(app.videos.deck.len(), 1);
    assert_eq!(app.videos.deck.items()[0].error.as_deref(), Some("read zip"));
    assert!(app.videos.deck.slides().is_empty());
}

#[test]
fn a_pptx_page_has_a_preview_scene() {
    let (mut app, _, _) = with_pptx();
    let _ = app.update(v(VideosMsg::Select(1)));
    let scene = sda_app::state::videos::preview_scene(&app).expect("a parsed page previews");
    assert!(matches!(scene.current, Some(sda_render::Layer::Text(_))));
}
```

Run: `cargo test -p sda-app --test media_deck_test`
Expected: FAIL, `no variant PptxParsed`.

- [ ] **Step 2: Open up the two helpers**

In `crates/sda-core/src/index.rs` change `fn mtime_secs` to:

```rust
/// Modification time of `path` in unix seconds, 0 when it cannot be read.
pub fn mtime_secs(path: &Path) -> i64 {
```

In `crates/sda-app/src/state/present.rs` change `fn decode` to `pub(crate) fn decode`.

- [ ] **Step 3: Messages and workers**

In `crates/sda-app/src/msg/videos.rs` add `use crate::msg::present::Bitmap;` and `use sda_core::model::Slide;` and the variants after `VideoProbed`:

```rust
    /// The parsed pages of the pptx with this id.
    PptxParsed(u64, Result<Vec<Slide>, String>),
    /// The rendered pages of the pptx with this id, one bitmap per page.
    PptxRendered(u64, Result<Vec<Bitmap>, String>),
```

In `crates/sda-app/src/workers.rs` add:

```rust
/// Parse the text pages of the pptx of deck item `id`.
pub fn deck_pptx(id: u64, path: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            sda_core::pptx::extract(&path)
                .map(|p| p.slides)
                .map_err(|e| e.to_string())
        }),
        move |r| {
            Msg::Videos(crate::msg::VideosMsg::PptxParsed(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}

/// Render the pages of the pptx of deck item `id` with `conv` and decode
/// them. A finished cache under `cache` is reused.
pub fn deck_pptx_render(id: u64, conv: asis::Converter, pptx: PathBuf, cache: PathBuf) -> Task<Msg> {
    Task::perform(
        blocking(move || {
            let size = crate::state::present::ASIS_SIZE;
            let mtime = sda_core::index::mtime_secs(&pptx);
            let out = asis::cache_dir_for(&cache, &pptx, mtime, size);
            let pngs = match asis::cached(&out) {
                Some(pngs) => pngs,
                None => asis::render(&conv, &pptx, &out, size).map_err(|e| e.to_string())?,
            };
            crate::state::present::decode(pngs)
        }),
        move |r| {
            Msg::Videos(crate::msg::VideosMsg::PptxRendered(
                id,
                r.and_then(|inner| inner),
            ))
        },
    )
}
```

- [ ] **Step 4: State**

In `crates/sda-app/src/state/videos.rs`:

Add to the imports:

```rust
use sda_core::resolve::{ResolvedSlide, SlideContent, resolve};
use std::sync::Mutex;
```

Add to `VideosState` and to `Default` as `preview_text: Mutex::new(None),`:

```rust
    /// The resolved first page of the previewed pptx by item id and theme
    /// key, so the renderer sees one `Arc` and keeps its texture.
    preview_text: Mutex<Option<((u64, u64), Arc<ResolvedSlide>)>>,
```

In `load_next` replace the `Kind::Pptx` arm and its comment with:

```rust
            Kind::Pptx => crate::workers::deck_pptx(id, path),
```

Add the function:

```rust
/// Render the pages of pptx item `id` when a converter exists.
fn render_pptx(app: &App, id: u64) -> Task<Msg> {
    let Some(conv) = app.core.converter.clone() else {
        return Task::none();
    };
    let Some(i) = app.videos.deck.index_of(id) else {
        return Task::none();
    };
    let path = app.videos.deck.items()[i].path.clone();
    crate::workers::deck_pptx_render(id, conv, path, app.core.paths.asis_cache.clone())
}
```

Add the arms to `update`:

```rust
        VideosMsg::PptxParsed(id, result) => {
            v.loading = false;
            let render = match result {
                Ok(slides) => {
                    edit_deck(app, |deck| {
                        if let Some(item) = deck.item_mut(id) {
                            item.slides = slides.into_iter().map(SlideContent::Styled).collect();
                        }
                    });
                    render_pptx(app, id)
                }
                Err(e) => {
                    fail(app, id, e);
                    Task::none()
                }
            };
            // The render can take long. The next file loads beside it.
            return Task::batch([render, load_next(app)]);
        }
        VideosMsg::PptxRendered(id, result) => match result {
            Ok(pages) => {
                if v.deck.index_of(id).is_none() {
                    return Task::none();
                }
                if let Some((_, first)) = pages.first() {
                    let (w, h) = crate::workers::THUMB;
                    let small = ::image::imageops::thumbnail(&**first, w, h);
                    v.thumbs.insert(id, thumb_handle(&small));
                }
                let pngs: Vec<PathBuf> = pages.iter().map(|(p, _)| p.clone()).collect();
                v.images.extend(pages);
                edit_deck(app, |deck| {
                    if let Some(item) = deck.item_mut(id) {
                        item.slides = pngs.into_iter().map(SlideContent::Bitmap).collect();
                    }
                });
            }
            Err(e) => {
                log::warn!("pptx render failed: {e}");
                if let Some(item) = v.deck.item_mut(id) {
                    item.note = Some(e);
                }
            }
        },
```

In `remove`, replace the `if !v.deck.items().iter().any(...)` block with:

```rust
    if !v.deck.items().iter().any(|other| other.path == item.path) {
        v.images.remove(&item.path);
        for slide in &item.slides {
            if let SlideContent::Bitmap(page) = slide {
                v.images.remove(page);
            }
        }
    }
```

In `preview_scene` remove the inner `use sda_core::resolve::SlideContent;` and replace the `_ => return None,` arm and its comment with:

```rust
        SlideContent::Bitmap(p) => {
            let layer = Layer::Bitmap(v.images.get(p)?.clone());
            return Some(super::present::still(
                &app.live.theme,
                &app.live.bitmaps,
                layer,
                (1280, 720),
            ));
        }
        page @ SlideContent::Styled(_) => {
            let theme = &app.live.theme;
            let key = (item.id, theme.cache_key());
            let mut cache = v.preview_text.lock().ok()?;
            let slide = match cache.as_ref().filter(|(k, _)| *k == key) {
                Some((_, slide)) => slide.clone(),
                None => {
                    let slide = Arc::new(resolve(theme, page, None)?);
                    *cache = Some((key, slide.clone()));
                    slide
                }
            };
            return Some(super::present::still(
                theme,
                &app.live.bitmaps,
                Layer::Text(slide),
                (1280, 720),
            ));
        }
        SlideContent::Verses { .. } => return None,
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p sda-app && cargo test -p sda-core`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates
git commit -m "feat(app): pptx files in the media deck"
```

---

### Task 10: The Media label, docs and the final check

**Files:**
- Modify: `crates/sda-core/src/i18n.rs` the three `tab_videos` values
- Modify: `CLAUDE.md`, `README.md`, `CHANGELOG.md`
- Modify: `docs/superpowers/specs/2026-11-27-media-deck-design.md:3`

**Interfaces:**
- Consumes: the finished feature.
- Produces: nothing new.

- [ ] **Step 1: The label**

In `crates/sda-core/src/i18n.rs` set `tab_videos: "Media".into(),` in the English, Italian and Romanian blocks.

Run: `cargo test -p sda-app --test views_test && cargo test -p sda-core --test i18n_test`
Expected: PASS. `views_test.rs:79` clicks the tab by its string, so it follows the new label.

- [ ] **Step 2: CHANGELOG**

In `CHANGELOG.md` add under `## Unreleased`, before `### App`:

```markdown
### Media

- The Videos tab is now Media. Build a deck of photos, videos and pptx files and present it like a hymn.
- Add files with the picker or drop them on the window. Drag rows to reorder them.
- Left and Right change the slide on every deck. `[` and `]` seek a video 10 s. Before, the arrows seeked a live video.
- New keys on the Media tab. Up and Down select. Cmd/Ctrl+Up and Cmd/Ctrl+Down move the item. Delete removes it. Cmd/Ctrl+I adds files.
- A pptx in the deck shows its real pages when LibreOffice or PowerPoint is installed, else its text under the active theme.
```

- [ ] **Step 3: CLAUDE.md**

Make these edits in `CLAUDE.md`:

1. In "What this is" change `Present, Bible, Videos, Themes, Settings` to `Present, Bible, Media, Themes, Settings`.
2. In the module list of `sda-core` add `deck` after `bible with names and reference`.
3. In the `sda-media` paragraph add the sentence: `thumb` grabs one frame of a file for a deck row.
4. Replace the last bullet of "UI conventions", the one that starts with "A video slide is", with:

```markdown
- The Media tab holds a deck, `sda_core::deck::Deck`, of images, videos and
  pptx files. It flattens into one `Presentation` with `Source::Deck`. An
  image is `SlideContent::Image`, drawn contained on black. A video is
  `SlideContent::Video`. A pptx is one `Styled` slide per page, or one
  `Bitmap` per page once the as is converter rendered it. `LiveState` keeps
  one `Player`. `video_pending` names the video slide that needs one and
  `workers::live_video` opens it, the same pattern as `background_pending`.
  Every deck edit goes through `videos::edit_deck`, which keeps a live deck
  on the same slide. The deck lives in memory only.
```

5. In the keyboard table replace the `Left / Right`, `Space` and `Up / Down` rows and the `[ / ]` row with:

```markdown
| Left / Right | live prev / next |
| Space | pause a live video, else next slide |
| Up / Down | move the selection, Present and Media |
| Cmd/Ctrl+Up / Down | move the selected deck item, Media only |
| Delete / Backspace | remove the selected deck item, Media only |
| Cmd/Ctrl+I | add files to the deck, Media only |
| [ / ] | step the Bible preview, seek the video 10 s on Media |
```

6. Under the keyboard table add: A drag on a deck row reorders it. `shortcuts::filter` sends `VideosMsg::Release` for a left release on the Media tab and `BibleMsg::Release` elsewhere.
7. In "Tests" add: `media_deck_test.rs` covers the deck and `media_live_test.rs` the lazy live player.

- [ ] **Step 4: README**

In `README.md` replace each mention of the Videos tab with Media and add one feature line next to the existing video line:

```markdown
- **Media decks.** Drop photos, videos and pptx files on the window, drag
  them into order and present them with the same keys as a hymn.
```

Add the four Media rows of the keyboard table from Step 3 to the README shortcut table when it has one.

- [ ] **Step 5: The spec status**

In `docs/superpowers/specs/2026-11-27-media-deck-design.md` change line 3 to:

```markdown
Status: built 2026-11-27. Plan in `docs/superpowers/plans/2026-11-27-media-deck.md`.
```

- [ ] **Step 6: The whole suite**

Run: `cargo test --workspace -- --test-threads=1 && cargo clippy --workspace --all-targets -- -D warnings`
Expected: PASS and no warnings.

- [ ] **Step 7: Use the app**

Run: `cargo run -p sda-app`

Check each line by hand:

1. The third tab reads Media. An empty deck shows the drop hint.
2. Cmd/Ctrl+I opens the picker. Pick two photos and one video. Three rows appear with thumbnails and slide numbers 1, 2, 3.
3. Drop a pptx from Finder. The window edge of the deck lights up while it hovers. A row appears with a page range.
4. Drag the video row to the top. The rows shift under the pointer. Esc during a drag puts it back.
5. Up and Down move the selection. Cmd/Ctrl+Down moves the item. Delete removes it.
6. Enter presents. The Live strip shows the file name and `1 / N`.
7. Right goes to the next slide. On the video slide the video starts. `[` and `]` seek it. Space pauses it. Right leaves it.
8. A portrait photo shows whole with black bars.
9. B blanks. Cmd/Ctrl+. stops.
10. The row of the live item shows Live and its remove button is off.

- [ ] **Step 8: Commit**

```bash
git add CHANGELOG.md CLAUDE.md README.md docs crates/sda-core/src/i18n.rs
git commit -m "feat(app): the Videos tab is Media, docs for the media deck"
```
