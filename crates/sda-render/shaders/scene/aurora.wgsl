// Aurora. Two curtains of light. Each hangs from a slow wavy line, has a
// bright lower edge and fades upward, with soft vertical strands. The color
// shifts from the low tint to the high tint with height. Ten noise samples.
fn scene_aurora(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = u.colors[0].rgb;
    for (var i = 0u; i < 2u; i++) {
        let fi = f32(i);
        let phase = fi * 2.7;
        let wave = 0.10 * sin(p.x * (2.1 + 1.3 * fi) + t * 0.10 + phase);
        let wobble = 0.12 * (fbm(vec2<f32>(p.x * 1.3 + phase, t * 0.04)) - 0.5);
        // The curtains hang high in the sky and leave the lower half dark.
        let edge = -0.12 - 0.12 * fi + wave + wobble;
        // Height above the lower edge. The y axis points down.
        let h = edge - p.y;
        let above = exp(-max(h, 0.0) * 2.6);
        // A soft falloff below the edge. A hard one looked like a line of
        // hills.
        let below = exp(-max(-h, 0.0) * 14.0);
        // Broad folds carry most of the change and fine strands ride on
        // them. Fine strands alone looked like a row of bars.
        let folds = vnoise(vec2<f32>(p.x * 5.0 + phase * 3.0, t * 0.05));
        let fine = vnoise(vec2<f32>(p.x * 19.0 + phase * 5.0, p.y * 1.5 - t * 0.05));
        let strands = 0.45 + 0.4 * folds + 0.15 * fine;
        let glow = above * below * strands * (1.0 - 0.35 * fi);
        let tint = mix(u.colors[1].rgb, u.colors[2].rgb, smoothstep(0.02, 0.32, h));
        c = c + tint * glow * u.intensity;
    }
    return c;
}
