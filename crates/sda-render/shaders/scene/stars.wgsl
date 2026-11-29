// Stars. Three layers of a night sky with a slow twinkle. Every grid cell
// holds exactly one star and most are faint. Technique:
// https://iquilezles.org/articles/voronoilines

// One layer. Returns the light of the first and of the second star color.
fn star_layer(p: vec2<f32>, scale: f32, seed: f32, t: f32) -> vec2<f32> {
    let g = p * scale + seed * 37.0;
    let c = floor(g);
    let n = cell_hash(c);
    let n2 = pcg(n);
    let n3 = pcg(n2);
    let center = c + 0.5 + (vec2<f32>(rand01(n), rand01(n2)) - 0.5) * 0.6;
    // Distance in units of the screen height, so every layer has the same
    // star size.
    let d = length(g - center) / scale;
    // The fourth power leaves a few bright stars among many faint ones.
    let mag = pow(rand01(n3), 4.0);
    let twinkle = 0.7 + 0.3 * sin(t * (0.4 + rand01(n2)) + rand01(n) * 6.283);
    let core = exp(-d * d * 60000.0);
    let halo = exp(-d * 220.0) * 0.25;
    let second = step(0.75, rand01(pcg(n3)));
    // Only this cell draws its star, so the glow fades to zero before the
    // cell border to avoid a hard cut.
    let f = fract(g);
    let edge = 0.5 - max(abs(f.x - 0.5), abs(f.y - 0.5));
    let fade = smoothstep(0.0, 0.2, edge);
    return vec2<f32>(1.0 - second, second) * (core + halo) * fade * mag * twinkle;
}

fn scene_stars(p: vec2<f32>, t: f32) -> vec3<f32> {
    var l = star_layer(p, 9.0, 1.0, t);
    l = l + star_layer(p, 16.0, 2.0, t) * 0.7;
    l = l + star_layer(p, 28.0, 3.0, t) * 0.45;
    let light = u.colors[1].rgb * l.x + u.colors[2].rgb * l.y;
    return u.colors[0].rgb + light * u.intensity;
}
