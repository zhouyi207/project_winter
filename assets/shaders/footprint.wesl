import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> kind: u32;

// Boot-local coordinates, toe towards +Z. Keep a gap between heel and toe
// even when the trail is barely ten pixels long at the play camera.
fn sole(p: vec2<f32>) -> f32 {
    let toe = length((p - vec2(0.0, 0.34)) * vec2(0.79, 1.0)) - 0.434;
    let q = abs(p + vec2(0.0, 0.477)) - vec2(0.265, 0.096);
    let heel = length(max(q, vec2(0.0))) - 0.157;
    return min(toe, heel);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(in, front);
    let p = in.uv * 2.0 - vec2(1.0);
    let width = clamp(fwidth(p.y) * 0.76, 0.065, 0.26);
    let tint = surface.material.base_color;
    var paint = tint.rgb;
    var opacity: f32;
    if kind == 2u {
        let drop = length(p + vec2(0.15, 0.04)) - 0.48;
        let fleck = length(p - vec2(0.56, 0.38)) - 0.19;
        opacity = 1.0 - smoothstep(-width, width, min(drop, fleck));
    } else {
        let d = sole(p);
        let mask = 1.0 - smoothstep(-width, width, d);
        let rim = 1.0 - smoothstep(0.018, width + 0.067, abs(d - 0.085));
        let ledge = rim * clamp(0.47 - 0.46 * p.x + 0.26 * p.y, 0.0, 1.0);
        let tread = smoothstep(0.08, 0.24, abs(fract(2.84 * p.y + 0.44 * abs(p.x)) - 0.5));
        let pattern = select(1.0, 0.57 + 0.43 * tread, kind == 1u);
        opacity = max(mask * pattern, ledge);
        paint = mix(paint, vec3(0.91, 1.05, 1.14), ledge);
    }
    surface.material.base_color = vec4(paint, tint.a * opacity);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
