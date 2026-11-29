// Rays. Shafts of light fan down from a point above the top edge. Each
// shaft is a streak of value noise along the angle around that point, so
// shafts widen with distance like real ones. The code is our own and
// follows no other shader.
fn scene_rays(p: vec2<f32>, t: f32) -> vec3<f32> {
    let o = p - vec2<f32>(-0.25, -0.85);
    let r = length(o);
    // Angle from straight down. Every pixel of the screen is below the
    // source, so the atan2 seam is never visible.
    let a = atan2(o.x, o.y);
    let wide = vnoise(vec2<f32>(a * 9.0 + t * 0.05, t * 0.07));
    let fine = vnoise(vec2<f32>(a * 23.0 - t * 0.04, 7.0 + t * 0.05));
    // The sharp shafts take the power 1.5. x times the square root of x
    // gives the same value and never takes the log of 0.
    let wf = wide * fine;
    let shafts = wide * wide * 0.6 + wf * sqrt(wf) * 0.8;
    let fall = exp(-r * 1.1);
    let glow = exp(-r * r * 2.2) * 0.6;
    let fan = 1.0 - smoothstep(0.2, 1.25, abs(a));
    let light = (shafts * fall * 1.3 + glow) * fan;
    return u.colors[0].rgb + u.colors[1].rgb * light * u.intensity;
}
