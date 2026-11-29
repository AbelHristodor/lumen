//! The theme suite shipped with the app. `seed` writes it into the themes
//! dir once, as ordinary editable theme files, so a user can tune or delete
//! any of them. Photos are CC0, see `assets/backgrounds/CREDITS.md`.

use super::{
    Background, BundledFont, Direction, Easing, Font, HAlign, Prop, Rgba, SceneKind, Shadow,
    TextSize, TextStyle, Theme, Transition, TransitionKind, VAlign, VerseLayout,
};
use std::path::{Path, PathBuf};

/// Bump when the suite changes in a way existing users should receive.
/// Seeding never overwrites a file that exists, so edits survive.
const VERSION: &str = "3";
const MARKER: &str = ".bundled";
/// How many themes at the front of `all` version 2 already shipped.
const V2_THEMES: usize = 14;
/// Photos live under the themes dir so one path covers the whole suite.
const BACKGROUNDS: &str = "backgrounds";

const PHOTOS: [(&str, &[u8]); 5] = [
    (
        "forest.jpg",
        include_bytes!("../../../../assets/backgrounds/forest.jpg"),
    ),
    (
        "dawn.jpg",
        include_bytes!("../../../../assets/backgrounds/dawn.jpg"),
    ),
    (
        "stone.jpg",
        include_bytes!("../../../../assets/backgrounds/stone.jpg"),
    ),
    (
        "sanctuary.jpg",
        include_bytes!("../../../../assets/backgrounds/sanctuary.jpg"),
    ),
    (
        "glass.jpg",
        include_bytes!("../../../../assets/backgrounds/glass.jpg"),
    ),
];

/// Every bundled theme in suite order. `photos` is where the images are.
pub fn all(photos: &Path) -> Vec<Theme> {
    vec![
        clean(),
        paper(),
        slate(),
        midnight(),
        ember(),
        gold(),
        ocean(),
        forest(photos),
        dawn(photos),
        stone(photos),
        aurora(),
        candlelight(),
        sanctuary(photos),
        glass(photos),
        glory(),
        nave(),
        vespers(),
        advent(),
        grace(),
        covenant(),
        northern_lights(),
        still_waters(),
        morning_mist(),
        firmament(),
    ]
}

/// Write the suite into `themes_dir` unless the marker says it is there.
/// Existing files are never replaced. Errors are logged, never fatal.
pub fn seed(themes_dir: &Path) {
    let marker = themes_dir.join(MARKER);
    let seeded = std::fs::read_to_string(&marker).unwrap_or_default();
    if seeded.trim() == VERSION {
        return;
    }
    // A version 2 dir only gets the new themes, so deleted ones stay gone.
    let skip = if seeded.trim() == "2" { V2_THEMES } else { 0 };
    let photos = themes_dir.join(BACKGROUNDS);
    if let Err(e) = std::fs::create_dir_all(&photos) {
        log::warn!("bundled themes: {}: {e}", photos.display());
        return;
    }
    for (name, bytes) in PHOTOS {
        let p = photos.join(name);
        if p.exists() {
            continue;
        }
        if let Err(e) = std::fs::write(&p, bytes) {
            log::warn!("bundled themes: {}: {e}", p.display());
        }
    }
    for t in all(&photos).into_iter().skip(skip) {
        let p = themes_dir.join(format!("{}.json", t.name));
        if p.exists() {
            continue;
        }
        match t.to_json() {
            Ok(json) => {
                if let Err(e) = std::fs::write(&p, json) {
                    log::warn!("bundled themes: {}: {e}", p.display());
                }
            }
            Err(e) => log::warn!("bundled themes: {}: {e}", t.name),
        }
    }
    if let Err(e) = std::fs::write(&marker, VERSION) {
        log::warn!("bundled themes: {}: {e}", marker.display());
    }
}

fn rgb(hex: u32) -> Rgba {
    Rgba::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

/// A soft drop shadow. Blur stays small, a wide blur renders as a haze.
fn shadow(alpha: u8) -> Option<Shadow> {
    Some(Shadow {
        color: Rgba::new(0, 0, 0, alpha),
        offset: (0.0, 2.0),
        blur: 4.0,
    })
}

/// Verse text: a font, a color, auto size, centered unless told otherwise.
fn text(font: BundledFont, color: Rgba, bold: bool) -> TextStyle {
    TextStyle {
        font: Prop::Set(Font::Bundled(font)),
        size: Prop::Set(TextSize::Auto),
        bold: Prop::Set(bold),
        color: Prop::Set(color),
        h_align: Prop::Set(HAlign::Center),
        v_align: VAlign::Middle,
        line_spacing: Prop::Set(1.2),
        margin: Prop::Inherit,
        opacity: 1.0,
        shadow: None,
        outline: None,
    }
}

/// The reference line: inherits everything, sits under the verses, a touch
/// faded so the verses stay the focus.
fn reference(color: Option<Rgba>) -> TextStyle {
    TextStyle {
        color: color.map_or(Prop::Inherit, Prop::Set),
        bold: Prop::Set(false),
        v_align: VAlign::Bottom,
        opacity: 0.85,
        ..TextStyle::default()
    }
}

fn fade(ms: u32) -> Transition {
    Transition {
        kind: TransitionKind::Fade,
        duration_ms: ms,
        easing: Easing::EaseInOut,
    }
}

fn blur(ms: u32) -> Transition {
    Transition {
        kind: TransitionKind::Blur,
        duration_ms: ms,
        easing: Easing::EaseOut,
    }
}

fn gradient(from: Rgba, to: Rgba, angle: f32, drift: f32) -> Background {
    Background::Gradient {
        stops: vec![(0.0, from), (1.0, to)],
        angle,
        drift,
    }
}

fn theme(
    name: &str,
    text: TextStyle,
    reference: TextStyle,
    background: Background,
    opacity: f32,
    transition: Transition,
) -> Theme {
    Theme {
        name: name.into(),
        text,
        reference,
        background,
        background_opacity: opacity,
        transition,
        footer: true,
        verses: VerseLayout::default(),
        favorite: false,
    }
}

/// Near black, white Inter. The sober one.
fn clean() -> Theme {
    theme(
        "Clean",
        text(BundledFont::Inter, Rgba::WHITE, false),
        reference(Some(rgb(0xB8BCC8))),
        Background::Solid(rgb(0x0B0B0F)),
        1.0,
        fade(400),
    )
}

/// Warm off white, dark ink, Lora. For bright rooms and a printed feel.
fn paper() -> Theme {
    theme(
        "Paper",
        text(BundledFont::Lora, rgb(0x2B2A28), false),
        reference(Some(rgb(0x7A6F5E))),
        Background::Solid(rgb(0xF5F1E8)),
        1.0,
        fade(350),
    )
}

/// Charcoal gradient, left aligned Inter, reference in the top right.
fn slate() -> Theme {
    let mut t = text(BundledFont::Inter, rgb(0xF2F4F8), false);
    t.h_align = Prop::Set(HAlign::Left);
    let mut r = reference(Some(rgb(0x9AA3B5)));
    r.h_align = Prop::Set(HAlign::Right);
    r.v_align = VAlign::Top;
    theme(
        "Slate",
        t,
        r,
        gradient(rgb(0x1C2128), rgb(0x30363D), 160.0, 0.0),
        1.0,
        fade(300),
    )
}

/// Navy to indigo with a slow drift, bold Inter, a soft shadow.
fn midnight() -> Theme {
    let mut t = text(BundledFont::Inter, Rgba::WHITE, true);
    t.shadow = shadow(140);
    theme(
        "Midnight",
        t,
        reference(Some(rgb(0xC7CBF5))),
        gradient(rgb(0x0B1437), rgb(0x3A2E7A), 35.0, 0.25),
        1.0,
        fade(500),
    )
}

/// Burgundy to charcoal, Noto Serif, cream text.
fn ember() -> Theme {
    theme(
        "Ember",
        text(BundledFont::NotoSerif, rgb(0xF7EBD8), false),
        reference(Some(rgb(0xD9B8A0))),
        gradient(rgb(0x4A0F1C), rgb(0x1A1416), 60.0, 0.15),
        1.0,
        fade(500),
    )
}

/// Black, Lora, gold. The elegant classic.
fn gold() -> Theme {
    let mut t = text(BundledFont::Lora, rgb(0xE8C872), false);
    t.line_spacing = Prop::Set(1.3);
    theme(
        "Gold",
        t,
        reference(Some(rgb(0xA8935B))),
        Background::Solid(Rgba::BLACK),
        1.0,
        blur(600),
    )
}

/// Drifting particles on deep teal.
fn ocean() -> Theme {
    let mut t = text(BundledFont::Inter, Rgba::WHITE, false);
    t.shadow = shadow(120);
    theme(
        "Ocean",
        t,
        reference(Some(rgb(0xA9DDE6))),
        Background::Particles {
            base: rgb(0x05242E),
            color: rgb(0x7FD1E0),
            count: 90,
            speed: 0.6,
        },
        1.0,
        fade(450),
    )
}

/// Text over a photo: white, bold, a shadow for legibility.
fn photo_text(font: BundledFont) -> TextStyle {
    let mut t = text(font, Rgba::WHITE, true);
    t.shadow = shadow(190);
    t
}

fn photo(dir: &Path, file: &str) -> Background {
    Background::Image(PathBuf::from(dir).join(file))
}

/// Misty mountains dimmed to 55 percent.
fn forest(photos: &Path) -> Theme {
    theme(
        "Forest",
        photo_text(BundledFont::Inter),
        reference(Some(rgb(0xD6E2DC))),
        photo(photos, "forest.jpg"),
        0.55,
        fade(500),
    )
}

/// Mountain sunrise, Roboto Slab, warm white.
fn dawn(photos: &Path) -> Theme {
    let mut t = photo_text(BundledFont::RobotoSlab);
    t.color = Prop::Set(rgb(0xFFF6E8));
    theme(
        "Dawn",
        t,
        reference(Some(rgb(0xF2D9B8))),
        photo(photos, "dawn.jpg"),
        0.5,
        fade(500),
    )
}

/// Stone wall, Noto Serif. Classic and quiet.
fn stone(photos: &Path) -> Theme {
    let mut t = photo_text(BundledFont::NotoSerif);
    t.bold = Prop::Set(false);
    theme(
        "Stone",
        t,
        reference(Some(rgb(0xD8D8D8))),
        photo(photos, "stone.jpg"),
        0.4,
        blur(600),
    )
}

/// Teal to violet gradient that keeps drifting. Modern and alive.
fn aurora() -> Theme {
    let mut t = text(BundledFont::Inter, Rgba::WHITE, true);
    t.shadow = shadow(120);
    theme(
        "Aurora",
        t,
        reference(Some(rgb(0xBFE9F2))),
        gradient(rgb(0x042F3A), rgb(0x3B1D6E), 120.0, 0.7),
        1.0,
        fade(500),
    )
}

/// Warm sparks rising on a dark brown base, Lora in candle white.
fn candlelight() -> Theme {
    let mut t = text(BundledFont::Lora, rgb(0xFFF3DC), false);
    t.shadow = shadow(120);
    theme(
        "Candlelight",
        t,
        reference(Some(rgb(0xD9B06A))),
        Background::Particles {
            base: rgb(0x1A0F08),
            color: rgb(0xFFB347),
            count: 60,
            speed: 0.35,
        },
        1.0,
        blur(700),
    )
}

/// A lit cathedral nave, Noto Serif. The church one.
fn sanctuary(photos: &Path) -> Theme {
    let mut t = photo_text(BundledFont::NotoSerif);
    t.bold = Prop::Set(false);
    t.color = Prop::Set(rgb(0xFFF8EC));
    theme(
        "Sanctuary",
        t,
        reference(Some(rgb(0xE6CFA3))),
        photo(photos, "sanctuary.jpg"),
        0.45,
        blur(600),
    )
}

/// Blurred stained glass, a mosaic of color behind white Inter.
fn glass(photos: &Path) -> Theme {
    theme(
        "Glass",
        photo_text(BundledFont::Inter),
        reference(Some(rgb(0xE8E0F0))),
        photo(photos, "glass.jpg"),
        0.4,
        fade(500),
    )
}

/// A scene background. Slots past `colors` repeat the base.
fn scene(kind: SceneKind, colors: &[u32], speed: f32, intensity: f32) -> Background {
    let mut slots = [rgb(colors[0]); 4];
    for (slot, hex) in slots.iter_mut().zip(colors) {
        *slot = rgb(*hex);
    }
    Background::Scene {
        kind,
        colors: slots,
        speed,
        intensity,
    }
}

/// The reference line in a font of its own.
fn reference_in(font: BundledFont, color: u32) -> TextStyle {
    let mut r = reference(Some(rgb(color)));
    r.font = Prop::Set(Font::Bundled(font));
    r
}

fn eased(kind: TransitionKind, ms: u32) -> Transition {
    Transition {
        kind,
        duration_ms: ms,
        easing: Easing::EaseOut,
    }
}

/// Golden shafts of light on deep umber. Playfair for scripture, the
/// reference in Cinzel capitals.
fn glory() -> Theme {
    let mut t = text(BundledFont::PlayfairDisplay, rgb(0xFFF4DC), true);
    t.shadow = shadow(120);
    theme(
        "Glory",
        t,
        reference_in(BundledFont::Cinzel, 0xD9B56A),
        scene(SceneKind::Rays, &[0x1A1206, 0xF2C879], 1.0, 0.5),
        1.0,
        blur(700),
    )
}

/// Cool light through a high window on navy. Literata, quiet and clear.
fn nave() -> Theme {
    let mut t = text(BundledFont::Literata, Rgba::WHITE, true);
    t.shadow = shadow(140);
    theme(
        "Nave",
        t,
        reference_in(BundledFont::Cinzel, 0xAFC3EE),
        scene(SceneKind::Rays, &[0x0A1224, 0xBFD4FF], 0.8, 0.5),
        1.0,
        fade(500),
    )
}

/// Amber and rose bokeh on plum, like candles out of focus.
fn vespers() -> Theme {
    let mut t = text(BundledFont::Literata, rgb(0xFFF1E0), true);
    t.shadow = shadow(120);
    theme(
        "Vespers",
        t,
        reference(Some(rgb(0xE0B48A))),
        scene(SceneKind::Bokeh, &[0x1B0F1F, 0xFFB870, 0xE88BA0], 0.7, 0.5),
        1.0,
        fade(700),
    )
}

/// Silver bokeh on midnight blue. Jost, modern and calm.
fn advent() -> Theme {
    theme(
        "Advent",
        text(BundledFont::Jost, Rgba::WHITE, true),
        reference(Some(rgb(0xB8C4EE))),
        scene(SceneKind::Bokeh, &[0x070B1A, 0xC9D6FF, 0x8FA8FF], 0.6, 0.45),
        1.0,
        eased(TransitionKind::Scale, 500),
    )
}

/// Ivory, blush and gold silk with dark ink. The light theme, for bright
/// rooms.
fn grace() -> Theme {
    theme(
        "Grace",
        text(BundledFont::PlayfairDisplay, rgb(0x2A2320), true),
        reference_in(BundledFont::Cinzel, 0x644E30),
        scene(
            SceneKind::Silk,
            &[0xF6EFE4, 0xE9C9B8, 0xD9B56A, 0xFBF7F0],
            0.8,
            0.6,
        ),
        1.0,
        fade(400),
    )
}

/// Navy, teal and violet silk. Left aligned Jost with the reference in
/// the top right.
fn covenant() -> Theme {
    let mut t = text(BundledFont::Jost, rgb(0xF2F4F8), true);
    t.h_align = Prop::Set(HAlign::Left);
    t.shadow = shadow(120);
    let mut r = reference(Some(rgb(0xA9B8DD)));
    r.h_align = Prop::Set(HAlign::Right);
    r.v_align = VAlign::Top;
    theme(
        "Covenant",
        t,
        r,
        scene(
            SceneKind::Silk,
            &[0x0B1437, 0x0E4B5A, 0x3A2E7A, 0x071022],
            // Its four colors differ a lot. A slow speed keeps their motion calm.
            0.6,
            0.7,
        ),
        1.0,
        eased(TransitionKind::Slide(Direction::Up), 450),
    )
}

/// Teal and magenta curtains on a near black sky. Nunito Sans with open
/// line spacing.
fn northern_lights() -> Theme {
    let mut t = text(BundledFont::NunitoSans, Rgba::WHITE, true);
    t.shadow = shadow(140);
    t.line_spacing = Prop::Set(1.35);
    theme(
        "Northern Lights",
        t,
        reference(Some(rgb(0xBFEFE3))),
        scene(
            SceneKind::Aurora,
            &[0x05080F, 0x3DDBB4, 0xB45CD6],
            0.8,
            0.45,
        ),
        1.0,
        fade(600),
    )
}

/// Light playing on deep teal water. Verse numbers are off for a clean
/// psalm.
fn still_waters() -> Theme {
    let mut t = text(BundledFont::NunitoSans, Rgba::WHITE, true);
    t.shadow = shadow(120);
    let mut th = theme(
        "Still Waters",
        t,
        reference_in(BundledFont::Cinzel, 0xDDF1F5),
        scene(SceneKind::Water, &[0x04252B, 0x8FE3E8], 0.7, 0.35),
        1.0,
        fade(500),
    );
    th.verses.show_numbers = false;
    th
}

/// Pearl fog over slate with a warm glow. Literata.
fn morning_mist() -> Theme {
    let mut t = text(BundledFont::Literata, rgb(0xF4F1EA), true);
    t.shadow = shadow(120);
    theme(
        "Morning Mist",
        t,
        reference(Some(rgb(0xC9D3DC))),
        scene(SceneKind::Mist, &[0x1C2530, 0xC9D3DC, 0xE8C9A8], 0.6, 0.5),
        1.0,
        blur(700),
    )
}

/// A slow night sky on indigo with a long fade between slides.
fn firmament() -> Theme {
    theme(
        "Firmament",
        text(BundledFont::Jost, Rgba::WHITE, true),
        reference_in(BundledFont::Cinzel, 0xF2D9A0),
        scene(SceneKind::Stars, &[0x060A1E, 0xFFFFFF, 0xF2D9A0], 0.5, 0.7),
        1.0,
        fade(800),
    )
}
