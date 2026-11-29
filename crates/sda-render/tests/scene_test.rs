//! Property tests for the scene shader. Sine and noise differ a little per
//! GPU, so nothing here compares against a golden image.

use image::RgbaImage;
use sda_core::theme::{Background, Prop, Rgba, SceneKind, Transition, VAlign, bundled};
use sda_render::{BackgroundState, Scene, headless};

const BASE: Rgba = Rgba::new(0x0B, 0x14, 0x37, 255);

fn scene(kind: SceneKind, speed: f32, intensity: f32, now: f32) -> Scene {
    Scene {
        size: (320, 180),
        background: BackgroundState::Scene {
            kind,
            colors: [
                BASE,
                Rgba::new(0xF2, 0xC8, 0x79, 255),
                Rgba::new(0x3D, 0xDB, 0xB4, 255),
                Rgba::new(0xB4, 0x5C, 0xD6, 255),
            ],
            speed,
            intensity,
        },
        background_opacity: 1.0,
        current: None,
        outgoing: None,
        transition: Transition::default(),
        blank: false,
        now_secs: now,
    }
}

/// How many pixels differ by more than `tol` on any color channel.
fn differing(a: &RgbaImage, b: &RgbaImage, tol: u8) -> usize {
    a.pixels()
        .zip(b.pixels())
        .filter(|(x, y)| (0..3).any(|c| x[c].abs_diff(y[c]) > tol))
        .count()
}

/// How many pixels are more than `tol` away from the base color.
fn off_base(img: &RgbaImage, tol: u8) -> usize {
    let base = [BASE.r, BASE.g, BASE.b];
    img.pixels()
        .filter(|p| (0..3).any(|c| p[c].abs_diff(base[c]) > tol))
        .count()
}

#[test]
fn each_scene_draws_more_than_its_base() {
    for kind in SceneKind::all() {
        let Some(img) = headless::render_to_image(&scene(kind, 1.0, 1.0, 0.0)) else {
            eprintln!("no GPU adapter, skipping");
            return;
        };
        let n = off_base(&img, 8);
        assert!(n >= 200, "{kind:?}: only {n} pixels differ from the base");
    }
}

#[test]
fn each_scene_moves() {
    for kind in SceneKind::all() {
        let (Some(a), Some(b)) = (
            headless::render_to_image(&scene(kind, 1.0, 1.0, 0.0)),
            headless::render_to_image(&scene(kind, 1.0, 1.0, 5.0)),
        ) else {
            eprintln!("no GPU adapter, skipping");
            return;
        };
        let n = differing(&a, &b, 2);
        assert!(n >= 100, "{kind:?}: only {n} pixels moved in 5 seconds");
    }
}

#[test]
fn speed_zero_is_a_still() {
    for kind in SceneKind::all() {
        let (Some(a), Some(b)) = (
            headless::render_to_image(&scene(kind, 0.0, 1.0, 0.0)),
            headless::render_to_image(&scene(kind, 0.0, 1.0, 5.0)),
        ) else {
            eprintln!("no GPU adapter, skipping");
            return;
        };
        assert_eq!(differing(&a, &b, 0), 0, "{kind:?}");
    }
}

#[test]
fn intensity_zero_is_the_base_color() {
    for kind in SceneKind::all() {
        let Some(img) = headless::render_to_image(&scene(kind, 1.0, 0.0, 3.0)) else {
            eprintln!("no GPU adapter, skipping");
            return;
        };
        assert_eq!(off_base(&img, 2), 0, "{kind:?}");
    }
}

fn linear(c: u8) -> f32 {
    let v = c as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance of an encoded sRGB color.
fn luminance(r: u8, g: u8, b: u8) -> f32 {
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// WCAG contrast ratio of two luminances.
fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every bundled scene theme keeps its text at 4.5 to 1 against the
/// background pixels nearest the text tone. With `SCENE_FRAMES` set the
/// frames are also saved to `target/scene-frames` for a look.
#[test]
fn bundled_scene_themes_keep_text_readable() {
    let save = std::env::var("SCENE_FRAMES").is_ok();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scene-frames");
    let mut checked = 0;
    for theme in bundled::all(std::path::Path::new("/photos")) {
        let Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } = &theme.background
        else {
            continue;
        };
        let Prop::Set(ink) = theme.text.color else {
            panic!("{} sets no text color", theme.name);
        };
        let ink = luminance(ink.r, ink.g, ink.b);
        for now in [0.0, 7.0, 20.0] {
            let mut s = scene(*kind, *speed, *intensity, now);
            s.background = BackgroundState::Scene {
                kind: *kind,
                colors: *colors,
                speed: *speed,
                intensity: *intensity,
            };
            s.background_opacity = theme.background_opacity;
            let Some(img) = headless::render_to_image(&s) else {
                eprintln!("no GPU adapter, skipping");
                return;
            };
            if save {
                s.size = (1280, 720);
                if let Some(big) = headless::render_to_image(&s) {
                    std::fs::create_dir_all(&dir).unwrap();
                    big.save(dir.join(format!("{}-{now:02.0}.png", theme.name)))
                        .unwrap();
                }
            }
            let mut l: Vec<f32> = img.pixels().map(|p| luminance(p[0], p[1], p[2])).collect();
            l.sort_by(f32::total_cmp);
            // The pixels that hurt the text most are the ones nearest its
            // tone: the brightest for light text, the darkest for dark.
            let worst = if ink > l[l.len() / 2] {
                l[l.len() * 99 / 100]
            } else {
                l[l.len() / 100]
            };
            let ratio = contrast(ink, worst);
            assert!(
                ratio >= 4.5,
                "{} at {now} s: contrast {ratio:.2}",
                theme.name
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 10);
}

/// The reference line of every bundled scene theme stays readable where it
/// sits. Each pixel of that band is compared with the reference ink blended
/// over it at the line's opacity. The worst one percent must reach 3 to 1,
/// the bar for large text.
#[test]
fn bundled_scene_themes_keep_the_reference_readable() {
    let mut checked = 0;
    for theme in bundled::all(std::path::Path::new("/photos")) {
        let Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } = &theme.background
        else {
            continue;
        };
        let Prop::Set(ink) = theme.reference.color else {
            panic!("{} sets no reference color", theme.name);
        };
        let alpha = theme.reference.opacity.clamp(0.0, 1.0);
        for now in [0.0, 7.0, 20.0] {
            let mut s = scene(*kind, *speed, *intensity, now);
            s.background = BackgroundState::Scene {
                kind: *kind,
                colors: *colors,
                speed: *speed,
                intensity: *intensity,
            };
            s.background_opacity = theme.background_opacity;
            let Some(img) = headless::render_to_image(&s) else {
                eprintln!("no GPU adapter, skipping");
                return;
            };
            // The quarter of the frame the reference line sits in.
            let h = img.height();
            let rows = match theme.reference.v_align {
                VAlign::Top => 0..h / 4,
                VAlign::Middle => h * 3 / 8..h * 5 / 8,
                VAlign::Bottom => h * 3 / 4..h,
            };
            let mut ratios: Vec<f32> = Vec::new();
            for y in rows {
                for x in 0..img.width() {
                    let p = img.get_pixel(x, y);
                    // The ink as it lands on this pixel at the line's opacity.
                    let mix = |ink: u8, bg: u8| {
                        (ink as f32 * alpha + bg as f32 * (1.0 - alpha)).round() as u8
                    };
                    let shown = luminance(mix(ink.r, p[0]), mix(ink.g, p[1]), mix(ink.b, p[2]));
                    ratios.push(contrast(shown, luminance(p[0], p[1], p[2])));
                }
            }
            ratios.sort_by(f32::total_cmp);
            let worst = ratios[ratios.len() / 100];
            assert!(
                worst >= 3.0,
                "{} reference at {now} s: contrast {worst:.2}",
                theme.name
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 10);
}
