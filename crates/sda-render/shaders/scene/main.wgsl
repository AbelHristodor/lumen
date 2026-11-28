// Entry point of the scene shader. `kind` follows the order of `SceneKind`
// in `sda-core`.
@fragment
fn fs_main(in: Vertex) -> @location(0) vec4<f32> {
    let aspect = u.viewport.x / max(u.viewport.y, 1.0);
    // Centered coordinates in units of the height, y down.
    let p = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    var c = u.colors[0].rgb;
    switch u.kind {
        case 0u: {
            c = scene_rays(p, u.time);
        }
        case 1u: {
            c = scene_bokeh(p, u.time);
        }
        case 2u: {
            c = scene_silk(in.uv, u.time);
        }
        case 3u: {
            c = scene_aurora(p, u.time);
        }
        case 4u: {
            c = scene_mist(p, u.time);
        }
        case 5u: {
            c = scene_water(p, u.time);
        }
        case 6u: {
            c = scene_stars(p, u.time);
        }
        default: {
        }
    }
    return output_color(c, in.pos.xy);
}
