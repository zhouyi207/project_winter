import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> storm: f32;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var sea = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    // The clock wraps on the hour. Integer cycles per minute keep even the
    // cross swell continuous. The mesh itself still bobs with the boat.
    let t = globals.time * (6.2831853 / 60.0);
    let along = dot(p, vec2(0.978, -0.209));
    let across = dot(p, vec2(0.209, 0.978));
    let bend = sin(0.93 * along + 0.48 * across + 7.0 * t);
    let swell = 2.31 * across - 13.0 * t + 1.15 * bend;
    let roll = sin(swell);
    let chop = 5.81 * across - 1.37 * along - 23.0 * t + 0.82 * roll + 0.66 * bend;
    let ripple = sin(chop);
    let slopes = vec2(cos(swell), cos(chop));
    let gradient = vec2(0.21, 0.98) * slopes.x + vec2(-0.03, 0.58) * slopes.y;
    sea.N = normalize(sea.N - vec3(gradient.x, 0.0, gradient.y) * (0.115 + 0.077 * storm));

    // Narrow broken crests where the two trains meet. Use the same phases
    // to pull the shore wash into points rather than tracing a solid border.
    let breakage = smoothstep(0.44 - 0.35 * storm, 1.0, roll + 0.25 * bend);
    let crest = smoothstep(0.91 - 0.06 * storm, 0.995, ripple) * breakage;
    let offshore = 8.0 * in.color.a;
    let curl = offshore - (1.77 + 0.35 * bend + 0.26 * roll + 0.19 * ripple);
    let lace = 1.0 - smoothstep(0.026, 0.135 + 0.052 * storm, abs(curl));
    let froth = lace * (0.32 + 0.58 * smoothstep(-0.79, 0.64, bend - 0.55 * ripple));
    let wash = (1.0 - smoothstep(0.12, 0.71, abs(curl + 0.18))) * (0.15 + 0.1 * roll);
    let foam = max(froth + wash, crest * (0.29 + 0.16 * storm));

    let trough = 0.82 + 0.14 * roll + 0.085 * ripple + 0.07 * bend;
    let water = sea.material.base_color.rgb * vec3(0.76, 0.76, 0.93) * trough;
    sea.material.base_color = vec4(mix(water, vec3(0.44, 0.77, 0.81), min(foam, 1.0)), 1.0);
    sea.material.perceptual_roughness += 0.36 * foam;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(sea, apply_pbr_lighting(sea));
    return out;
}
