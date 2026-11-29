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
