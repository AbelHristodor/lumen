// Bokeh. Soft discs of light drift at five depths. Each grid cell of a
// layer holds at most one disc that never leaves its cell, so one hash per
// layer is enough. Technique: https://iquilezles.org/articles/voronoilines

// One layer. Returns the light of the first and of the second color.
// `blur` softens the disc edge. It must be above 0 and at most 1. A blur
// of 0 gives `smoothstep` two equal edges. A blur of 1 is fully out of
// focus.
fn bokeh_layer(p: vec2<f32>, scale: f32, seed: f32, blur: f32, t: f32) -> vec2<f32> {
    // Every layer drifts the same number of cells. On screen the big cells
    // of the near layer then move four and a half times faster than the
    // small cells of the far one.
    let drift = vec2<f32>(seed * 17.3 - t * 0.016, seed * 9.1 + t * 0.004);
    let g = p * scale + drift;
    let c = floor(g);
    let n = cell_hash(c + seed * 101.0);
    let n2 = pcg(n);
    let n3 = pcg(n2);
    let n4 = pcg(n3);
    // Two cells in five hold a disc. A sparse field shows no lattice.
    let held = step(0.6, rand01(pcg(n4)));
    let radius = 0.12 + 0.18 * rand01(n3);
    // The center moves at most half a cell minus the radius from the cell
    // middle. The disc then stays inside its cell.
    let center = c + 0.5 + (vec2<f32>(rand01(n), rand01(n2)) - 0.5) * (1.0 - 2.0 * radius);
    let d = length(g - center);
    let disc = 1.0 - smoothstep(radius * (1.0 - blur), radius, d);
    // A disc near the middle of the screen is dimmer. The text then sits on
    // a calm part. The weight follows the disc center and so is the same
    // across one disc.
    let s = (center - drift) / scale;
    let calm = 0.35 + 0.65 * smoothstep(0.1, 0.8, length(s * vec2<f32>(0.62, 1.0)));
    let pulse = 0.65 + 0.35 * sin(t * (0.15 + 0.2 * rand01(n4)) + rand01(n2) * 6.283);
    let second = step(0.5, fract(rand01(n) * 7.0));
    return vec2<f32>(1.0 - second, second) * disc * rand01(n4) * pulse * held * calm;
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
