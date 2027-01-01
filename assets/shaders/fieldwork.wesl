import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
};

struct Contact {
    pulse: vec4<f32>, // age within this stroke, kind, daylight, storm
    feet: vec2<f32>,  // half-spacing of the four footings in local XZ
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> work: Contact;

struct Fleck {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) shape: f32, // spark, fleck, or soft vapour
}

@vertex
fn vertex(input: Vertex) -> Fleck {
    let v = decompress_vertex(input, input.instance_index);
    let model = get_world_from_local(input.instance_index);
    var p = (model * vec4(v.position, 1.0)).xyz;
    let index = u32(round(v.color.x * 11.0));
    let size = v.color.y;
    let lag = v.color.z;
    let speed = v.color.w;
    let angle = 2.4 * f32(index) + 0.58 * lag + dot(p.xz, vec2(0.52, 0.31));
    let outward = vec3(cos(angle), 0.0, sin(angle));
    let t = work.pulse.x;
    let kind = work.pulse.y;
    let storm = work.pulse.w;
    let light = mix(0.49, 1.0, work.pulse.z) * (1.0 - 0.21 * storm);
    var axis = vec2(1.0, 0.0);
    var extent: vec2<f32>;
    var rgb: vec3<f32>;
    var alpha: f32;
    var shape: f32;
    if (kind > 2.5) {
        // The first four cards kick up snow; the rest are tumbling splinters.
        // Follow the planks' slope and yaw, not the camera's bearing.
        let age = clamp((t - 0.11 * lag) * (1.14 + 0.31 * speed), 0.0, 1.0);
        let side = select(-1.0, 1.0, (index & 1u) != 0u);
        let end = select(-1.0, 1.0, (index & 2u) != 0u);
        let root = vec3(work.feet.x * side, 0.0, work.feet.y * end);
        let kick = vec3(side * (0.21 + 0.29 * speed), (1.0 - age) * (0.65 + 1.13 * size),
                        end * (0.17 + 0.32 * lag));
        p += (model * vec4(root + kick * age, 0.0)).xyz;
        let turn = angle + age * (3.9 + 5.3 * speed);
        axis = vec2(cos(turn), sin(turn));
        let powder = index < 4u;
        shape = select(1.0, 2.0, powder);
        extent = select(vec2(0.063 + 0.045 * lag, 0.031 + 0.016 * speed),
                        vec2(0.15 + 0.19 * age), powder);
        rgb = select(mix(vec3(0.28, 0.086, 0.025), vec3(0.92, 0.54, 0.23), size),
                     vec3(0.86, 0.96, 1.05), powder);
        alpha = select(0.98, 0.64, powder) * smoothstep(0.0, 0.07, age) * (1.0 - smoothstep(0.43, 1.0, age));
    } else if (kind > 1.5) {
        // Two soft exhalations during the kneel. The amber warmth breaks
        // into pale mint condensation as it clears the coat.
        let delay = select(0.0, 0.42, (index & 1u) != 0u) + 0.095 * lag;
        let age = clamp((t - delay) * 2.08, 0.0, 1.0);
        let curl = angle + age * 2.4;
        p += outward * (0.17 + age * (0.23 + 0.18 * size));
        p += vec3(0.075 * sin(curl) + storm * age * age * 0.18,
                  0.10 + age * (0.58 + 0.41 * speed), 0.055 * cos(curl));
        let haze = index < 4u;
        axis = vec2(cos(curl), sin(curl));
        shape = 2.0;
        extent = select(vec2(0.089, 0.064) * (0.8 + 0.64 * size),
                        vec2(0.22, 0.16) * (1.0 + 0.88 * age), haze);
        rgb = mix(vec3(1.59, 0.64, 0.13), vec3(0.15, 1.18, 0.77), smoothstep(0.09, 0.74, age));
        alpha = select(0.96, 0.43, haze) * smoothstep(0.0, 0.19, age) * (1.0 - smoothstep(0.41, 1.0, age));
    } else {
        // A short spray from the ratchet. Project the ballistic tangent so
        // the hot end stays ahead of its trail through every camera turn.
        let age = clamp((t - 0.18 * lag) * (1.22 + 0.47 * size), 0.0, 1.0);
        let launch = outward * (0.28 + speed * 0.35) + vec3(0.0, 0.26 + 0.79 * size, 0.0);
        let gravity = vec3(0.0, 0.84, 0.0);
        p += age * (launch - age * gravity);
        let projected = (view.view_from_world * vec4(launch - 2.0 * age * gravity, 0.0)).xy;
        let motion = length(projected);
        axis = select(axis, projected / max(motion, 0.02), motion > 0.02);
        shape = 0.0;
        extent = vec2(0.046 + min(motion, 1.0) * 0.072, 0.032 + 0.016 * size);
        let electric = kind > 0.5;
        let ember = select(vec3(1.34, 0.39, 0.05), vec3(0.11, 0.58, 0.98), electric);
        let core = select(vec3(1.78, 1.24, 0.61), vec3(0.67, 1.22, 1.52), electric);
        rgb = mix(core, ember, smoothstep(0.06, 0.79, age));
        alpha = smoothstep(0.0, 0.07, age) * (1.0 - smoothstep(0.44, 1.0, age));
    }
    let q = v.uv * extent;
    let offset = axis * q.x + vec2(-axis.y, axis.x) * q.y;
    let center = view.view_from_world * vec4(p, 1.0);
    let clip = view.clip_from_view * (center + vec4(offset, 0.0, 0.0));
    return Fleck(clip, v.uv, vec4(rgb * light, alpha), shape);
}

@fragment
fn fragment(in: Fleck) -> @location(0) vec4<f32> {
    let q = abs(in.uv);
    var alpha = in.tint.a;
    var rgb = in.tint.rgb;
    if (in.shape > 1.5) {
        let r = dot(q, q);
        alpha *= (1.0 - smoothstep(0.0, 0.94, r)) * (1.0 - r * 0.45);
    } else if (in.shape > 0.5) {
        let cut = max(q.y, q.x + 0.34 * abs(in.uv.y - 0.23));
        alpha *= 1.0 - smoothstep(0.59, 1.0, cut);
        rgb *= select(0.67, 1.0, in.uv.y > 0.0);
    } else {
        let bevel = q.y + 0.65 * abs(in.uv.x - 0.21);
        alpha *= (1.0 - smoothstep(0.27, 1.0, bevel)) * (1.0 - smoothstep(0.65, 1.0, q.x));
        rgb *= 0.92 + 0.32 * in.uv.x;
    }
    return vec4(rgb * alpha, alpha);
}
