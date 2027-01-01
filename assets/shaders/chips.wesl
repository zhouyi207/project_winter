import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
};

struct Contact {
    blow: vec4<f32>,    // seconds, strength, surface type, last hit
    surface: vec4<f32>, // daylight, cut height, radius, per-hit seed
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> hit: Contact;

struct Fleck {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) style: f32,
}

@vertex
fn vertex(input: Vertex) -> Fleck {
    let v = decompress_vertex(input, input.instance_index);
    let model = get_world_from_local(input.instance_index);
    let seed = v.color;
    let age = hit.blow.x;
    let force = hit.blow.y;
    let last = hit.blow.w;
    let kind = hit.blow.z;
    let wood = kind < 0.5;
    let leaf = kind > 2.5;
    let crown = wood && hit.surface.z > 0.0;
    let spin = seed.z * 2.0 - 1.0;
    let side = select(-1.0, 1.0, seed.y > 0.5);
    let r = fract(seed.w + 0.385 * hit.surface.w);
    let angle = 6.283185 * (seed.x + 0.24 * r);
    let n = seed.x * 28.0;
    var t = age - 0.042 * r;
    var scale = 0.69 + 0.48 * force + 0.36 * last;
    var p = vec3(0.0, hit.surface.y, -0.09);
    var size = vec2(0.081, 0.052);
    var rotation = angle + t * (7.0 + seed.y * 14.0) * side;
    var shade = mix(vec3(0.075, 0.11, 0.17), vec3(0.55, 0.66, 0.75), seed.y);
    var alpha = 1.0;
    var style = 0.0;
    if (n < 11.5) {
        // Splinters and stone chips tumble back out of the struck face.
        let vx = side * (1.02 + 2.61 * r);
        let vz = -(0.3 + 2.4 * seed.z);
        p += vec3(vx, (1.18 + 2.9 * seed.w) - 8.9 * t, vz) * t * scale;
        if (wood) {
            shade = mix(vec3(0.29, 0.092, 0.019), vec3(1.32, 0.76, 0.245), seed.w);
            size = vec2(0.067 + 0.105 * seed.w, 0.027 + 0.033 * r);
        } else if (leaf) {
            shade = select(vec3(0.19, 0.42, 0.094), vec3(0.41, 0.195, 0.082), kind > 3.5);
            size = vec2(0.095, 0.034);
        } else {
            size *= 0.7 + r * 0.84;
        }
        alpha = 1.0 - smoothstep(0.28, 0.59, t);
        if (n > 4.0 + 6.0 * force + last * 2.0) { alpha = 0.0; }
    } else if (n < 18.5) {
        // A fan of chisel sparks, or short, torn seams of pale heartwood.
        let ray = vec3(5.8 * spin, 2.0 + r * 4.7, -0.58 - seed.w * 2.4);
        p += (ray - vec3(0.0, 5.0 * t, 0.0)) * t;
        let trail = (view.view_from_world * model * vec4(ray, 0.0)).xy;
        rotation = atan2(trail.y, trail.x);
        size = vec2(0.075 + seed.w * 0.156, 0.027 + 0.013 * r);
        shade = select(vec3(3.7, 1.74, 0.39), vec3(1.26, 0.83, 0.41), wood || leaf);
        style = 1.0;
        alpha = (1.0 - smoothstep(0.046, 0.21, t)) * force;
        if (leaf) { alpha = 0.0; }
    } else {
        // The canopy releases powder a beat later than the blade. On the
        // final stroke its footprint follows the falling tree, not the axe.
        t = age - 0.018 - 0.105 * seed.z;
        let drift = vec2(cos(angle), sin(angle));
        var spread = 0.04 + t * (0.91 + 1.4 * r);
        if (crown && n > 20.5) {
            spread += 0.49 + 0.91 * seed.y;
            p = vec3(0.0, 2.32 + 1.5 * seed.w - t * (0.55 + 7.4 * t), 0.43 + 2.38 * t * last);
        } else {
            p += vec3(0.0, t * (1.3 - 2.0 * t), -0.67 * t);
            p.y = mix(p.y, 0.23 + t, last * smoothstep(0.0, 0.38, t));
        }
        p += vec3(drift.x, 0.0, drift.y) * spread;
        // Flakes break off in clumps; keep the mist translucent so a small
        // object landing beside the stump stays legible through the fall.
        let flake = crown && n > 20.5 && r > 0.41;
        size = select(vec2(0.12 + 0.14 * seed.w + t * 0.36) * (1.0 + 0.23 * last),
                      vec2(0.049 + 0.061 * seed.w, 0.047 + 0.041 * r), flake);
        shade = select(vec3(0.54, 0.64, 0.72), vec3(0.84, 0.97, 1.06), crown);
        alpha = select(select(0.32, 0.45, crown), 0.96, flake)
              * smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.15, 0.61, t));
        style = select(2.0, 0.0, flake);
    }
    if (t < 0.0 || alpha <= 0.0 || p.y < 0.0) {
        return Fleck(vec4(0.0, 0.0, -1.0, 1.0), v.uv, vec4(0.0), style);
    }
    let axis = vec2(cos(rotation), sin(rotation));
    let q = v.uv * size * scale;
    let offset = axis * q.x + vec2(-axis.y, axis.x) * q.y;
    let center = view.view_from_world * model * vec4(p, 1.0);
    let clip = view.clip_from_view * (center + vec4(offset, 0.0, 0.0));
    let spark = style == 1.0 && !wood;
    let light = mix(vec3(0.14, 0.19, 0.29), vec3(1.0), select(hit.surface.x, 1.0, spark));
    return Fleck(clip, v.uv, vec4(shade * light, alpha), style);
}

@fragment
fn fragment(input: Fleck) -> @location(0) vec4<f32> {
    let p = input.uv;
    let q = abs(p);
    var a = input.tint.w;
    var color = input.tint.rgb;
    if (input.style > 1.5) {
        a *= 1.0 - smoothstep(0.015, 0.94, dot(p, p));
    } else if (input.style > 0.5) {
        a *= 1.0 - smoothstep(0.16, 1.0, q.x + q.y);
    } else {
        let bevel = max(abs(p.x + p.y * 0.32), abs(p.y - p.x * 0.37));
        a *= 1.0 - smoothstep(0.65, 0.94, bevel);
        color *= select(0.55, 1.36, p.y + 0.3 * p.x > 0.14);
    }
    return vec4(color * a, a);
}
