//! GPU renderer for projected slides. The GUI builds a `Scene` and this crate
//! draws it with wgpu. No UI toolkit types appear here so the same renderer
//! serves the Iced window and the headless tests.
//!
//! One `Renderer` draws many scenes per frame. Each scene is prepared under a
//! caller chosen key and rendered into its own viewport of a target that
//! already holds the rest of the frame.

pub mod background;
pub mod composite;
pub mod fonts;
pub mod headless;
pub mod layer;
pub mod scene;
pub mod text;
pub mod video;

pub use fonts::fonts;
pub use scene::{BackgroundState, Layer, Scene, Viewport};
pub use video::{FrameSource, hide_console, log_stderr, spawn_decoder};

use background::{GradientPipeline, ParticlesPipeline, ScenePipeline, SolidPipeline};
use layer::{LayerParams, LayerPipeline, SLOTS};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use text::TextRaster;

/// How many uploaded layer textures stay resident. The Present tab shows
/// the preview, 12 thumbnails, the theme picker, and the live strip at once,
/// so the cap must hold more than one scene's worth of layers.
const LAYER_CACHE_CAP: usize = 48;

/// How many window draws a scene outlives without being prepared again.
/// Iced shares one renderer across windows and trims once per window draw.
/// The operator window and several projectors must all draw in that span.
const KEEP_GENERATIONS: u64 = 8;

/// Shader override that tells a pipeline whether the target format is sRGB.
/// Shaders convert encoded color to linear only when it is.
pub(crate) fn srgb_constant(format: wgpu::TextureFormat) -> [(&'static str, f64); 1] {
    [("srgb_target", if format.is_srgb() { 1.0 } else { 0.0 })]
}

/// One uniform buffer with its bind group. Every prepared scene owns its own
/// slots so writes for one scene never clobber another in the same frame.
pub struct UniformSlot {
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) group: wgpu::BindGroup,
}

impl UniformSlot {
    pub(crate) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size: u64,
        label: &str,
    ) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        UniformSlot { buffer, group }
    }
}

/// One cached texture. `source` keeps the layer's `Arc` alive so its address
/// cannot be freed and handed to a new slide while this entry exists. That
/// makes the pointer based cache key safe.
struct Cached {
    group: wgpu::BindGroup,
    #[allow(dead_code)]
    source: Layer,
}

/// Which background passes run under the layers this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BgPass {
    /// Nothing under the image or video quad.
    None,
    Solid,
    Gradient,
    /// Solid base then the particle quads.
    Particles,
    /// One fullscreen scene shader.
    Scene,
}

/// Everything `render` needs for one scene key.
struct Prepared {
    /// Generation of the last `prepare` for this key.
    generation: u64,
    bg: BgPass,
    solid: UniformSlot,
    gradient: UniformSlot,
    particles: UniformSlot,
    particle_count: u32,
    scene: UniformSlot,
    layers: [UniformSlot; SLOTS],
    /// Draw list as layer slot index and texture cache key.
    draws: Vec<(usize, u64)>,
    /// Cache key of the video frame this scene drew last. Replaced frames
    /// are evicted at `trim`, not here, because another scene prepared this
    /// frame may still draw the old one.
    video_key: Option<u64>,
}

/// Owns every pipeline. Create once per device and reuse across frames.
pub struct Renderer {
    solid: SolidPipeline,
    gradient: GradientPipeline,
    particles: ParticlesPipeline,
    scene: ScenePipeline,
    layer: LayerPipeline,
    text: TextRaster,
    cache: HashMap<u64, Cached>,
    lru: VecDeque<u64>,
    scenes: HashMap<u64, Prepared>,
    /// Bumped once per `trim`, which Iced calls at the end of every frame.
    generation: u64,
    /// Video frame textures to evict at `trim`.
    stale: Vec<u64>,
}

impl Renderer {
    /// `format` is the format of the texture views later passed to `render`.
    pub fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Renderer {
            solid: SolidPipeline::new(device, format),
            gradient: GradientPipeline::new(device, format),
            particles: ParticlesPipeline::new(device, format),
            scene: ScenePipeline::new(device, format),
            layer: LayerPipeline::new(device, format),
            text: TextRaster::new(),
            cache: HashMap::new(),
            lru: VecDeque::new(),
            scenes: HashMap::new(),
            generation: 0,
            stale: Vec::new(),
        }
    }

    fn new_prepared(&self, device: &wgpu::Device) -> Prepared {
        Prepared {
            generation: self.generation,
            bg: BgPass::Solid,
            solid: self.solid.slot(device),
            gradient: self.gradient.slot(device),
            particles: self.particles.slot(device),
            particle_count: 0,
            scene: self.scene.slot(device),
            layers: self.layer.slots(device),
            draws: Vec::new(),
            video_key: None,
        }
    }

    /// Upload per frame data for the scene under `key`. Call once per scene
    /// before `render`. Keys are chosen by the caller and must differ for
    /// scenes drawn in the same frame.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: u64, scene: &Scene) {
        // Take the entry out so the helpers can borrow `self` and it at once.
        let mut p = self
            .scenes
            .remove(&key)
            .unwrap_or_else(|| self.new_prepared(device));
        p.generation = self.generation;
        p.draws.clear();
        let opacity = scene.background_opacity.clamp(0.0, 1.0);
        // A key that stops showing video no longer pins its last frame.
        let shows_video = matches!(scene.background, BackgroundState::Video(_))
            || matches!(scene.current, Some(Layer::Video(_)));
        if !shows_video && let Some(old) = p.video_key.take() {
            self.stale.push(old);
        }
        p.bg = match &scene.background {
            BackgroundState::Solid(c) => {
                self.solid.prepare(queue, &p.solid, *c, opacity);
                BgPass::Solid
            }
            BackgroundState::Gradient {
                stops,
                angle,
                drift,
            } => {
                self.gradient.prepare(
                    queue,
                    &p.gradient,
                    stops,
                    *angle,
                    drift * scene.now_secs,
                    opacity,
                );
                BgPass::Gradient
            }
            BackgroundState::Particles {
                base,
                color,
                count,
                speed,
            } => {
                self.solid.prepare(queue, &p.solid, *base, opacity);
                self.particles.prepare(
                    queue,
                    &p.particles,
                    *color,
                    *speed,
                    scene.now_secs,
                    scene.size,
                    opacity,
                );
                p.particle_count = *count;
                BgPass::Particles
            }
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
            BackgroundState::Image(img) => {
                self.background_image(device, queue, &mut p, img.clone(), opacity, scene.size);
                BgPass::None
            }
            BackgroundState::Video(src) => match src.latest() {
                Some(frame) => {
                    let key =
                        self.background_image(device, queue, &mut p, frame, opacity, scene.size);
                    if let Some(old) = p.video_key.replace(key)
                        && old != key
                    {
                        self.stale.push(old);
                    }
                    BgPass::None
                }
                None => {
                    self.solid
                        .prepare(queue, &p.solid, sda_core::theme::Rgba::BLACK, opacity);
                    BgPass::Solid
                }
            },
        };
        if !scene.blank {
            let progress = scene.outgoing.as_ref().map_or(1.0, |(_, p)| *p);
            let (out_params, cur_params) = composite::transition(&scene.transition, progress);
            if let (Some((layer, _)), Some(params)) = (&scene.outgoing, out_params) {
                // A video on its way out shows its last frame. The layer cache
                // cap evicts that frame later, so it does not pin `video_key`.
                let (layer, fit) = match layer {
                    Layer::Video(src) => match src.latest() {
                        Some(frame) => (Some(Layer::Bitmap(frame)), composite::Fit::Contain),
                        None => (None, composite::Fit::Contain),
                    },
                    Layer::Image(img) => {
                        (Some(Layer::Bitmap(img.clone())), composite::Fit::Contain)
                    }
                    other => (Some(other.clone()), composite::Fit::Cover),
                };
                if let Some(layer) = layer {
                    self.queue_draw(
                        device,
                        queue,
                        &mut p,
                        composite::OUTGOING,
                        &layer,
                        params,
                        fit,
                        scene.size,
                    );
                }
            }
            if let Some(layer) = &scene.current {
                match layer {
                    Layer::Video(src) => {
                        if let Some(frame) = src.latest() {
                            let key = self.queue_draw(
                                device,
                                queue,
                                &mut p,
                                composite::CURRENT,
                                &Layer::Bitmap(frame),
                                cur_params,
                                composite::Fit::Contain,
                                scene.size,
                            );
                            if let Some(old) = p.video_key.replace(key)
                                && old != key
                            {
                                self.stale.push(old);
                            }
                        }
                    }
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
                    other => {
                        self.queue_draw(
                            device,
                            queue,
                            &mut p,
                            composite::CURRENT,
                            other,
                            cur_params,
                            composite::Fit::Cover,
                            scene.size,
                        );
                    }
                }
            }
        }
        self.scenes.insert(key, p);
    }

    /// Housekeeping that Iced runs once per window draw. Drops scenes not
    /// prepared in the last `KEEP_GENERATIONS` window draws and evicts
    /// replaced video frames.
    pub fn trim(&mut self) {
        self.generation += 1;
        let keep_from = self.generation.saturating_sub(KEEP_GENERATIONS);
        let stale = &mut self.stale;
        self.scenes.retain(|_, p| {
            let keep = p.generation >= keep_from;
            if !keep {
                stale.extend(p.video_key);
            }
            keep
        });
        for old in self.stale.drain(..) {
            self.cache.remove(&old);
            self.lru.retain(|k| *k != old);
        }
    }

    /// Queue `img` in the background slot at `opacity`, covering the output.
    /// Nothing draws under it. Returns the cache key.
    fn background_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &mut Prepared,
        img: Arc<image::RgbaImage>,
        opacity: f32,
        size: (u32, u32),
    ) -> u64 {
        let mut params = LayerParams::opaque();
        params.alpha = opacity;
        self.queue_draw(
            device,
            queue,
            p,
            composite::BACKGROUND,
            &Layer::Bitmap(img),
            params,
            composite::Fit::Cover,
            size,
        )
    }

    /// Record draw commands for the scene prepared under `key` into `view`.
    /// The scene is mapped onto `viewport`, the full widget rectangle, and
    /// only pixels inside `scissor` are written. The pass loads what the
    /// target already holds, so everything outside the scissor stays as it
    /// was. Inside it the background fills every pixel. A key that was never
    /// prepared, or a scissor outside the target, draws nothing.
    pub fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        key: u64,
        viewport: Viewport,
        scissor: Viewport,
    ) {
        let Some(p) = self.scenes.get(&key) else {
            return;
        };
        let tex = view.texture();
        let Some(sc) = scissor.clamp(tex.width(), tex.height()) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_viewport(
            viewport.x as f32,
            viewport.y as f32,
            viewport.w as f32,
            viewport.h as f32,
            0.0,
            1.0,
        );
        pass.set_scissor_rect(sc.x as u32, sc.y as u32, sc.w, sc.h);
        match p.bg {
            BgPass::None => {}
            BgPass::Solid => self.solid.draw(&mut pass, &p.solid),
            BgPass::Gradient => self.gradient.draw(&mut pass, &p.gradient),
            BgPass::Particles => {
                self.solid.draw(&mut pass, &p.solid);
                self.particles
                    .draw(&mut pass, &p.particles, p.particle_count);
            }
            BgPass::Scene => self.scene.draw(&mut pass, &p.scene),
        }
        for (slot, key) in &p.draws {
            if let Some(c) = self.cache.get(key) {
                self.layer.draw(&mut pass, &c.group, &p.layers[*slot]);
            }
        }
    }

    /// Make sure `layer` has a texture, write `params` into the layer
    /// `slot` of `p`, and add the draw to `p`. Bitmaps are scaled to cover
    /// the output or to fit inside it, as `fit` says. Returns the cache key.
    #[allow(clippy::too_many_arguments)]
    fn queue_draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &mut Prepared,
        slot: usize,
        layer: &Layer,
        params: LayerParams,
        fit: composite::Fit,
        size: (u32, u32),
    ) -> u64 {
        let params = match (layer, fit) {
            (Layer::Text(_), _) | (Layer::Video(_), _) | (Layer::Image(_), _) => params,
            (Layer::Bitmap(img), composite::Fit::Cover) => {
                composite::scaled(params, composite::cover(img.dimensions(), size))
            }
            (Layer::Bitmap(img), composite::Fit::Contain) => {
                composite::scaled(params, composite::contain(img.dimensions(), size))
            }
        };
        let key = self.texture(device, queue, layer, size);
        self.layer.set_params(queue, &p.layers[slot], &params);
        p.draws.push((slot, key));
        key
    }

    /// Upload `layer` at `size` unless a texture for it is cached. Returns
    /// the cache key.
    fn texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: &Layer,
        size: (u32, u32),
    ) -> u64 {
        let mut h = DefaultHasher::new();
        match layer {
            Layer::Text(s) => {
                (Arc::as_ptr(s) as usize).hash(&mut h);
                // Text is rasterized at the target size so the size is part of the key.
                size.hash(&mut h);
            }
            Layer::Bitmap(b) | Layer::Image(b) => (Arc::as_ptr(b) as usize).hash(&mut h),
            Layer::Video(src) => (Arc::as_ptr(src) as usize).hash(&mut h),
        }
        let key = h.finish();
        if !self.cache.contains_key(&key) {
            let group = match layer {
                Layer::Text(slide) => {
                    let img = self.text.rasterize(slide, size);
                    self.layer.upload(device, queue, &img)
                }
                Layer::Bitmap(img) | Layer::Image(img) => self.layer.upload(device, queue, img),
                Layer::Video(_) => unreachable!("video layers are unwrapped in prepare"),
            };
            self.cache.insert(
                key,
                Cached {
                    group,
                    source: layer.clone(),
                },
            );
        }
        self.lru.retain(|k| *k != key);
        self.lru.push_back(key);
        if self.lru.len() > LAYER_CACHE_CAP
            && let Some(old) = self.lru.pop_front()
        {
            self.cache.remove(&old);
        }
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_outlives_trims_of_several_windows() {
        let Some((device, queue)) = headless::device() else {
            eprintln!("no GPU adapter, skipping scene_outlives_trims_of_several_windows");
            return;
        };
        let mut r = Renderer::new(&device, &queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        let scene = Scene {
            size: (16, 16),
            background: BackgroundState::Solid(sda_core::theme::Rgba::new(0, 0, 0, 255)),
            background_opacity: 1.0,
            current: None,
            outgoing: None,
            transition: sda_core::theme::Transition::default(),
            blank: false,
            now_secs: 0.0,
        };
        r.prepare(&device, &queue, 7, &scene);
        // An operator window and two projectors each trim before this scene draws again.
        for _ in 0..4 {
            r.trim();
        }
        assert!(r.scenes.contains_key(&7));
    }
}
