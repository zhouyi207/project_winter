import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sunlight: f32;

// Four corners of one cell. Hash integer addresses, not interpolated world
// positions: even the pinpoints stay planted during a camera turn.
fn corners(q: vec2<f32>) -> vec4<f32> {
    let cell = bitcast<vec2<u32>>(vec2<i32>(floor(q)));
    let key = vec4(cell.x + 4096u * cell.y) + vec4(0u, 1u, 4096u, 4097u);
    let a = (key ^ (key >> vec4(16u))) * 0x7feb352du;
    let b = (a ^ (a >> vec4(15u))) * 0x846ca68bu;
    return vec4<f32>(b) * (1.0 / 4294967296.0);
}

fn crystals(p: vec2<f32>) -> f32 {
    let q = p * 1.67;
    let seed = corners(q);
    let delta = abs(fract(q) - (vec2(0.17) + 0.66 * seed.xy));
    let edge = dot(delta, vec2(1.0, 0.73));
    let footprint = fwidth(q);
    let pixel = max(footprint.x, footprint.y);
    // Narrow diamond facets, feathered by the pixel footprint. Fade them
    // entirely in the foreshortened distance of the lobby's low camera.
    let facet = 1.0 - smoothstep(0.019, 0.096 + 0.32 * pixel, edge);
    let flash = sin(1.5707963 * globals.time + 6.2831853 * seed.w);
    return facet * smoothstep(0.78, 0.93, seed.z) * smoothstep(0.26, 0.99, flash)
        * (1.0 - smoothstep(0.085, 0.17, pixel));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var snow = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let loose = in.color.a;

    // Bend the long axis of the wind-packed banks. One height field gives
    // both the blue scoops and the slope across their broken white lips.
    let along = vec2(0.39, -0.11);
    let across = vec2(0.21, 0.94);
    let bend = 0.27 * sin(dot(p, vec2(1.27, -0.73))) + 0.09 * sin(dot(p, vec2(3.57, 0.72)));
    let q = vec2(dot(p, along), dot(p, across) + bend);
    let h = corners(q);
    let f = fract(q);
    let u = f * f * (vec2(3.0) - 2.0 * f);
    let du = 6.0 * f * (vec2(1.0) - f);
    let rows = mix(h.xz, h.yw, u.x);
    let level = mix(rows.x, rows.y, u.y);
    let dx = du.x * mix(h.y - h.x, h.w - h.z, u.y);
    let dz = du.y * (rows.y - rows.x);
    let slope = along * dx + across * dz;
    let hollow = 1.0 - smoothstep(0.15, 0.47, level);
    let lip = (1.0 - smoothstep(0.018, 0.12, abs(level - 0.47))) * smoothstep(0.15, 0.71, abs(dz));
    let tint = vec3(0.115, 0.098, 0.069) * lip - vec3(0.215, 0.143, 0.067) * hollow;
    let glint = sunlight * crystals(p);

    // Leave the geometric normal for shadow bias and the depth of the
    // actual terrain for footprints. Even glints go through the light pass.
    snow.N = normalize(snow.N - vec3(slope.x, 0.0, slope.y) * (0.135 * loose));
    let albedo = snow.material.base_color.rgb * (vec3(1.0) + loose * (tint + vec3(1.28 * glint)));
    snow.material.base_color = vec4(albedo, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(snow, apply_pbr_lighting(snow));
    return out;
}
