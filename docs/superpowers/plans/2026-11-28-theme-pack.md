# Theme Pack Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship seven shader scenes as a new background kind, five new bundled fonts and ten new bundled themes that use them.

**Architecture:** `sda-core` gains `SceneKind` and `Background::Scene`. `sda-render` draws every scene with one fullscreen pipeline whose uniform carries the scene type, so `main.wgsl` switches between seven small scene functions. The app maps the new variant in its three background builders and adds a Scene form to the theme editor.

**Tech Stack:** Rust 1.88, Iced 0.14, wgpu 27 with WGSL, cosmic-text 0.15 with fontdb 0.23, `iced_test` for app tests.

**Spec:** `docs/superpowers/specs/2026-11-28-theme-pack-design.md`

## Global Constraints

- No new crates.
- `cargo clippy --workspace --all-targets -- -D warnings` stays clean after every task.
- Every UI string exists in English, Italian and Romanian. `as_fields` lists it and the count in `crates/sda-core/tests/i18n_test.rs` matches.
- Comments are short plain sentences. No parentheses and no dashes in comments or docs.
- `sda-core` does not use let chains. `sda-app` and `sda-render` may.
- Other work is in flight in this worktree. Find code by the names this plan gives, never by line number. Never revert a change you did not make.
- Commit steps run only when the owner allowed commits for this run. Stage only the files the task lists.
- One pass per scene. No textures. At most twelve noise samples per pixel.
- Shaders read `uv` and the `viewport` uniform. They never read the target size.
- No code is copied from Shadertoy or from The Book of Shaders.
- Never weaken a test to make it pass. Tune the shader or the theme intensity.
- GPU tests print a skip line and return when `headless::render_to_image` gives `None`.
- `SceneKind` order is the shader `kind` index. New kinds go at the end.

## File Structure

| File | Role |
|---|---|
| `crates/sda-core/src/theme.rs` | `SceneKind`, `Background::Scene`, five `BundledFont` variants |
| `crates/sda-core/src/theme/bundled.rs` | ten new themes, `VERSION` 3 |
| `crates/sda-core/src/i18n.rs` | nine new strings in three languages |
| `crates/sda-render/src/scene.rs` | `BackgroundState::Scene` |
| `crates/sda-render/src/background.rs` | `SceneUniform`, `ScenePipeline` |
| `crates/sda-render/src/lib.rs` | `BgPass::Scene`, prepare and draw |
| `crates/sda-render/src/fonts.rs` | ten new font files |
| `crates/sda-render/shaders/scene/common.wgsl` | new, vertex stage, hash, noise, dither |
| `crates/sda-render/shaders/scene/{silk,rays,water,bokeh,stars,aurora,mist}.wgsl` | new, one scene function each |
| `crates/sda-render/shaders/scene/main.wgsl` | new, `fs_main` with the switch |
| `crates/sda-render/tests/scene_test.rs` | new, scene property tests and the contrast test |
| `crates/sda-render/tests/fonts_test.rs` | new, weight and Romanian glyph tests |
| `crates/sda-app/src/msg/themes.rs` | `BgKind::Scene`, `ColorField::BgScene`, four `DraftEdit` variants |
| `crates/sda-app/src/state/themes.rs` | Scene edits and kind switching |
| `crates/sda-app/src/state/present.rs`, `state/live.rs`, `view/themes.rs` | map `Background::Scene` to `BackgroundState::Scene` |
| `crates/sda-app/src/view/theme_form.rs` | the Scene form |

---

### Task 1: `SceneKind` in the core

**Files:**
- Modify: `crates/sda-core/src/theme.rs`
- Test: `crates/sda-core/tests/theme_test.rs`

**Interfaces:**
- Consumes: nothing.
- Produces: `sda_core::theme::SceneKind` with variants `Rays, Bokeh, Silk, Aurora, Mist, Water, Stars` in that order, `SceneKind::all() -> [SceneKind; 7]`, `SceneKind::color_count(self) -> usize`. It derives `Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize`.

- [ ] **Step 1: Write the failing test**

Append to `crates/sda-core/tests/theme_test.rs`:

```rust
#[test]
fn scene_kinds_list_and_color_counts() {
    assert_eq!(SceneKind::all().len(), 7);
    assert_eq!(SceneKind::Rays as u32, 0);
    assert_eq!(SceneKind::Silk as u32, 2);
    assert_eq!(SceneKind::Stars as u32, 6);
    assert_eq!(SceneKind::Rays.color_count(), 2);
    assert_eq!(SceneKind::Water.color_count(), 2);
    assert_eq!(SceneKind::Bokeh.color_count(), 3);
    assert_eq!(SceneKind::Aurora.color_count(), 3);
    assert_eq!(SceneKind::Mist.color_count(), 3);
    assert_eq!(SceneKind::Stars.color_count(), 3);
    assert_eq!(SceneKind::Silk.color_count(), 4);
    for k in SceneKind::all() {
        let json = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<SceneKind>(&json).unwrap(), k);
    }
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p sda-core --test theme_test scene_kinds`
Expected: compile error, `SceneKind` not found.

- [ ] **Step 3: Add the type**

In `crates/sda-core/src/theme.rs`, directly above the doc comment `/// What is drawn behind the text.`:

```rust
/// A procedural animated background. The order is the `kind` index in
/// `shaders/scene/main.wgsl`, so new kinds go at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneKind {
    Rays,
    Bokeh,
    Silk,
    Aurora,
    Mist,
    Water,
    Stars,
}

impl SceneKind {
    /// Every scene in display order.
    pub fn all() -> [SceneKind; 7] {
        [
            SceneKind::Rays,
            SceneKind::Bokeh,
            SceneKind::Silk,
            SceneKind::Aurora,
            SceneKind::Mist,
            SceneKind::Water,
            SceneKind::Stars,
        ]
    }

    /// How many of the four color slots the scene reads. Slot 0 is the base.
    pub fn color_count(self) -> usize {
        match self {
            SceneKind::Rays | SceneKind::Water => 2,
            SceneKind::Bokeh | SceneKind::Aurora | SceneKind::Mist | SceneKind::Stars => 3,
            SceneKind::Silk => 4,
        }
    }
}
```

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p sda-core --test theme_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sda-core/src/theme.rs crates/sda-core/tests/theme_test.rs
git commit -m "feat(core): SceneKind names the seven shader scenes"
```

---

### Task 2: The scene pipeline with Silk

**Files:**
- Create: `crates/sda-render/shaders/scene/common.wgsl`
- Create: `crates/sda-render/shaders/scene/silk.wgsl`
- Create: `crates/sda-render/shaders/scene/main.wgsl`
- Create: `crates/sda-render/shaders/scene/LICENSE-paper-shaders.txt`
- Create: `crates/sda-render/shaders/scene/NOTICE-paper-shaders.txt`
- Modify: `crates/sda-render/src/scene.rs`
- Modify: `crates/sda-render/src/background.rs`
- Modify: `crates/sda-render/src/lib.rs`
- Test: `crates/sda-render/tests/scene_test.rs`

**Interfaces:**
- Consumes: `sda_core::theme::SceneKind` from Task 1.
- Produces:
  - `sda_render::BackgroundState::Scene { kind: SceneKind, colors: [Rgba; 4], speed: f32, intensity: f32 }`.
  - WGSL helpers in `common.wgsl` that later scene files call: `pcg(n: u32) -> u32`, `cell_hash(p: vec2<f32>) -> u32`, `rand01(n: u32) -> f32`, `vnoise(p: vec2<f32>) -> f32`, `fbm(p0: vec2<f32>) -> f32`, the uniform `u` with fields `colors`, `viewport`, `time`, `intensity`, `opacity`, `kind`.
  - In `main.wgsl` the locals `p` and `in.uv` and the `switch u.kind` that later tasks add cases to.
  - In `scene_test.rs` the helpers `scene(kind, speed, intensity, now) -> Scene`, `differing`, `off_base` and the list `DONE`.

- [ ] **Step 1: Write the failing tests**

Create `crates/sda-render/tests/scene_test.rs`:

```rust
//! Property tests for the scene shader. Sine and noise differ a little per
//! GPU, so nothing here compares against a golden image.

use image::RgbaImage;
use sda_core::theme::{Rgba, SceneKind, Transition};
use sda_render::{BackgroundState, Scene, headless};

/// Scenes with a shader so far. The last scene task swaps this for
/// `SceneKind::all`.
const DONE: [SceneKind; 1] = [SceneKind::Silk];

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
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p sda-render --test scene_test`
Expected: compile error, no variant `Scene` on `BackgroundState`.

- [ ] **Step 3: Add the scene state**

In `crates/sda-render/src/scene.rs` change the theme import to:

```rust
use sda_core::theme::{Rgba, SceneKind, Transition};
```

Add this variant to `BackgroundState` after `Particles`:

```rust
    /// A shader scene. Only the first `kind.color_count()` colors are read.
    Scene {
        kind: SceneKind,
        colors: [Rgba; 4],
        speed: f32,
        intensity: f32,
    },
```

- [ ] **Step 4: Fetch the Paper Shaders license files**

Silk and Water follow math from Paper Shaders, which is Apache 2.0.

```bash
mkdir -p crates/sda-render/shaders/scene
curl -fsSL https://raw.githubusercontent.com/paper-design/shaders/main/LICENSE \
  -o crates/sda-render/shaders/scene/LICENSE-paper-shaders.txt
curl -fsSL https://raw.githubusercontent.com/paper-design/shaders/main/NOTICE \
  -o crates/sda-render/shaders/scene/NOTICE-paper-shaders.txt
```

Expected: two files. The license is about 11 KB.

- [ ] **Step 5: Write `common.wgsl`**

Create `crates/sda-render/shaders/scene/common.wgsl`:

```wgsl
// Shared head of the scene shader. `ScenePipeline::new` appends the scene
// files and `main.wgsl` to this file.
//
// Colors arrive as encoded sRGB in 0..1. All mixing happens on encoded
// values, like the gradient shader. Opacity multiplies the encoded color,
// see `Scene::background_opacity`.

override srgb_target: u32 = 1u;

struct SceneU {
    colors: array<vec4<f32>, 4>,
    viewport: vec2<f32>,
    time: f32,
    intensity: f32,
    opacity: f32,
    kind: u32,
};

@group(0) @binding(0) var<uniform> u: SceneU;

struct Vertex {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Vertex {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var out: Vertex;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

fn to_target(c: vec3<f32>) -> vec3<f32> {
    if srgb_target == 0u {
        return c;
    }
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// Integer hash from PCG. Integer math gives the same bits on every GPU.
fn pcg(n: u32) -> u32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}

// Hash of the grid cell that holds `p`.
fn cell_hash(p: vec2<f32>) -> u32 {
    let i = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
    return pcg(i.x + pcg(i.y));
}

// A hash as a float in 0..1.
fn rand01(n: u32) -> f32 {
    return f32(n) / 4294967295.0;
}

// Value noise in 0..1 with one sample per grid corner.
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = rand01(cell_hash(i));
    let b = rand01(cell_hash(i + vec2<f32>(1.0, 0.0)));
    let c = rand01(cell_hash(i + vec2<f32>(0.0, 1.0)));
    let d = rand01(cell_hash(i + vec2<f32>(1.0, 1.0)));
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

// Three octaves of value noise in 0..1. Each octave is turned and scaled
// so the grids never line up. Technique: https://iquilezles.org/articles/fbm
fn fbm(p0: vec2<f32>) -> f32 {
    let turn = mat2x2<f32>(1.675, 1.146, -1.146, 1.675);
    var p = p0;
    var amp = 0.5;
    var sum = 0.0;
    for (var i = 0u; i < 3u; i++) {
        sum = sum + amp * vnoise(p);
        p = turn * p;
        amp = amp * 0.5;
    }
    return sum / 0.875;
}

// Triangular noise of one 8 bit step. Added to the encoded color it breaks
// up the bands a dark gradient shows on a projector.
fn dither(frag: vec2<f32>) -> f32 {
    let n = cell_hash(frag);
    return (rand01(n) + rand01(pcg(n)) - 1.0) / 255.0;
}

// Opacity, dither and the target conversion for an encoded color.
fn output_color(c: vec3<f32>, frag: vec2<f32>) -> vec4<f32> {
    let e = clamp(c * u.opacity + dither(frag), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(to_target(e), 1.0);
}
```

- [ ] **Step 6: Write `silk.wgsl`**

Create `crates/sda-render/shaders/scene/silk.wgsl`:

```wgsl
// Silk. A mesh gradient: four color points drift on slow orbits and every
// pixel takes a blend weighted by inverse distance, after sine warps bend
// the plane like cloth. The blend follows the mesh gradient of Paper
// Shaders, Apache 2.0, see LICENSE-paper-shaders.txt.
fn scene_silk(uv: vec2<f32>, t: f32) -> vec3<f32> {
    var q = uv;
    q.x = q.x + 0.12 * sin(t * 0.21 + q.y * 3.1) * cos(t * 0.13 + q.y * 1.7);
    q.y = q.y + 0.12 * cos(t * 0.17 + q.x * 2.7);
    q.x = q.x + 0.06 * sin(t * 0.11 + q.y * 5.3);
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let fi = f32(i);
        let center = 0.5 + 0.42 * vec2<f32>(
            sin(t * (0.09 + 0.03 * fi) + fi * 2.4),
            cos(t * (0.07 + 0.02 * fi) + fi * 1.3),
        );
        let w = 1.0 / (pow(distance(q, center), 3.5) + 0.001);
        sum = sum + u.colors[i].rgb * w;
        wsum = wsum + w;
    }
    return mix(u.colors[0].rgb, sum / wsum, u.intensity);
}
```

- [ ] **Step 7: Write `main.wgsl`**

Create `crates/sda-render/shaders/scene/main.wgsl`:

```wgsl
// Entry point of the scene shader. `kind` follows the order of `SceneKind`
// in `sda-core`. A kind without a case draws the base color.
@fragment
fn fs_main(in: Vertex) -> @location(0) vec4<f32> {
    let aspect = u.viewport.x / max(u.viewport.y, 1.0);
    // Centered coordinates in units of the height, y down.
    let p = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    var c = u.colors[0].rgb;
    switch u.kind {
        case 2u: {
            c = scene_silk(in.uv, u.time);
        }
        default: {
        }
    }
    return output_color(c, in.pos.xy);
}
```

- [ ] **Step 8: Add `ScenePipeline`**

In `crates/sda-render/src/background.rs` change the theme import to:

```rust
use sda_core::theme::{Rgba, SceneKind};
```

Append at the end of the file:

```rust
/// Uniform block for the scene shader. Colors are encoded sRGB and their
/// alpha is unused. `kind` picks the scene in `main.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SceneUniform {
    colors: [[f32; 4]; 4],
    viewport: [f32; 2],
    time: f32,
    intensity: f32,
    opacity: f32,
    kind: u32,
    _pad: [f32; 2],
}

/// Seconds added to the scene clock so the still at time 0, which every
/// thumbnail shows, is a good frame.
fn time_offset(kind: SceneKind) -> f32 {
    match kind {
        SceneKind::Rays => 12.0,
        SceneKind::Bokeh => 30.0,
        SceneKind::Silk => 47.0,
        SceneKind::Aurora => 21.0,
        SceneKind::Mist => 60.0,
        SceneKind::Water => 9.0,
        SceneKind::Stars => 5.0,
    }
}

/// Every shader scene. One pipeline draws them all and the uniform says
/// which one.
pub struct ScenePipeline(UniformPass);

impl ScenePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let source = concat!(
            include_str!("../shaders/scene/common.wgsl"),
            include_str!("../shaders/scene/silk.wgsl"),
            include_str!("../shaders/scene/main.wgsl"),
        );
        ScenePipeline(UniformPass::new(
            device,
            format,
            "scene",
            source,
            size_of::<SceneUniform>() as u64,
            None,
        ))
    }

    pub fn slot(&self, device: &wgpu::Device) -> UniformSlot {
        self.0.slot(device)
    }

    /// `now_secs` is the scene clock. `size` is the scene size in pixels
    /// and gives the aspect ratio.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &self,
        queue: &wgpu::Queue,
        slot: &UniformSlot,
        kind: SceneKind,
        colors: &[Rgba; 4],
        speed: f32,
        intensity: f32,
        now_secs: f32,
        size: (u32, u32),
        opacity: f32,
    ) {
        self.0.write(
            queue,
            slot,
            &SceneUniform {
                colors: colors.map(|c| encoded(c, 1.0)),
                viewport: [size.0 as f32, size.1 as f32],
                time: speed * now_secs + time_offset(kind),
                intensity: intensity.clamp(0.0, 1.0),
                opacity: opacity.clamp(0.0, 1.0),
                kind: kind as u32,
                _pad: [0.0; 2],
            },
        );
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: &UniformSlot) {
        self.0.draw(pass, slot, 3);
    }
}
```

- [ ] **Step 9: Wire the pipeline into `Renderer`**

In `crates/sda-render/src/lib.rs`:

Change the background import to:

```rust
use background::{GradientPipeline, ParticlesPipeline, ScenePipeline, SolidPipeline};
```

Add a variant to `BgPass` after `Particles`:

```rust
    /// One fullscreen scene shader.
    Scene,
```

Add a field to `Prepared` after `particle_count`:

```rust
    scene: UniformSlot,
```

Add a field to `Renderer` after `particles`:

```rust
    scene: ScenePipeline,
```

In `Renderer::new` after the `particles` line:

```rust
            scene: ScenePipeline::new(device, format),
```

In `new_prepared` after `particle_count: 0,`:

```rust
            scene: self.scene.slot(device),
```

In `prepare`, add this arm to the `match &scene.background` after the `Particles` arm:

```rust
            BackgroundState::Scene {
                kind,
                colors,
                speed,
                intensity,
            } => {
                self.scene.prepare(
                    queue,
                    &p.scene,
                    *kind,
                    colors,
                    *speed,
                    *intensity,
                    scene.now_secs,
                    scene.size,
                    opacity,
                );
                BgPass::Scene
            }
```

In `render`, add this arm to the `match p.bg`:

```rust
            BgPass::Scene => self.scene.draw(&mut pass, &p.scene),
```

- [ ] **Step 10: Run the tests to verify they pass**

Run: `cargo test -p sda-render --test scene_test`
Expected: 4 tests PASS. A WGSL error shows up here as a panic from wgpu with the line of the shader. Fix the shader, not the test.

Run: `cargo test -p sda-render`
Expected: all golden tests still PASS.

- [ ] **Step 11: Lint and commit**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

```bash
git add crates/sda-render/shaders/scene crates/sda-render/src/scene.rs \
  crates/sda-render/src/background.rs crates/sda-render/src/lib.rs \
  crates/sda-render/tests/scene_test.rs
git commit -m "feat(render): one scene pipeline, Silk is the first scene"
```

---

### Task 3: Rays and Water

**Files:**
- Create: `crates/sda-render/shaders/scene/rays.wgsl`
- Create: `crates/sda-render/shaders/scene/water.wgsl`
- Modify: `crates/sda-render/shaders/scene/main.wgsl`
- Modify: `crates/sda-render/src/background.rs`
- Test: `crates/sda-render/tests/scene_test.rs`

**Interfaces:**
- Consumes: from Task 2 the WGSL helpers `vnoise`, the uniform `u`, the local `p` in `fs_main`, and the test list `DONE`.
- Produces: `scene_rays(p: vec2<f32>, t: f32) -> vec3<f32>` as case `0u` and `scene_water(p: vec2<f32>, t: f32) -> vec3<f32>` as case `5u`.

- [ ] **Step 1: Extend the test list**

In `crates/sda-render/tests/scene_test.rs` replace the `DONE` line with:

```rust
const DONE: [SceneKind; 3] = [SceneKind::Silk, SceneKind::Rays, SceneKind::Water];
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p sda-render --test scene_test`
Expected: FAIL with `Rays: only 0 pixels differ from the base`.

- [ ] **Step 3: Write `rays.wgsl`**

Create `crates/sda-render/shaders/scene/rays.wgsl`:

```wgsl
// Rays. Shafts of light fan down from a point above the top edge. Each
// shaft is a streak of value noise along the angle around that point, so
// shafts widen with distance like real ones.
fn scene_rays(p: vec2<f32>, t: f32) -> vec3<f32> {
    let o = p - vec2<f32>(-0.25, -0.85);
    let r = length(o);
    // Angle from straight down. Every pixel of the screen is below the
    // source, so the atan2 seam is never visible.
    let a = atan2(o.x, o.y);
    let wide = vnoise(vec2<f32>(a * 9.0 + t * 0.05, t * 0.07));
    let fine = vnoise(vec2<f32>(a * 23.0 - t * 0.04, 7.0 + t * 0.05));
    let shafts = wide * wide * 0.6 + pow(wide * fine, 1.5) * 0.8;
    let fall = exp(-r * 1.1);
    let glow = exp(-r * r * 2.2) * 0.6;
    let fan = 1.0 - smoothstep(0.2, 1.25, abs(a));
    let light = (shafts * fall * 1.3 + glow) * fan;
    return u.colors[0].rgb + u.colors[1].rgb * light * u.intensity;
}
```

- [ ] **Step 4: Write `water.wgsl`**

Create `crates/sda-render/shaders/scene/water.wgsl`:

```wgsl
// Water. Caustic light on a pool floor. Six turned sine steps feed each
// other and the sum is sharpened into thin bright lines. The loop follows
// the water shader of Paper Shaders, Apache 2.0, see
// LICENSE-paper-shaders.txt.
fn scene_water(p: vec2<f32>, t: f32) -> vec3<f32> {
    // A turn of half a radian.
    let turn = mat2x2<f32>(0.8776, 0.4794, -0.4794, 0.8776);
    var q = p * 2.2;
    var n = vec2<f32>(0.0);
    var acc = 0.0;
    var scale = 1.0;
    for (var j = 0u; j < 6u; j++) {
        q = turn * q;
        n = turn * n;
        let w = q * scale + f32(j) + n + t * 0.12;
        n = n + sin(w);
        acc = acc + (cos(w.x) + cos(w.y)) / scale;
        scale = scale * 1.2;
    }
    let v = clamp(acc * 0.12 + 0.5, 0.0, 1.0);
    let lines = pow(v, 4.0);
    return u.colors[0].rgb + u.colors[1].rgb * lines * u.intensity;
}
```

- [ ] **Step 5: Add the cases and the sources**

In `crates/sda-render/shaders/scene/main.wgsl` add this case above `case 2u`:

```wgsl
        case 0u: {
            c = scene_rays(p, u.time);
        }
```

and this one below the `case 2u` block:

```wgsl
        case 5u: {
            c = scene_water(p, u.time);
        }
```

In `ScenePipeline::new` in `crates/sda-render/src/background.rs` the `concat!` becomes:

```rust
        let source = concat!(
            include_str!("../shaders/scene/common.wgsl"),
            include_str!("../shaders/scene/silk.wgsl"),
            include_str!("../shaders/scene/rays.wgsl"),
            include_str!("../shaders/scene/water.wgsl"),
            include_str!("../shaders/scene/main.wgsl"),
        );
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p sda-render --test scene_test`
Expected: 4 tests PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-render/shaders/scene crates/sda-render/src/background.rs \
  crates/sda-render/tests/scene_test.rs
git commit -m "feat(render): Rays and Water scenes"
```

---

### Task 4: Bokeh and Stars

**Files:**
- Create: `crates/sda-render/shaders/scene/bokeh.wgsl`
- Create: `crates/sda-render/shaders/scene/stars.wgsl`
- Modify: `crates/sda-render/shaders/scene/main.wgsl`
- Modify: `crates/sda-render/src/background.rs`
- Test: `crates/sda-render/tests/scene_test.rs`

**Interfaces:**
- Consumes: from Task 2 the WGSL helpers `pcg`, `cell_hash`, `rand01`, the uniform `u`, the local `p` in `fs_main`, and the test list `DONE`.
- Produces: `scene_bokeh(p: vec2<f32>, t: f32) -> vec3<f32>` as case `1u` and `scene_stars(p: vec2<f32>, t: f32) -> vec3<f32>` as case `6u`.

- [ ] **Step 1: Extend the test list**

In `crates/sda-render/tests/scene_test.rs` replace the `DONE` line with:

```rust
const DONE: [SceneKind; 5] = [
    SceneKind::Silk,
    SceneKind::Rays,
    SceneKind::Water,
    SceneKind::Bokeh,
    SceneKind::Stars,
];
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p sda-render --test scene_test`
Expected: FAIL with `Bokeh: only 0 pixels differ from the base`.

- [ ] **Step 3: Write `bokeh.wgsl`**

Create `crates/sda-render/shaders/scene/bokeh.wgsl`:

```wgsl
// Bokeh. Soft discs of light drift at five depths. Each grid cell of a
// layer holds one disc that never leaves its cell, so one hash per layer
// is enough. Technique: https://iquilezles.org/articles/voronoilines

// One layer. Returns the light of the first and of the second color.
// `blur` in 0..1 softens the disc edge, 1 is fully out of focus.
fn bokeh_layer(p: vec2<f32>, scale: f32, seed: f32, blur: f32, t: f32) -> vec2<f32> {
    let drift = vec2<f32>(seed * 17.3 + t * 0.011 * seed, seed * 9.1 - t * 0.007 * seed);
    let g = p * scale + drift;
    let c = floor(g);
    let n = cell_hash(c + seed * 101.0);
    let n2 = pcg(n);
    let n3 = pcg(n2);
    let n4 = pcg(n3);
    // Center within 0.2 of the cell middle and radius up to 0.3 keep the
    // disc inside its cell.
    let center = c + 0.5 + (vec2<f32>(rand01(n), rand01(n2)) - 0.5) * 0.4;
    let radius = 0.12 + 0.18 * rand01(n3);
    let d = length(g - center);
    let disc = 1.0 - smoothstep(radius * (1.0 - blur), radius, d);
    let pulse = 0.65 + 0.35 * sin(t * (0.15 + 0.2 * rand01(n4)) + rand01(n2) * 6.283);
    let second = step(0.5, fract(rand01(n) * 7.0));
    return vec2<f32>(1.0 - second, second) * disc * rand01(n4) * pulse;
}

fn scene_bokeh(p: vec2<f32>, t: f32) -> vec3<f32> {
    var l = bokeh_layer(p, 2.0, 1.0, 0.8, t) * 0.5;
    l = l + bokeh_layer(p, 3.0, 2.0, 0.6, t) * 0.65;
    l = l + bokeh_layer(p, 4.5, 3.0, 0.45, t) * 0.8;
    l = l + bokeh_layer(p, 6.5, 4.0, 0.3, t) * 0.9;
    l = l + bokeh_layer(p, 9.0, 5.0, 0.2, t);
    let light = u.colors[1].rgb * l.x + u.colors[2].rgb * l.y;
    return u.colors[0].rgb + light * u.intensity;
}
```

- [ ] **Step 4: Write `stars.wgsl`**

Create `crates/sda-render/shaders/scene/stars.wgsl`:

```wgsl
// Stars. Three layers of a night sky with a slow twinkle. Each grid cell
// holds at most one star. Technique: https://iquilezles.org/articles/voronoilines

// One layer. Returns the light of the first and of the second star color.
fn star_layer(p: vec2<f32>, scale: f32, seed: f32, t: f32) -> vec2<f32> {
    let g = p * scale + seed * 37.0;
    let c = floor(g);
    let n = cell_hash(c);
    let n2 = pcg(n);
    let n3 = pcg(n2);
    let center = c + 0.5 + (vec2<f32>(rand01(n), rand01(n2)) - 0.5) * 0.6;
    // Distance in units of the screen height, so every layer has the same
    // star size.
    let d = length(g - center) / scale;
    // The fourth power leaves a few bright stars among many faint ones.
    let mag = pow(rand01(n3), 4.0);
    let twinkle = 0.7 + 0.3 * sin(t * (0.4 + rand01(n2)) + rand01(n) * 6.283);
    let core = exp(-d * d * 60000.0);
    let halo = exp(-d * 220.0) * 0.25;
    let second = step(0.75, rand01(pcg(n3)));
    return vec2<f32>(1.0 - second, second) * (core + halo) * mag * twinkle;
}

fn scene_stars(p: vec2<f32>, t: f32) -> vec3<f32> {
    var l = star_layer(p, 9.0, 1.0, t);
    l = l + star_layer(p, 16.0, 2.0, t) * 0.7;
    l = l + star_layer(p, 28.0, 3.0, t) * 0.45;
    let light = u.colors[1].rgb * l.x + u.colors[2].rgb * l.y;
    return u.colors[0].rgb + light * u.intensity;
}
```

- [ ] **Step 5: Add the cases and the sources**

In `crates/sda-render/shaders/scene/main.wgsl` add below the `case 0u` block:

```wgsl
        case 1u: {
            c = scene_bokeh(p, u.time);
        }
```

and below the `case 5u` block:

```wgsl
        case 6u: {
            c = scene_stars(p, u.time);
        }
```

In `ScenePipeline::new` add these two lines above the `main.wgsl` line of the `concat!`:

```rust
            include_str!("../shaders/scene/bokeh.wgsl"),
            include_str!("../shaders/scene/stars.wgsl"),
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p sda-render --test scene_test`
Expected: 4 tests PASS. If Stars misses the 200 pixel bar by a little, raise the three layer weights in `scene_stars`, not the bar.

- [ ] **Step 7: Commit**

```bash
git add crates/sda-render/shaders/scene crates/sda-render/src/background.rs \
  crates/sda-render/tests/scene_test.rs
git commit -m "feat(render): Bokeh and Stars scenes"
```

---

### Task 5: Aurora and Mist

**Files:**
- Create: `crates/sda-render/shaders/scene/aurora.wgsl`
- Create: `crates/sda-render/shaders/scene/mist.wgsl`
- Modify: `crates/sda-render/shaders/scene/main.wgsl`
- Modify: `crates/sda-render/src/background.rs`
- Test: `crates/sda-render/tests/scene_test.rs`

**Interfaces:**
- Consumes: from Task 2 the WGSL helpers `vnoise`, `fbm`, the uniform `u`, the local `p` in `fs_main`, and the test list `DONE`.
- Produces: `scene_aurora(p: vec2<f32>, t: f32) -> vec3<f32>` as case `3u` and `scene_mist(p: vec2<f32>, t: f32) -> vec3<f32>` as case `4u`. After this task every `SceneKind` has a shader and the tests loop over `SceneKind::all()`.

- [ ] **Step 1: Test every kind**

In `crates/sda-render/tests/scene_test.rs` delete the `DONE` constant and its doc comment. Replace each `for kind in DONE {` with:

```rust
    for kind in SceneKind::all() {
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p sda-render --test scene_test`
Expected: FAIL with `Aurora: only 0 pixels differ from the base`.

- [ ] **Step 3: Write `aurora.wgsl`**

Create `crates/sda-render/shaders/scene/aurora.wgsl`:

```wgsl
// Aurora. Two curtains of light. Each hangs from a slow wavy line, has a
// sharp lower edge and fades upward, with fine vertical strands. The color
// shifts from the low tint to the high tint with height.
fn scene_aurora(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = u.colors[0].rgb;
    for (var i = 0u; i < 2u; i++) {
        let fi = f32(i);
        let phase = fi * 2.7;
        let wave = 0.10 * sin(p.x * (2.1 + 1.3 * fi) + t * 0.10 + phase);
        let wobble = 0.12 * (fbm(vec2<f32>(p.x * 1.3 + phase, t * 0.04)) - 0.5);
        let edge = 0.12 + 0.14 * fi + wave + wobble;
        // Height above the lower edge. The y axis points down.
        let h = edge - p.y;
        let above = exp(-max(h, 0.0) * 3.2);
        let below = exp(-max(-h, 0.0) * 28.0);
        let strands = 0.55 + 0.45 * vnoise(vec2<f32>(p.x * 26.0 + phase * 3.0, p.y * 1.5 - t * 0.05));
        let glow = above * below * strands * (1.0 - 0.35 * fi);
        let tint = mix(u.colors[1].rgb, u.colors[2].rgb, smoothstep(0.0, 0.45, h));
        c = c + tint * glow * u.intensity;
    }
    return c;
}
```

- [ ] **Step 4: Write `mist.wgsl`**

Create `crates/sda-render/shaders/scene/mist.wgsl`:

```wgsl
// Mist. Slow fog built from fbm with one warp level, plus a warm glow
// from the upper left like a low sun behind the fog. Nine noise samples.
// Technique: https://iquilezles.org/articles/warp
fn scene_mist(p: vec2<f32>, t: f32) -> vec3<f32> {
    let q = p * 1.4;
    let w = vec2<f32>(
        fbm(q + vec2<f32>(t * 0.020, 0.0)),
        fbm(q + vec2<f32>(5.2, 1.3 - t * 0.016)),
    );
    let f = fbm(q + 2.0 * w + vec2<f32>(-t * 0.012, t * 0.008));
    let fog = smoothstep(0.25, 0.85, f);
    let glow = exp(-length(p - vec2<f32>(-0.55, -0.35)) * 2.2) * (0.4 + 0.6 * w.x);
    let base = u.colors[0].rgb;
    return base
        + (u.colors[1].rgb - base) * fog * u.intensity * 0.55
        + u.colors[2].rgb * glow * u.intensity * 0.35;
}
```

- [ ] **Step 5: Add the cases and the sources**

In `crates/sda-render/shaders/scene/main.wgsl` add below the `case 2u` block:

```wgsl
        case 3u: {
            c = scene_aurora(p, u.time);
        }
        case 4u: {
            c = scene_mist(p, u.time);
        }
```

The switch now has cases `0u` to `6u` in order. Change the comment above `fs_main` to:

```wgsl
// Entry point of the scene shader. `kind` follows the order of `SceneKind`
// in `sda-core`.
```

In `ScenePipeline::new` add these two lines above the `main.wgsl` line of the `concat!`:

```rust
            include_str!("../shaders/scene/aurora.wgsl"),
            include_str!("../shaders/scene/mist.wgsl"),
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p sda-render --test scene_test`
Expected: 4 tests PASS for all seven kinds.

Run: `cargo test -p sda-render`
Expected: PASS.

- [ ] **Step 7: Lint and commit**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

```bash
git add crates/sda-render/shaders/scene crates/sda-render/src/background.rs \
  crates/sda-render/tests/scene_test.rs
git commit -m "feat(render): Aurora and Mist scenes, every kind has a shader"
```

---

### Task 6: Five new bundled fonts

**Files:**
- Create: ten `.ttf` files and five `OFL-*.txt` files in `crates/sda-render/fonts/`
- Modify: `crates/sda-render/src/fonts.rs`
- Modify: `crates/sda-core/src/theme.rs`
- Test: `crates/sda-core/tests/theme_test.rs`
- Test: `crates/sda-render/tests/fonts_test.rs`

**Interfaces:**
- Consumes: nothing from earlier tasks.
- Produces: `BundledFont::PlayfairDisplay`, `BundledFont::Literata`, `BundledFont::Jost`, `BundledFont::NunitoSans`, `BundledFont::Cinzel`. Their `family()` strings are `"Playfair Display"`, `"Literata"`, `"Jost"`, `"Nunito Sans"`, `"Cinzel"`. `BundledFont::all()` returns `[BundledFont; 9]`.

- [ ] **Step 1: Download the fonts and their licenses**

All five families are SIL OFL 1.1. Every URL answered 200 on 2026-11-28.

```bash
cd crates/sda-render/fonts
get() { curl -fsSL "$1" -o "$2"; }
get https://raw.githubusercontent.com/aaronbell/Playfair-Display/master/fonts/ttf/PlayfairDisplay-Regular.ttf PlayfairDisplay-Regular.ttf
get https://raw.githubusercontent.com/aaronbell/Playfair-Display/master/fonts/ttf/PlayfairDisplay-Bold.ttf PlayfairDisplay-Bold.ttf
get https://raw.githubusercontent.com/googlefonts/literata/main/fonts/ttf/Literata-Regular.ttf Literata-Regular.ttf
get https://raw.githubusercontent.com/googlefonts/literata/main/fonts/ttf/Literata-SemiBold.ttf Literata-SemiBold.ttf
get https://raw.githubusercontent.com/indestructible-type/Jost/master/fonts/ttf/Jost-400-Book.ttf Jost-Regular.ttf
get https://raw.githubusercontent.com/indestructible-type/Jost/master/fonts/ttf/Jost-600-Semi.ttf Jost-SemiBold.ttf
get "https://raw.githubusercontent.com/googlefonts/NunitoSans/main/fonts/old%20statics/ttf/NunitoSans-Regular.ttf" NunitoSans-Regular.ttf
get "https://raw.githubusercontent.com/googlefonts/NunitoSans/main/fonts/old%20statics/ttf/NunitoSans-SemiBold.ttf" NunitoSans-SemiBold.ttf
get https://raw.githubusercontent.com/NDISCOVER/Cinzel/master/fonts/ttf/Cinzel-Regular.ttf Cinzel-Regular.ttf
get https://raw.githubusercontent.com/NDISCOVER/Cinzel/master/fonts/ttf/Cinzel-Bold.ttf Cinzel-Bold.ttf
get https://raw.githubusercontent.com/aaronbell/Playfair-Display/master/OFL.txt OFL-PlayfairDisplay.txt
get https://raw.githubusercontent.com/googlefonts/literata/main/OFL.txt OFL-Literata.txt
get https://raw.githubusercontent.com/indestructible-type/Jost/master/OFL.txt OFL-Jost.txt
get https://raw.githubusercontent.com/googlefonts/NunitoSans/main/OFL.txt OFL-NunitoSans.txt
get https://raw.githubusercontent.com/NDISCOVER/Cinzel/master/OFL.txt OFL-Cinzel.txt
cd -
ls -la crates/sda-render/fonts
```

Expected sizes in bytes: Playfair 232052 and 240480, Literata 319964 and 329068, Jost 90780 and 104416, Nunito Sans 140408 and 141236, Cinzel 66996 and 68768. Each OFL file is about 4 KB.

- [ ] **Step 2: Write the failing tests**

In `crates/sda-core/tests/theme_test.rs` replace the body of `font_families_and_labels` with:

```rust
    assert_eq!(BundledFont::all().len(), 9);
    assert_eq!(BundledFont::NotoSerif.label(), "Noto Serif");
    assert_eq!(
        Font::Bundled(BundledFont::RobotoSlab).family(),
        "Roboto Slab"
    );
    assert_eq!(BundledFont::PlayfairDisplay.family(), "Playfair Display");
    assert_eq!(BundledFont::Literata.family(), "Literata");
    assert_eq!(BundledFont::Jost.family(), "Jost");
    assert_eq!(BundledFont::NunitoSans.family(), "Nunito Sans");
    assert_eq!(BundledFont::Cinzel.family(), "Cinzel");
    assert_eq!(Font::System("Georgia".into()).family(), "Georgia");
```

Create `crates/sda-render/tests/fonts_test.rs`:

```rust
//! The new bundled faces resolve the way themes expect. A bold request
//! finds the heavy file of the family and Romanian letters never fall back
//! to another family.

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, fontdb};

/// Each new family with the weight of its heavy file.
const NEW: [(&str, u16); 5] = [
    ("Playfair Display", 700),
    ("Literata", 600),
    ("Jost", 600),
    ("Nunito Sans", 600),
    ("Cinzel", 700),
];

/// A font system that holds only the bundled faces, so a fallback can only
/// land on another bundled family.
fn bundled_only() -> FontSystem {
    let mut db = fontdb::Database::new();
    for (_, bytes) in sda_render::fonts() {
        db.load_font_data(bytes.to_vec());
    }
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

/// Family, weight and glyph id of every glyph `text` shapes to.
fn glyphs(
    fs: &mut FontSystem,
    family: &str,
    weight: Weight,
    text: &str,
) -> Vec<(String, u16, u16)> {
    let mut buf = Buffer::new(fs, Metrics::new(40.0, 48.0));
    buf.set_size(fs, Some(4000.0), Some(200.0));
    let attrs = Attrs::new().family(Family::Name(family)).weight(weight);
    buf.set_text(fs, text, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(fs, false);
    let ids: Vec<(fontdb::ID, u16)> = buf
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|g| (g.font_id, g.glyph_id)))
        .collect();
    ids.into_iter()
        .map(|(id, glyph)| {
            let face = fs.db_mut().face(id).expect("face of a shaped glyph");
            (face.families[0].0.clone(), face.weight.0, glyph)
        })
        .collect()
}

#[test]
fn a_bold_request_finds_the_heavy_face() {
    let mut fs = bundled_only();
    for (family, heavy) in NEW {
        let bold = glyphs(&mut fs, family, Weight::BOLD, "Slava");
        assert!(!bold.is_empty(), "{family}");
        assert!(
            bold.iter().all(|(f, w, _)| f == family && *w == heavy),
            "{family} bold: {bold:?}"
        );
        let regular = glyphs(&mut fs, family, Weight::NORMAL, "Slava");
        assert!(
            regular.iter().all(|(f, w, _)| f == family && *w == 400),
            "{family} regular: {regular:?}"
        );
    }
}

#[test]
fn romanian_letters_come_from_the_family() {
    let mut fs = bundled_only();
    for (family, _) in NEW {
        let got = glyphs(&mut fs, family, Weight::NORMAL, "ȘșȚțĂăÂâÎî");
        assert!(!got.is_empty(), "{family}");
        assert!(
            got.iter().all(|(f, _, glyph)| f == family && *glyph != 0),
            "{family}: {got:?}"
        );
    }
}
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p sda-core --test theme_test font_families`
Expected: compile error, no variant `PlayfairDisplay`.

Run: `cargo test -p sda-render --test fonts_test`
Expected: FAIL, the new families are not loaded so glyphs come from another family or the list is empty.

- [ ] **Step 4: Add the variants**

In `crates/sda-core/src/theme.rs` the `BundledFont` enum becomes:

```rust
pub enum BundledFont {
    Inter,
    NotoSerif,
    Lora,
    RobotoSlab,
    PlayfairDisplay,
    Literata,
    Jost,
    NunitoSans,
    Cinzel,
}
```

`all` becomes:

```rust
    /// Every bundled font in display order.
    pub fn all() -> [BundledFont; 9] {
        [
            BundledFont::Inter,
            BundledFont::NotoSerif,
            BundledFont::Lora,
            BundledFont::RobotoSlab,
            BundledFont::PlayfairDisplay,
            BundledFont::Literata,
            BundledFont::Jost,
            BundledFont::NunitoSans,
            BundledFont::Cinzel,
        ]
    }
```

Add these arms to `family`:

```rust
            BundledFont::PlayfairDisplay => "Playfair Display",
            BundledFont::Literata => "Literata",
            BundledFont::Jost => "Jost",
            BundledFont::NunitoSans => "Nunito Sans",
            BundledFont::Cinzel => "Cinzel",
```

- [ ] **Step 5: Load the files**

In `crates/sda-render/src/fonts.rs` replace the module doc with:

```rust
//! Bundled fonts. Roboto Slab is Apache 2.0. Every other family is OFL.
//! The license texts live next to the ttf files. Literata, Jost and Nunito
//! Sans ship a SemiBold as their heavy face, which a bold request picks.
```

Add these entries at the end of the slice in `fonts()`:

```rust
        (
            "Playfair Display",
            include_bytes!("../fonts/PlayfairDisplay-Regular.ttf"),
        ),
        (
            "Playfair Display",
            include_bytes!("../fonts/PlayfairDisplay-Bold.ttf"),
        ),
        ("Literata", include_bytes!("../fonts/Literata-Regular.ttf")),
        ("Literata", include_bytes!("../fonts/Literata-SemiBold.ttf")),
        ("Jost", include_bytes!("../fonts/Jost-Regular.ttf")),
        ("Jost", include_bytes!("../fonts/Jost-SemiBold.ttf")),
        (
            "Nunito Sans",
            include_bytes!("../fonts/NunitoSans-Regular.ttf"),
        ),
        (
            "Nunito Sans",
            include_bytes!("../fonts/NunitoSans-SemiBold.ttf"),
        ),
        ("Cinzel", include_bytes!("../fonts/Cinzel-Regular.ttf")),
        ("Cinzel", include_bytes!("../fonts/Cinzel-Bold.ttf")),
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p sda-core --test theme_test`
Expected: PASS.

Run: `cargo test -p sda-render --test fonts_test`
Expected: 2 tests PASS.

If a family name or a weight in the failure message differs from the `NEW` table, the font file reports something else than expected. Stop and report the message to the owner. Do not edit a font file and do not change the table to match.

- [ ] **Step 7: Lint and commit**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

```bash
git add crates/sda-render/fonts crates/sda-render/src/fonts.rs \
  crates/sda-render/tests/fonts_test.rs crates/sda-core/src/theme.rs \
  crates/sda-core/tests/theme_test.rs
git commit -m "feat: bundle Playfair Display, Literata, Jost, Nunito Sans and Cinzel"
```

---

### Task 7: `Background::Scene`, strings and the editor

**Files:**
- Modify: `crates/sda-core/src/theme.rs`
- Modify: `crates/sda-core/src/i18n.rs`
- Modify: `crates/sda-app/src/msg/themes.rs`
- Modify: `crates/sda-app/src/state/themes.rs`
- Modify: `crates/sda-app/src/state/present.rs`
- Modify: `crates/sda-app/src/state/live.rs`
- Modify: `crates/sda-app/src/view/themes.rs`
- Modify: `crates/sda-app/src/view/theme_form.rs`
- Test: `crates/sda-core/tests/theme_test.rs`
- Test: `crates/sda-core/tests/i18n_test.rs`
- Test: `crates/sda-app/tests/themes_test.rs`

**Interfaces:**
- Consumes: `SceneKind` from Task 1 and `BackgroundState::Scene { kind, colors, speed, intensity }` from Task 2.
- Produces:
  - `Background::Scene { kind: SceneKind, colors: [Rgba; 4], speed: f32, intensity: f32 }` in `sda_core::theme`.
  - `Strings` fields `theme_bg_scene`, `intensity`, `scene_rays`, `scene_bokeh`, `scene_silk`, `scene_aurora`, `scene_mist`, `scene_water`, `scene_stars`.
  - `BgKind::Scene`, `ColorField::BgScene(usize)`, `DraftEdit::BgSceneKind(SceneKind)`, `DraftEdit::BgSceneColor(usize, Rgba)`, `DraftEdit::BgSceneSpeed(f32)`, `DraftEdit::BgSceneIntensity(f32)`.

- [ ] **Step 1: Write the failing core tests**

In `crates/sda-core/tests/theme_test.rs`, inside `theme_json_round_trips_every_background`, turn the array into a `Vec` and add one scene per kind. The loop header changes from `for bg in [` to:

```rust
    let mut all = vec![
```

Close that list with `];` where the array closed with `] {`, then add:

```rust
    for kind in SceneKind::all() {
        all.push(Background::Scene {
            kind,
            colors: [
                Rgba::new(1, 2, 3, 255),
                Rgba::new(4, 5, 6, 255),
                Rgba::new(7, 8, 9, 255),
                Rgba::new(10, 11, 12, 255),
            ],
            speed: 0.8,
            intensity: 0.6,
        });
    }
    for bg in all {
```

Append two tests:

```rust
fn silk(speed: f32, intensity: f32) -> Background {
    Background::Scene {
        kind: SceneKind::Silk,
        colors: [Rgba::new(1, 2, 3, 255); 4],
        speed,
        intensity,
    }
}

#[test]
fn a_scene_is_animated_only_when_it_has_speed() {
    assert!(!silk(0.0, 0.5).is_animated());
    assert!(silk(0.1, 0.5).is_animated());
    assert_eq!(silk(1.0, 0.5).kind_label(), "Scene");
}

#[test]
fn cache_key_changes_with_every_scene_field() {
    let key = |background: Background| {
        Theme {
            background,
            ..Theme::default()
        }
        .cache_key()
    };
    let base = key(silk(1.0, 0.5));
    assert_ne!(base, key(silk(0.9, 0.5)));
    assert_ne!(base, key(silk(1.0, 0.4)));
    let mut other_kind = silk(1.0, 0.5);
    if let Background::Scene { kind, .. } = &mut other_kind {
        *kind = SceneKind::Rays;
    }
    assert_ne!(base, key(other_kind));
    let mut other_color = silk(1.0, 0.5);
    if let Background::Scene { colors, .. } = &mut other_color {
        colors[3] = Rgba::new(9, 9, 9, 255);
    }
    assert_ne!(base, key(other_color));
}
```

In `crates/sda-core/tests/i18n_test.rs`, in `field_count_matches_struct`, raise the expected number by 9. Read the number that is there first, other work changes it.

- [ ] **Step 2: Run the core tests to verify they fail**

Run: `cargo test -p sda-core --test theme_test`
Expected: compile error, no variant `Scene` on `Background`.

- [ ] **Step 3: Add the variant to the core**

In `crates/sda-core/src/theme.rs` add to `enum Background` after `Video`:

```rust
    /// A shader scene. Slot 0 of `colors` is the base. The scene reads only
    /// its first `kind.color_count()` slots.
    Scene {
        kind: SceneKind,
        colors: [Rgba; 4],
        speed: f32,
        intensity: f32,
    },
```

In `kind_label` add:

```rust
            Background::Scene { .. } => "Scene",
```

In `is_animated` add:

```rust
            Background::Scene { speed, .. } => *speed > 0.0,
```

In `impl Hash for Background` add:

```rust
            Background::Scene {
                kind,
                colors,
                speed,
                intensity,
            } => {
                5u8.hash(h);
                kind.hash(h);
                colors.hash(h);
                speed.to_bits().hash(h);
                intensity.to_bits().hash(h);
            }
```

- [ ] **Step 4: Add the strings**

In `crates/sda-core/src/i18n.rs`:

In `struct Strings` add after `pub theme_bg_video: String,`:

```rust
    pub theme_bg_scene: String,
```

and after `pub speed: String,`:

```rust
    pub intensity: String,
    pub scene_rays: String,
    pub scene_bokeh: String,
    pub scene_silk: String,
    pub scene_aurora: String,
    pub scene_mist: String,
    pub scene_water: String,
    pub scene_stars: String,
```

In `as_fields` add after `&self.theme_bg_video,`:

```rust
            &self.theme_bg_scene,
```

and after `&self.speed,`:

```rust
            &self.intensity,
            &self.scene_rays,
            &self.scene_bokeh,
            &self.scene_silk,
            &self.scene_aurora,
            &self.scene_mist,
            &self.scene_water,
            &self.scene_stars,
```

In the English constructor add after its `theme_bg_video` line:

```rust
            theme_bg_scene: "Scene".into(),
```

and after its `speed` line:

```rust
            intensity: "Intensity".into(),
            scene_rays: "Light rays".into(),
            scene_bokeh: "Bokeh".into(),
            scene_silk: "Silk".into(),
            scene_aurora: "Aurora".into(),
            scene_mist: "Mist".into(),
            scene_water: "Water".into(),
            scene_stars: "Stars".into(),
```

In the Italian constructor, at the same two places:

```rust
            theme_bg_scene: "Scena".into(),
```

```rust
            intensity: "Intensità".into(),
            scene_rays: "Raggi di luce".into(),
            scene_bokeh: "Bokeh".into(),
            scene_silk: "Seta".into(),
            scene_aurora: "Aurora".into(),
            scene_mist: "Nebbia".into(),
            scene_water: "Acqua".into(),
            scene_stars: "Stelle".into(),
```

In the Romanian constructor, at the same two places:

```rust
            theme_bg_scene: "Scenă".into(),
```

```rust
            intensity: "Intensitate".into(),
            scene_rays: "Raze de lumină".into(),
            scene_bokeh: "Bokeh".into(),
            scene_silk: "Mătase".into(),
            scene_aurora: "Auroră".into(),
            scene_mist: "Ceață".into(),
            scene_water: "Apă".into(),
            scene_stars: "Stele".into(),
```

- [ ] **Step 5: Run the core tests to verify they pass**

Run: `cargo test -p sda-core`
Expected: PASS. `sda-app` does not compile yet, that is the next steps.

- [ ] **Step 6: Write the failing app tests**

In `crates/sda-app/tests/themes_test.rs` change the theme import to:

```rust
use sda_core::theme::{Background, Prop, Rgba, SceneKind, Theme, TransitionKind};
```

Append:

```rust
#[test]
fn scene_edits_change_the_draft() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    // The Default theme is solid black, so the Silk starts on black.
    assert!(matches!(
        app.themes.draft.background,
        Background::Scene {
            kind: SceneKind::Silk,
            colors: [Rgba::BLACK, ..],
            ..
        }
    ));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneColor(1, Rgba::new(1, 2, 3, 255))),
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneKind(SceneKind::Rays)),
    );
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgSceneSpeed(0.5)));
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgSceneIntensity(0.25)));
    match &app.themes.draft.background {
        Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } => {
            assert_eq!(*kind, SceneKind::Rays);
            // A new scene type keeps the colors.
            assert_eq!(colors[1], Rgba::new(1, 2, 3, 255));
            assert_eq!(*speed, 0.5);
            assert_eq!(*intensity, 0.25);
        }
        other => panic!("expected a scene, got {other:?}"),
    }
    assert_eq!(app.themes.preview.theme, app.themes.draft);
}

#[test]
fn a_hex_edit_reaches_a_scene_slot() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    send(
        &mut app,
        ThemesMsg::Hex(ColorField::BgScene(2), "#010203".into()),
    );
    assert!(matches!(
        &app.themes.draft.background,
        Background::Scene { colors, .. } if colors[2] == Rgba::new(1, 2, 3, 255)
    ));
}

#[test]
fn the_scene_form_builds_for_every_kind() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    let intensity = app.core.strings.intensity.clone();
    for kind in SceneKind::all() {
        send(&mut app, ThemesMsg::Draft(DraftEdit::BgSceneKind(kind)));
        let mut ui = tall(&app);
        assert!(ui.find(&*intensity).is_ok(), "{kind:?}");
    }
}

#[test]
fn a_saved_scene_theme_loads_back_equal() {
    let dir = tempfile::tempdir().unwrap();
    let themes_dir = dir.path().join("themes");
    let mut app = App::for_test_with_dirs(themes_dir.clone());
    let _ = app.update(Msg::Tab(Tab::Themes));
    send(&mut app, ThemesMsg::New);
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("Lights".into())));
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneKind(SceneKind::Bokeh)),
    );
    send(&mut app, ThemesMsg::Save);
    let text = std::fs::read_to_string(themes_dir.join("Lights.json")).unwrap();
    let saved = Theme::from_json(&text).unwrap();
    assert_eq!(saved.background, app.themes.draft.background);
    assert!(matches!(
        saved.background,
        Background::Scene {
            kind: SceneKind::Bokeh,
            ..
        }
    ));
}
```

- [ ] **Step 7: Add the messages**

In `crates/sda-app/src/msg/themes.rs` change the theme import to:

```rust
use sda_core::theme::{Easing, Font, HAlign, Rgba, SceneKind, TransitionKind, VAlign};
```

Add `Scene,` to `enum BgKind` after `Video`.

Add to `enum ColorField` after `BgParticleColor`:

```rust
    /// One color slot of a scene background.
    BgScene(usize),
```

Add to the match in `ColorField::edit`:

```rust
            ColorField::BgScene(i) => DraftEdit::BgSceneColor(i, c),
```

Add to `enum DraftEdit` after `BgParticleSpeed(f32),`:

```rust
    BgSceneKind(SceneKind),
    BgSceneColor(usize, Rgba),
    BgSceneSpeed(f32),
    BgSceneIntensity(f32),
```

- [ ] **Step 8: Apply the edits in the state**

In `crates/sda-app/src/state/themes.rs` add `SceneKind` to the `sda_core::theme` import.

In `base_color` add:

```rust
        Background::Scene { colors, .. } => colors[0],
```

In `background_of_kind` add after the `BgKind::Video` arm:

```rust
        // A calm Silk on the old base color. The other three slots are the
        // navy, teal and violet of the Covenant theme.
        BgKind::Scene => Background::Scene {
            kind: SceneKind::Silk,
            colors: [
                base,
                Rgba::new(0x0E, 0x4B, 0x5A, 255),
                Rgba::new(0x3A, 0x2E, 0x7A, 255),
                Rgba::new(0x07, 0x10, 0x22, 255),
            ],
            speed: 1.0,
            intensity: 0.7,
        },
```

In `bg_kind` add:

```rust
        Background::Scene { .. } => BgKind::Scene,
```

In `apply`, add after the `DraftEdit::BgParticleSpeed` arm:

```rust
        DraftEdit::BgSceneKind(k) => {
            if let Background::Scene { kind, .. } = &mut d.background {
                *kind = k;
                st.hex_edit = None;
            }
        }
        DraftEdit::BgSceneColor(i, c) => {
            if let Background::Scene { colors, .. } = &mut d.background
                && let Some(slot) = colors.get_mut(i)
            {
                *slot = c;
            }
        }
        DraftEdit::BgSceneSpeed(v) => {
            if let Background::Scene { speed, .. } = &mut d.background {
                *speed = v;
            }
        }
        DraftEdit::BgSceneIntensity(v) => {
            if let Background::Scene { intensity, .. } = &mut d.background {
                *intensity = v;
            }
        }
```

- [ ] **Step 9: Map the variant in the three scene builders**

Add this arm to the `match` on the theme background in each of these three functions: `background` in `crates/sda-app/src/state/present.rs`, `LiveState::background` in `crates/sda-app/src/state/live.rs`, and `background_state` in `crates/sda-app/src/view/themes.rs`. Put it after the `Particles` arm.

```rust
            Background::Scene {
                kind,
                colors,
                speed,
                intensity,
            } => BackgroundState::Scene {
                kind: *kind,
                colors: *colors,
                speed: *speed,
                intensity: *intensity,
            },
```

In `swatch_color` in `crates/sda-app/src/view/themes.rs` add:

```rust
        Background::Scene { colors, .. } => to_color(colors[0]),
```

- [ ] **Step 10: Add the Scene form**

In `crates/sda-app/src/view/theme_form.rs` add `SceneKind` to the `sda_core::theme` import.

In `bg_kind_label` add:

```rust
        BgKind::Scene => &s.theme_bg_scene,
```

Add below `bg_kind_label`:

```rust
fn scene_label(s: &Strings, kind: SceneKind) -> &str {
    match kind {
        SceneKind::Rays => &s.scene_rays,
        SceneKind::Bokeh => &s.scene_bokeh,
        SceneKind::Silk => &s.scene_silk,
        SceneKind::Aurora => &s.scene_aurora,
        SceneKind::Mist => &s.scene_mist,
        SceneKind::Water => &s.scene_water,
        SceneKind::Stars => &s.scene_stars,
    }
}
```

In `background_section` the kind list gains `BgKind::Scene` after `BgKind::Particles`:

```rust
    let kinds: Vec<Choice<BgKind>> = [
        BgKind::Solid,
        BgKind::Gradient,
        BgKind::Particles,
        BgKind::Scene,
        BgKind::Image,
        BgKind::Video,
    ]
```

Add this arm to `match &d.background` after the `Particles` arm:

```rust
        Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } => {
            let scenes: Vec<Choice<SceneKind>> = SceneKind::all()
                .into_iter()
                .map(|k| choice(k, scene_label(s, k)))
                .collect();
            let scene = pick_list(
                scenes,
                Some(choice(*kind, scene_label(s, *kind))),
                |k| edit(DraftEdit::BgSceneKind(k.value)),
            )
            .style(ui_theme::picker)
            .text_size(13)
            .padding([4, 8]);
            rows.push(field(&s.theme_bg_scene, scene));
            // Two color fields per row. Four in one row overflow the form
            // column.
            let used = &colors[..kind.color_count()];
            for (r, pair) in used.chunks(2).enumerate() {
                let mut fields = Row::new()
                    .spacing(ui_theme::SPACING)
                    .align_y(Alignment::Center);
                for (i, c) in pair.iter().enumerate() {
                    fields = fields.push(color_field(app, ColorField::BgScene(r * 2 + i), *c));
                }
                let title = if r == 0 {
                    s.theme_bg_color_label.as_str()
                } else {
                    ""
                };
                rows.push(field(title, fields));
            }
            rows.push(field(
                &s.speed,
                slide(
                    0.0..=2.0,
                    0.05,
                    *speed,
                    format!("{speed:.2} x"),
                    DraftEdit::BgSceneSpeed,
                ),
            ));
            rows.push(field(
                &s.intensity,
                slide(
                    0.0..=1.0,
                    0.05,
                    *intensity,
                    format!("{:.0} %", intensity * 100.0),
                    DraftEdit::BgSceneIntensity,
                ),
            ));
        }
```

- [ ] **Step 11: Build and fix any match the compiler still reports**

Run: `cargo build -p sda-app`
Expected: success. If the compiler reports a non exhaustive `match` on `Background` or `BgKind` that this task did not list, add the arm that treats `Scene` like the nearest shader kind in that match, which is `Particles`.

- [ ] **Step 12: Run the tests to verify they pass**

Run: `cargo test -p sda-core`
Expected: PASS.

Run: `cargo test -p sda-app --test themes_test`
Expected: PASS, including the four new tests.

Run: `cargo test --workspace`
Expected: PASS.

- [ ] **Step 13: Lint and commit**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

```bash
git add crates/sda-core/src/theme.rs crates/sda-core/tests/theme_test.rs \
  crates/sda-app/src/msg/themes.rs crates/sda-app/src/state/present.rs \
  crates/sda-app/src/state/live.rs crates/sda-app/src/view/themes.rs \
  crates/sda-app/src/view/theme_form.rs crates/sda-app/tests/themes_test.rs
git add crates/sda-core/src/i18n.rs crates/sda-core/tests/i18n_test.rs \
  crates/sda-app/src/state/themes.rs
git commit -m "feat: Scene backgrounds in themes and in the theme editor"
```

The last three files carried unrelated work in flight on 2026-11-28. Run `git diff` on them first. If they hold hunks that are not from this task, stop and ask the owner how to commit.

---

### Task 8: The ten themes

**Files:**
- Modify: `crates/sda-core/src/theme/bundled.rs`
- Test: `crates/sda-core/tests/theme_store_test.rs`
- Test: `crates/sda-render/tests/scene_test.rs`

**Interfaces:**
- Consumes: `Background::Scene` from Task 7, the five `BundledFont` variants from Task 6, `BackgroundState::Scene` and the test helper `scene(kind, speed, intensity, now) -> Scene` from Task 2.
- Produces: `bundled::all` returns twenty four themes. The new names are `Glory`, `Nave`, `Vespers`, `Advent`, `Grace`, `Covenant`, `Northern Lights`, `Still Waters`, `Morning Mist`, `Firmament`.

- [ ] **Step 1: Write the failing store tests**

In `crates/sda-core/tests/theme_store_test.rs`, in `bundled_seed_writes_the_suite_once_and_keeps_user_edits`, change the comment and the count:

```rust
    // Default plus the twenty four bundled ones.
    assert_eq!(
        listed.len(),
        25,
```

Append:

```rust
#[test]
fn bundled_names_are_unique_and_ten_are_scenes() {
    let all = bundled::all(std::path::Path::new("/photos"));
    assert_eq!(all.len(), 24);
    let names: std::collections::HashSet<&str> = all.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names.len(), 24);
    let scenes = all
        .iter()
        .filter(|t| matches!(t.background, Background::Scene { .. }))
        .count();
    assert_eq!(scenes, 10);
}

#[test]
fn seeding_an_older_dir_adds_new_themes_and_keeps_a_user_theme() {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themes");
    std::fs::create_dir_all(&themes).unwrap();
    // A dir seeded by version 2 that also holds a user theme named Glory.
    std::fs::write(themes.join(".bundled"), "2").unwrap();
    let mine = Theme {
        name: "Glory".into(),
        footer: false,
        ..Theme::default()
    };
    store::save_theme(&themes, &mine).unwrap();
    bundled::seed(&themes);
    assert_eq!(store::load_theme(&themes, "Glory").unwrap(), mine);
    assert!(matches!(
        store::load_theme(&themes, "Nave").unwrap().background,
        Background::Scene { .. }
    ));
    assert_eq!(
        std::fs::read_to_string(themes.join(".bundled")).unwrap(),
        "3"
    );
}
```

- [ ] **Step 2: Write the failing contrast test**

In `crates/sda-render/tests/scene_test.rs` change the theme import to:

```rust
use sda_core::theme::{Background, Prop, Rgba, SceneKind, Transition, bundled};
```

Append:

```rust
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
            let mut l: Vec<f32> = img
                .pixels()
                .map(|p| luminance(p[0], p[1], p[2]))
                .collect();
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
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p sda-core --test theme_store_test`
Expected: FAIL, 15 themes listed where 25 are expected.

Run: `cargo test -p sda-render --test scene_test bundled_scene`
Expected: FAIL with `left: 0, right: 10`.

- [ ] **Step 4: Add the themes**

In `crates/sda-core/src/theme/bundled.rs`:

Change the import to:

```rust
use super::{
    Background, BundledFont, Direction, Easing, Font, HAlign, Prop, Rgba, SceneKind, Shadow,
    TextSize, TextStyle, Theme, Transition, TransitionKind, VAlign, VerseLayout,
};
```

Change the version:

```rust
const VERSION: &str = "3";
```

In `all`, add after `glass(photos),`:

```rust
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
```

Append at the end of the file:

```rust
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
        scene(SceneKind::Rays, &[0x1A1206, 0xF2C879], 1.0, 0.6),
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
        reference_in(BundledFont::Cinzel, 0x8A6A3A),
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
            1.0,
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
        scene(SceneKind::Aurora, &[0x05080F, 0x3DDBB4, 0xB45CD6], 0.8, 0.6),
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
        reference_in(BundledFont::Cinzel, 0xA9DDE6),
        scene(SceneKind::Water, &[0x04252B, 0x8FE3E8], 0.7, 0.4),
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
```

- [ ] **Step 5: Run the core tests to verify they pass**

Run: `cargo test -p sda-core`
Expected: PASS.

- [ ] **Step 6: Run the contrast test and tune**

Run: `cargo test -p sda-render --test scene_test bundled_scene`
Expected: PASS, or a message like `Glory at 7 s: contrast 3.90`.

For each theme that fails, lower its `intensity` in `bundled.rs` by 0.05 and run again until it passes. Do not touch the 4.5 bar, the percentile or the text color. If a theme needs an intensity under 0.25 to pass, the scene shader is too bright in its text area. Stop and report which scene and the ratios seen.

Write every changed intensity into the first theme table of `docs/superpowers/specs/2026-11-28-theme-pack-design.md` so the spec matches the code.

- [ ] **Step 7: Run everything**

Run: `cargo test --workspace`
Expected: PASS.

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

- [ ] **Step 8: Commit**

```bash
git add crates/sda-core/src/theme/bundled.rs crates/sda-core/tests/theme_store_test.rs \
  crates/sda-render/tests/scene_test.rs \
  docs/superpowers/specs/2026-11-28-theme-pack-design.md
git commit -m "feat(core): ten bundled themes on shader scenes"
```

---

### Task 9: Look, tune and document

**Files:**
- Modify: any file in `crates/sda-render/shaders/scene/` that needs tuning
- Modify: `crates/sda-render/src/background.rs`, only `time_offset`
- Modify: `crates/sda-core/src/theme/bundled.rs`, only speed and intensity values
- Modify: `CLAUDE.md`
- Modify: `README.md`
- Modify: `CHANGELOG.md`

**Interfaces:**
- Consumes: the contrast test of Task 8 with its `SCENE_FRAMES` switch.
- Produces: nothing other tasks use.

- [ ] **Step 1: Save the frames**

Run: `SCENE_FRAMES=1 cargo test -p sda-render --test scene_test bundled_scene`
Expected: PASS and thirty PNG files in `target/scene-frames`, three per theme, named like `Glory-00.png`, `Glory-07.png`, `Glory-20.png`.

- [ ] **Step 2: Look at every frame**

Open each PNG with the image reading tool. Check each one against this list:

- The middle of the frame, where the text sits, is calmer than the edges.
- No grid shows: no straight cell borders in Bokeh or Stars, no square blocks in Mist or Rays.
- No stripes show in the dark areas. Stripes mean the dither is not applied.
- The `00` frame looks good on its own. Thumbnails show that frame.
- The three frames of a theme differ but keep the same mood.
- The scene reads as what it is named: shafts, discs, cloth, curtains, fog, caustics, stars.

- [ ] **Step 3: Tune what fails the list**

Allowed changes:

- A constant inside one scene file, such as a scale, a falloff or a layer weight.
- A value in `time_offset` when a `00` frame is weak. Pick a time whose frame is good.
- A `speed` or an `intensity` of a theme in `bundled.rs`. Mirror it in the spec table.

Not allowed: a new uniform, a texture, more than twelve noise samples per pixel, a change to a test.

After every change run:

`cargo test -p sda-render --test scene_test`
Expected: PASS for all five tests.

- [ ] **Step 4: Watch the motion in the app**

Run: `cargo run -p sda-app`

On the Themes tab select each of the ten themes and watch the preview for twenty seconds. A theme that is already on disk from an older run is not seeded again, so delete the ten JSON files in the themes dir first if a tuned value does not show. Check:

- Motion is slow. Nothing pulls the eye from the text.
- Nothing pops or jumps. A jump at a fixed interval means a hashed cell changes at once and needs a fade.
- Switching the Hymn and Bible samples shows the reference line in the font the theme names.
- The Scene form shows the right number of color fields for each scene type and every control changes the preview.

This step needs a person at the screen. If you are an agent without a display, stop here and hand the list to the owner.

- [ ] **Step 5: Update `CLAUDE.md`**

In the `sda-render` bullet of the Architecture section, add after the sentence that ends `drops scenes not prepared for two frames.`:

```
  Scene backgrounds are one pipeline. `shaders/scene/common.wgsl`, one file
  per scene and `main.wgsl` are joined into one shader and the `kind` field
  of the uniform picks the scene.
```

In the Conventions bullet about themes, replace the sentence that lists the backgrounds with:

```
Backgrounds are `Solid`, `Gradient`,
  `Particles`, `Scene`, `Image`, or `Video`. A `Scene` is one of seven
  shader scenes in `SceneKind`: Rays, Bokeh, Silk, Aurora, Mist, Water,
  Stars. It has four color slots, a speed and an intensity.
```

Replace the two sentences about fonts with:

```
Fonts are Inter, Noto Serif, Lora,
  Roboto Slab, Playfair Display, Literata, Jost, Nunito Sans, and Cinzel.
  Roboto Slab is Apache 2.0 and the others are OFL. Literata, Jost and
  Nunito Sans ship a SemiBold as their bold face.
```

Replace `holds the fourteen shipped themes` with `holds the twenty four shipped themes`.

In the Tests section add after the paragraph about `golden_test.rs`:

```
- `crates/sda-render/tests/scene_test.rs` checks properties of each scene,
  not pixels, because sine and noise differ per GPU. It also holds every
  bundled scene theme to a 4.5 to 1 text contrast. `SCENE_FRAMES=1` saves
  the frames to `target/scene-frames`. `fonts_test.rs` checks that a bold
  request finds the heavy face of each new family and that Romanian
  letters do not fall back.
```

- [ ] **Step 6: Update `README.md` and `CHANGELOG.md`**

In `README.md` find the sentence that starts `Inter, Noto Serif, and Lora use the SIL Open Font License.` Replace its list of OFL families with `Inter, Noto Serif, Lora, Playfair Display, Literata, Jost, Nunito Sans, and Cinzel`. Keep the rest of the sentence. Add one sentence after the paragraph: `The Silk and Water scenes follow math from Paper Shaders, Apache 2.0.`

In `CHANGELOG.md` add under `## Unreleased`, above `### App`:

```markdown
### Themes

- New Scene backgrounds, drawn live: Light rays, Bokeh, Silk, Aurora, Mist, Water and Stars. Each has its own colors, speed and intensity in the theme editor.
- Ten new themes use them: Glory, Nave, Vespers, Advent, Grace, Covenant, Northern Lights, Still Waters, Morning Mist and Firmament.
- Five new fonts: Playfair Display, Literata, Jost, Nunito Sans and Cinzel.
```

- [ ] **Step 7: Final check**

Run: `cargo test --workspace`
Expected: PASS.

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: clean.

Run: `cargo build --release -p sda-app && ls -la target/release/lumen`
Expected: success. The binary grows by about 1.7 MB from the fonts.

- [ ] **Step 8: Commit**

```bash
git add crates/sda-render/shaders/scene crates/sda-render/src/background.rs \
  crates/sda-core/src/theme/bundled.rs CLAUDE.md README.md CHANGELOG.md \
  docs/superpowers/specs/2026-11-28-theme-pack-design.md
git commit -m "docs: scenes, new fonts and the ten themes"
```

## Left for the owner

- Watch each theme on a real projector for banding and for motion that distracts.
- Check that Mist holds 60 frames per second at 1080p on the oldest laptop in use. If it does not, lower the octave count in `fbm` from three to two.
- Phase 2, the nature video pack, has its own spec to write.
