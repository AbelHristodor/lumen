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
