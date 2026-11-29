// Water. Caustic light on a pool floor. Six turned sine steps feed each
// other. Light gathers where their sum crosses zero, which draws the thin
// bright net of real caustics. The loop follows the water shader of Paper
// Shaders, Apache 2.0, see LICENSE-paper-shaders.txt.
fn scene_water(p: vec2<f32>, t: f32) -> vec3<f32> {
    // A turn of half a radian.
    let turn = mat2x2<f32>(0.8776, 0.4794, -0.4794, 0.8776);
    // The net covers the whole frame at this scale. The total light then
    // stays about the same over time.
    var q = p * 7.5;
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
    // One at a zero crossing of the sum. It falls to zero where the sum is
    // about 1.7 away from zero.
    let ridge = 1.0 - min(abs(acc) * 0.6, 1.0);
    let lines = ridge * ridge * ridge * ridge;
    // A faint swell under the net keeps the cells from being flat.
    let swell = 0.18 * clamp(acc * 0.12 + 0.5, 0.0, 1.0);
    return u.colors[0].rgb + u.colors[1].rgb * (lines + swell) * u.intensity;
}
