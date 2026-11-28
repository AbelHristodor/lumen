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
