import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Ice {
    storm: f32,
    fracture: f32,
    shock: f32,
    foam: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> lake: Ice;

// Local metres. A splinter has two kinks, a shorter fork and a dark lip on
// one side. Keep the soft edge about a pixel wide at the outdoor camera scale.
fn splinter(p: vec2<f32>, axis: vec2<f32>, reach: f32, bend: f32) -> vec2<f32> {
    let x = dot(p, axis) / reach;
    let y = dot(p, vec2(-axis.y, axis.x));
    let kinks = 0.25 * x - 0.58 * max(0.0, x - 0.29) + 0.55 * max(0.0, x - 0.66);
    let side = y - bend * kinks;
    let taper = smoothstep(-0.03, 0.02, x) * (1.0 - smoothstep(0.68, 1.0, x));
    let edges = abs(vec2(side, side - 0.033));
    let lips = (vec2(1.0) - smoothstep(vec2(0.006), vec2(0.034), edges)) * taper;
    let fork = abs(y - bend * (0.073 + 0.49 * (x - 0.29)));
    let twig = smoothstep(0.27, 0.31, x) * (1.0 - smoothstep(0.44, 0.64, x));
    return max(lips, vec2(twig * (1.0 - smoothstep(0.0, 0.026, fork)), 0.0));
}

fn sheet(p: vec2<f32>, paint: vec3<f32>, wash: f32) -> vec3<f32> {
    // Fold a few irregular facets into the frost front. The wash follows
    // the actual triangulated edges of the shore, not a circular distance.
    let chips = abs(fract(vec2(dot(p, vec2(3.6, 1.7)), dot(p, vec2(-1.2, 5.1)))) - vec2(0.5));
    let frost = smoothstep(0.49, 0.69, wash + 0.32 * chips.x - 0.26 * chips.y);
    var ice = mix(vec3(0.023, 0.085, 0.16), paint, 0.58 + 0.29 * wash);

    // Slow, broken reflection in the albedo, never emission. The small
    // offset per facet lets the edge catch on neighbouring planes in turn.
    let sweep = 0.97 * sin(globals.time * 0.349066);
    let band = dot(p, vec2(0.42, 0.91)) - sweep + 0.19 * paint.g;
    let veil = 1.0 - smoothstep(0.035, 0.19, abs(band));
    let glint = 1.0 - smoothstep(0.008, 0.046, abs(band - 0.207));
    ice = mix(ice, vec3(0.68, 0.96, 1.0), (0.24 * veil + 0.31 * glint) * (1.0 - 0.76 * lake.storm));
    ice = mix(ice, vec3(0.62, 0.87, 0.94), 0.75 * frost);

    let q = p - vec2(0.04, -0.055);
    var cuts = splinter(q, vec2(0.99, -0.14), 1.29, 1.0);
    cuts = max(cuts, splinter(q, vec2(-0.49, -0.87), 1.16, -0.76));
    cuts = max(cuts, splinter(q, vec2(-0.98, 0.20), 1.45, 1.17));
    cuts = max(cuts, splinter(q, vec2(0.24, 0.97), 1.31, -1.06));
    cuts = max(cuts, splinter(q, vec2(0.76, 0.65), 0.59, -0.41));
    ice = mix(ice, vec3(0.012, 0.061, 0.115), 0.61 * cuts.y);
    ice = mix(ice, vec3(0.81, 0.97, 1.0), 0.96 * cuts.x);

    // Powder blooms in facets behind the running split. A deep blue seam
    // beside the lifted white edge keeps new fractures distinct in moonlight.
    if lake.fracture > 0.0 {
        let r = length(q);
        let reach = 1.19 * lake.fracture;
        let split = 1.0 - smoothstep(reach - 0.045, reach + 0.045, r);
        let grit = chips.x - 0.73 * chips.y;
        let dust = 1.0 - smoothstep(0.21, 0.75, r / reach - 0.51 * grit);
        let crush = 0.43 + 0.28 * lake.fracture + 0.26 * lake.shock;
        ice = mix(ice, vec3(0.79, 0.97, 1.0), dust * crush);

        let s = q * 0.71;
        var fresh = splinter(s, vec2(0.76, -0.65), 0.94, -0.86);
        fresh = max(fresh, splinter(s, vec2(-0.17, 0.985), 0.79, 0.67));
        fresh = max(fresh, splinter(s, vec2(-0.89, -0.46), 0.87, -0.93));
        fresh = max(fresh, splinter(s, vec2(0.31, -0.95), 0.46, 0.51));
        fresh = max(fresh, splinter(s, vec2(0.94, 0.34), 0.65, 0.89));
        ice = mix(ice, vec3(0.003, 0.033, 0.072), split * fresh.x);
        ice = mix(ice, vec3(0.92, 1.0, 1.0), split * fresh.y);
    }
    return ice;
}

fn pool(p: vec2<f32>, paint: vec3<f32>) -> vec3<f32> {
    let r = length(p);
    let crest = abs(fract(3.6 * r - 0.5 * globals.time) - 0.5);
    let arcs = smoothstep(0.04, 0.23, abs(p.x + 0.44 * p.y));
    let wave = arcs * (1.0 - smoothstep(0.02, 0.11, crest));
    let lip = smoothstep(0.38, 0.51, r);
    var water = paint * (0.61 - 0.35 * lip) + vec3(0.029, 0.099, 0.118) * wave * (1.0 - lip);
    if lake.foam > 0.0 {
        // A ragged bow of bubbles trails the lifted crest, breaking up
        // against the rim. Leave the centre clear for the float.
        let flecks = abs(fract(vec2(dot(p, vec2(6.1, 3.7)), dot(p, vec2(-4.2, 8.3)))) - vec2(0.5));
        let front = 0.49 - 0.33 * lake.foam * lake.foam;
        let bubbles = abs(r - front + 0.12 * (flecks.x - flecks.y));
        let froth = (1.0 - smoothstep(0.015, 0.10, bubbles)) * smoothstep(0.10, 0.39, flecks.x);
        water = mix(water, vec3(0.64, 0.95, 1.0), froth * lake.foam * smoothstep(0.12, 0.18, r));
    }
    return water;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(in, is_front);
    var paint = surface.material.base_color.rgb;
    if in.color.a < 0.1 {
        paint = pool(in.uv, paint);
        surface.material.reflectance = vec3(0.18);
    } else if in.color.a < 0.9 {
        paint = sheet(in.uv, paint, in.color.a);
        surface.material.perceptual_roughness = 0.64 + 0.26 * in.color.a;
    }
    surface.material.base_color = vec4(paint, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(surface, apply_pbr_lighting(surface));
    return out;
}
