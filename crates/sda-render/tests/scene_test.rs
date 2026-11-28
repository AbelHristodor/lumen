//! Property tests for the scene shader. Sine and noise differ a little per
//! GPU, so nothing here compares against a golden image.

use image::RgbaImage;
use sda_core::theme::{Rgba, SceneKind, Transition};
use sda_render::{BackgroundState, Scene, headless};

/// Scenes with a shader so far. The last scene task swaps this for
/// `SceneKind::all`.
const DONE: [SceneKind; 5] = [
    SceneKind::Silk,
    SceneKind::Rays,
    SceneKind::Water,
    SceneKind::Bokeh,
    SceneKind::Stars,
];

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
    for kind in DONE {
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
    for kind in DONE {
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
    for kind in DONE {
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
    for kind in DONE {
        let Some(img) = headless::render_to_image(&scene(kind, 1.0, 0.0, 3.0)) else {
            eprintln!("no GPU adapter, skipping");
            return;
        };
        assert_eq!(off_base(&img, 2), 0, "{kind:?}");
    }
}
