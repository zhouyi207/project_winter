import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
};

// Thumb bias, tension, normalized time since release, release strength.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pull: vec4<f32>;

struct Surface {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) grain: vec2<f32>,
}

@vertex
fn vertex(input: Vertex) -> Surface {
    let v = decompress_vertex(input, input.instance_index);
    let model = get_world_from_local(input.instance_index);
    if (v.color.w < 0.5) {
        let world = model * vec4(v.position, 1.0);
        let clip = view.clip_from_view * (view.view_from_world * world);
        return Surface(clip, v.uv, vec2(-1.0, 0.0));
    }

    // Frost only breaks free when a catch actually releases. Fragments rise
    // in case space, then tumble across the view plane as they fall away.
    let seed = v.color.xyz;
    let age = clamp((pull.z - seed.y * 0.09) * (1.05 + seed.x * 0.25), 0.0, 1.0);
    if (age <= 0.0 || age >= 1.0) {
        return Surface(vec4(0.0, 0.0, -1.0, 1.0), v.uv, vec2(0.0));
    }
    let sideways = sign(v.position.x) * (0.22 + 0.55 * seed.y);
    let lift = pull.w * (1.18 + 0.94 * seed.x) - 2.38 * age;
    let travel = vec3(sideways * pull.w, lift, (seed.z - 0.38) * 0.96);
    let world = model * vec4(v.position + travel * age, 1.0);
    let phase = 7.0 * seed.z + age * (5.0 + seed.x * 6.0);
    let axis = vec2(cos(phase), sin(phase));
    let size = (0.031 + 0.039 * seed.z) * (1.0 - 0.54 * age);
    let offset = size * (axis * v.uv.x + vec2(-axis.y, axis.x) * v.uv.y * 0.73);
    let clip = view.clip_from_view * (view.view_from_world * world + vec4(offset, 0.0, 0.0));
    let opacity = pull.w * smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.53, 0.96, age));
    return Surface(clip, v.uv, vec2(opacity, seed.x));
}

@fragment
fn fragment(in: Surface) -> @location(0) vec4<f32> {
    let q = abs(in.uv);
    let aa = clamp(fwidth(in.uv.y) * 0.53, 0.03, 0.31);
    if (in.grain.x >= 0.0) {
        let shard = max(q.x * 0.88 + q.y * 0.56, q.y);
        let alpha = in.grain.x * (1.0 - smoothstep(0.58, 1.0, shard));
        let edge = smoothstep(-0.17, 0.11, in.uv.x + 0.38 * in.uv.y);
        let frost = mix(vec3(0.26, 0.56, 0.81), vec3(1.19, 1.32, 1.43), edge);
        let tint = mix(frost, vec3(1.42, 0.83, 0.32), smoothstep(0.81, 0.97, in.grain.y));
        return vec4(tint * alpha, alpha);
    }

    // Light pools under the thumb, then spills across the rubber seal in a
    // single damped flash. Only the thin core covers the underlying paint.
    let spill = pull.w * (1.0 - smoothstep(0.06, 0.86, pull.z));
    let delta = in.uv.x - 0.58 * pull.x;
    let pocket = exp(-3.8 * delta * delta);
    let pressure = pull.y * (0.39 + 0.58 * pocket);
    let light = min(1.0, pressure + spill) * (1.0 - smoothstep(0.77, 1.0, q.x));
    let width = 0.11 + 0.13 * pressure + 0.23 * spill;
    let core = (1.0 - smoothstep(width - aa, width + aa, q.y)) * light;
    let halo = (1.0 - smoothstep(0.0, 1.0, q.y)) * light;
    let honey = mix(vec3(1.35, 0.61, 0.12), vec3(1.6, 1.16, 0.52), spill);
    return vec4(honey * core + vec3(0.35, 0.093, 0.014) * halo, core * 0.83);
}
