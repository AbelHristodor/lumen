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
