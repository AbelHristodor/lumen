# Theme pack: scenes, fonts and ten themes

Status: design approved 2026-11-28. No plan yet.

## Goal

Ship a theme pack that shows what Lumen can do. The pack has animated light
and nature and abstract backgrounds, matched fonts, and settings that differ
per theme. Everything ships inside the binary. Nothing is downloaded.

This is Phase 1. Phase 2 is a nature video pack and gets its own spec.

## What exists

- `Background` in `sda-core/src/theme.rs` is `Solid`, `Gradient`,
  `Particles`, `Image` or `Video`.
- Each shader background is one fullscreen pass with one uniform block. See
  `UniformPass` in `sda-render/src/background.rs`.
- `Renderer::prepare` maps `BackgroundState` to a `BgPass`. `render` draws
  it.
- Scenes are drawn into viewports. The Present thumbnails pass `now_secs` 0.
  The live output and the Themes preview pass a running clock.
- `LiveState::animating` asks `Background::is_animated` whether the frame
  clock must run.
- `BundledFont` has Inter, Noto Serif, Lora and Roboto Slab. Each has a
  Regular and a Bold file in `sda-render/fonts`. Text asks cosmic-text for
  `Weight::BOLD` or `Weight::NORMAL`.
- `theme::bundled` seeds fourteen themes once per `VERSION`. It never
  overwrites a file.
- The gradient shader has no dither. Dark gradients can band on projectors.

## Research summary

- Worship backgrounds are slow and dark or muted. Warm gold or deep blue.
  Bokeh and soft light over gradients.
- Lyrics read best in SemiBold or Bold with a tall x height. Serif suits
  scripture.
- Stock video sites forbid redistribution of raw files. Only CC0 and public
  domain footage is safe. That is why Phase 1 uses shaders.
- Paper Shaders is Apache 2.0. Inigo Quilez snippets are MIT. Shadertoy code
  is non commercial by default and is not copied.

## Decisions

Settled with the owner on 2026-11-28.

1. Shaders first. Video pack later.
2. One new background kind named Scene with seven scene types.
3. Five new bundled fonts.
4. Ten new bundled themes. The fourteen old ones stay.
5. No new text settings. No overlay on photos.

## Design

### Core: the Scene background

```rust
pub enum SceneKind { Rays, Bokeh, Silk, Aurora, Mist, Water, Stars }

Background::Scene {
    kind: SceneKind,
    colors: [Rgba; 4],
    speed: f32,
    intensity: f32,
}
```

- `colors[0]` is always the base. A scene reads only the slots it needs.
- `SceneKind::color_count` says how many slots a scene uses.
- `speed` runs from 0 to 2. 1 is the designed slow pace. 0 is a still.
- `intensity` runs from 0 to 1. It scales the light over the base.
- `is_animated` is true when `speed` is above 0.
- `kind_label` returns "Scene".
- `Hash` covers every field.
- Old app versions skip a theme file with a Scene. That is the existing
  corrupt file path and needs no work.

| Scene | Slots | Roles |
|---|---|---|
| Rays | 2 | base, light |
| Bokeh | 3 | base, first light, second light |
| Silk | 4 | four blended colors |
| Aurora | 3 | sky, low curtain, high curtain |
| Mist | 3 | base, fog, warm glow |
| Water | 2 | deep, light |
| Stars | 3 | sky, star, second star tint |

### Render: one pipeline, seven scene functions

- `BackgroundState::Scene` mirrors the core variant.
- `ScenePipeline` in `background.rs` holds one `UniformPass`. The scene
  type is the `kind` field of the uniform and the shader switches on it.
- `Prepared` gets one `scene` slot and `BgPass::Scene`.

```rust
struct SceneUniform {
    colors: [[f32; 4]; 4],
    viewport: [f32; 2],
    time: f32,
    intensity: f32,
    opacity: f32,
    kind: u32,
    _pad: [f32; 2],
}
```

- `time` is `speed * now_secs` plus a fixed offset per scene. The offset
  makes `now_secs` 0 a good looking frame because thumbnails use it.
- Shaders live in `sda-render/shaders/scene/`. `common.wgsl` holds the
  vertex stage, `to_target`, a hash, value noise, fbm and the dither. Each
  scene file holds one function. `main.wgsl` holds `fs_main` with the
  switch. The source is one `concat!` of the files.
- Shaders read `uv` from the vertex stage and the aspect from `viewport`.
  They never read the target size.

| Scene | Technique | Reference |
|---|---|---|
| Rays | Two layers of polar value noise from a point above the top edge | Paper god rays |
| Bokeh | Five grid layers with at most one hashed soft disc per cell | iq cell loop |
| Silk | Two sine warps of uv then inverse distance blend of four moving points | Paper mesh gradient |
| Aurora | Two curtains above a sine plus fbm line with broad folds and fine strands | own code |
| Mist | Three octave fbm with one warp level | iq fbm and warp articles |
| Water | Six rotated sine steps, light where their sum crosses zero | Paper water |
| Stars | One star per hashed cell with a sine twinkle | iq cell loop |

Rules for every scene:

- One pass. No textures.
- At most twelve noise samples per pixel.
- The dither adds triangular noise of one step of 255 in encoded sRGB before
  `to_target`.
- Opacity multiplies the encoded color like every other pass.
- The brightest area stays under the cap that the contrast test checks.

Licenses:

- Ported Paper Shaders math carries a header comment naming the source. The
  Paper `LICENSE` and `NOTICE` go in `sda-render/shaders/scene/`.
- The iq articles are named in header comments as technique references.
  No iq code is copied.

### App: editor and strings

- `BgKind::Scene` joins the kind pick list.
- The Scene form has a scene pick list, one color field per used slot, a
  speed slider from 0 to 2 and an intensity slider from 0 to 1.
- `ColorField::BgScene(usize)` names a slot.
- `DraftEdit` gets `BgSceneKind`, `BgSceneSpeed` and `BgSceneIntensity`.
- Switching to Scene from another kind makes a Silk with the old base color
  in slot 0.
- Switching the scene type keeps the colors.
- `present::background` and the live scene builder map the new variant.
- New strings in En, It and Ro: `theme_bg_scene`, `intensity`, and one name
  per scene.

### Fonts

Five families. All OFL 1.1. All have real comma below ș and ț.

| Family | Files | Source repo |
|---|---|---|
| Playfair Display | Regular, Bold | aaronbell/Playfair-Display |
| Literata | Regular, SemiBold | googlefonts/literata |
| Jost | 400 Book, 600 Semi | indestructible-type/Jost |
| Nunito Sans | Regular, SemiBold | googlefonts/NunitoSans |
| Cinzel | Regular, Bold | NDISCOVER/Cinzel |

- Files go in `sda-render/fonts` with one OFL text per family.
- `BundledFont` gets five variants. `all` returns nine.
- `fonts()` lists the ten new files.
- A SemiBold file answers a bold request because it is the heaviest face of
  its family. A test proves it.
- About 1.7 MB is added to the binary.

### The ten themes

All use auto size and centered text unless the table says otherwise. Bold is
on for every text style. Reference text is regular weight.

| Theme | Scene | Colors | Speed | Intensity |
|---|---|---|---|---|
| Glory | Rays | `1A1206` `F2C879` | 1.0 | 0.5 |
| Nave | Rays | `0A1224` `BFD4FF` | 0.8 | 0.5 |
| Vespers | Bokeh | `1B0F1F` `FFB870` `E88BA0` | 0.7 | 0.5 |
| Advent | Bokeh | `070B1A` `C9D6FF` `8FA8FF` | 0.6 | 0.45 |
| Grace | Silk | `F6EFE4` `E9C9B8` `D9B56A` `FBF7F0` | 0.8 | 0.6 |
| Covenant | Silk | `0B1437` `0E4B5A` `3A2E7A` `071022` | 0.6 | 0.7 |
| Northern Lights | Aurora | `05080F` `3DDBB4` `B45CD6` | 0.8 | 0.45 |
| Still Waters | Water | `04252B` `8FE3E8` | 0.7 | 0.35 |
| Morning Mist | Mist | `1C2530` `C9D3DC` `E8C9A8` | 0.6 | 0.5 |
| Firmament | Stars | `060A1E` `FFFFFF` `F2D9A0` | 0.5 | 0.7 |

| Theme | Text | Reference | Transition | Extra |
|---|---|---|---|---|
| Glory | Playfair `FFF4DC` shadow | Cinzel `D9B56A` | Blur 700 ease out | |
| Nave | Literata `FFFFFF` shadow | Cinzel `AFC3EE` | Fade 500 | |
| Vespers | Literata `FFF1E0` shadow | Literata `E0B48A` | Fade 700 | |
| Advent | Jost `FFFFFF` | Jost `B8C4EE` | Scale 500 ease out | |
| Grace | Playfair `2A2320` | Cinzel `8A6A3A` | Fade 400 | Light theme for bright rooms |
| Covenant | Jost `F2F4F8` shadow left aligned | Jost `A9B8DD` top right | Slide up 450 ease out | |
| Northern Lights | Nunito Sans `FFFFFF` shadow | Nunito Sans `BFEFE3` | Fade 600 | Line spacing 1.35 |
| Still Waters | Nunito Sans `FFFFFF` shadow | Cinzel `A9DDE6` | Fade 500 | Verse numbers off |
| Morning Mist | Literata `F4F1EA` shadow | Literata `C9D3DC` | Blur 700 ease out | |
| Firmament | Jost `FFFFFF` | Cinzel `F2D9A0` | Fade 800 | |

- `bundled::VERSION` goes to "3". A dir seeded by version 2 gets only the
  ten new files on the next start, so a bundled theme the user deleted
  stays deleted. Existing files are untouched.
- A user theme with one of the ten names wins. The bundled one is skipped.

## Tests

Core:

- JSON round trip covers `Scene` with every `SceneKind`.
- `is_animated` is false at speed 0 and true above it.
- `cache_key` changes with kind, a color, speed and intensity.
- `bundled::all` returns twenty four themes with unique names.
- Seeding over a version 2 dir adds only the ten new files.

Render. All skip without a GPU.

- Per scene: the frame is not one flat color.
- Per scene: the frame at 5 seconds differs from the frame at 0.
- Per scene: speed 0 gives the same frame at 0 and at 5 seconds.
- Per scene: intensity 0 gives the base color within the dither step.
- Per bundled Scene theme at 0, 7 and 20 seconds: the contrast between the
  text color and the 99th percentile background pixel is at least 4.5. Grace
  uses the 1st percentile because its text is dark.
- A bold request in each new family resolves to its heaviest face. A
  regular request resolves to weight 400.
- Every glyph of a Romanian sample comes from the family itself.

No pixel goldens for scenes. Sine and noise differ across GPUs by more than
the golden tolerance.

App:

- Picking Scene in the kind list makes a Silk draft.
- Picking a scene type keeps the colors.
- The form shows as many color fields as `color_count` says.
- A saved Scene theme loads back equal.

Manual:

- Watch each theme on a real projector for banding and for motion that pulls
  the eye from the text.
- Check the frame time of Mist at 1080p on the oldest laptop at hand.

## Risks

- Mist is the costliest scene. If it drops frames on old Intel graphics the
  fix is a lower octave count. A half resolution pass is the last resort and
  is not built now.
- Shader output differs a little per GPU. The tests check properties for
  that reason.

## Out of scope

- The nature video pack. The shortlist from Wikimedia Commons, all CC0 or
  public domain and none watched yet:
  - Golden hour rays break through mist on Diana Creek
  - Okanagan Wila wafting on branches in freezing fog
  - Snow falls on evergreens protected by a rocky outcrop
  - Timelapse of Clouds over Bellevue Canyon
  - Candles+camera dolly
  - Aurora Borealis from Space 4K by NASA
- Dither for the old gradient shader.
- Letter spacing, all caps and a text scrim.
- A light overlay on top of photo backgrounds.
- A color extraction tool for photos.
