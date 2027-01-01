import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
};

struct Weather {
    flow: vec4<f32>, // seconds, storm, snowfall, gust
    sky: vec4<f32>,  // volume centre, daylight
    footfalls: vec4<f32>, // age of the last running stride, one per seat
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Weather;

struct Particle {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shape: vec3<f32>, // opacity, softness, layer
}

@vertex
fn vertex(input: Vertex) -> Particle {
    let v = decompress_vertex(input, input.instance_index);
    let model = get_world_from_local(input.instance_index);
    var p = (model * vec4(v.position, 1.0)).xyz;
    let t = air.flow.x;
    let storm = air.flow.y;
    let size = v.color.y;
    let softness = v.color.z;
    let layer = round(v.color.w * 7.0);
    let phase = 6.283185 * v.color.x;
    let sway = phase + t * (1.4 + 1.2 * softness);
    var axis = vec2(1.0, 0.0);
    var extent: vec2<f32>;
    var opacity: f32;

    if (layer > 3.5) {
        let age = min(air.footfalls[u32(layer) - 4u] * (1.36 - 0.36 * size), 1.0);
        let spread = sin(phase) * (0.16 + 0.31 * softness);
        let lift = (0.52 + 0.92 * size) * (1.0 - age);
        let kick = vec3(spread, lift, -0.29 - 0.61 * softness) * age;
        p += (model * vec4(kick, 0.0)).xyz;
        extent = vec2((0.039 + 0.084 * softness) * (1.0 + age * 0.45));
        opacity = 0.64 * (1.0 - smoothstep(0.11, 1.0, age));
    } else if (layer > 2.5) {
        // A loose chain of overlapping curls. Fade before recycling at the flue.
        let age = fract(v.color.x + t * 0.39);
        let curl = age * 6.2 - t;
        p += vec3(age * (0.54 + 0.46 * age) * (1.15 + storm * 5.0),
                  age * (2.15 - storm * 0.65), age * 0.32 * sin(curl));
        extent = (0.16 + age * (0.57 + 0.19 * size)) * vec2(1.0 + storm * 0.5, 1.0);
        axis = vec2(cos(curl), sin(curl));
        opacity = 0.23 * smoothstep(0.0, 0.1, age) * (1.0 - smoothstep(0.38, 1.0, age));
    } else {
        // The envelope is smaller than the guaranteed lattice coverage. Fade
        // anchors before displacement so the wrap seam is always invisible.
        let delta = p - air.sky.xyz;
        let edge = (1.0 - smoothstep(16.0, 23.5, length(delta.xz))) *
                   (1.0 - smoothstep(6.4, 8.95, abs(delta.y)));
        if (edge == 0.0) {
            return Particle(vec4(0.0, 0.0, -1.0, 1.0), v.uv, vec3(0.0));
        }
        let wave = sin(sway);
        let roll = cos(phase + t * (1.1 + size));
        p += vec3(0.31 * wave, 0.12 * roll, 0.23 * cos(sway)) * (1.0 - 0.64 * storm);
        let depth = -(view.view_from_world * vec4(p, 1.0)).z;
        let distance_fade = smoothstep(1.7, 4.8, depth) * (1.0 - smoothstep(22.0, 39.0, depth));
        opacity = edge * distance_fade;
        // Limit subpixel sparkle on small windows and oversized foreground
        // flakes in the perspective portrait. Play uses an orthographic lens.
        let w = select(max(depth, 0.0), 1.0, view.clip_from_view[3][3] == 1.0);
        let pixel = 2.0 * w / (view.clip_from_view[1][1] * view.viewport.w);
        if (layer > 1.5) {
            // Project the derivative of the fast lattice's trajectory. A front
            // moves through the snow in world space, not across the screen.
            let wind = vec3(1.1 + 10.0 * storm + (0.3 + storm) * sin(t * 1.8),
                            -1.5 + 0.31 * roll, 0.48 - sin(t * 1.68) + 0.48 * wave);
            let projected = (view.view_from_world * vec4(wind, 0.0)).xy;
            let speed = length(projected);
            axis = projected / max(speed, 0.001);
            let band = sin(dot(p, vec3(0.32, -0.45, 0.72)) - t * 3.7);
            extent = vec2(0.048 + speed * (0.011 + 0.029 * size), max(0.017 + 0.019 * softness, pixel));
            opacity *= air.flow.w * (0.39 + 0.17 * band);
        } else {
            let near = layer > 0.5;
            let turn = phase + t * (0.5 + softness) + wave * 0.6;
            axis = vec2(cos(turn), sin(turn));
            let radius = select(0.026 + size * 0.031, 0.043 + size * 0.044, near);
            let span = clamp(radius * (1.0 + delta.y * 0.025), pixel * 1.24, pixel * 6.0);
            extent = vec2(span, max(pixel, span * (0.76 + 0.22 * roll)));
            opacity *= air.flow.z * select(0.58, 0.81, near) * (0.83 + 0.17 * wave);
        }
    }
    let q = v.uv * extent;
    let offset = axis * q.x + vec2(-axis.y, axis.x) * q.y;
    let center = view.view_from_world * vec4(p, 1.0);
    let clip = view.clip_from_view * (center + vec4(offset, 0.0, 0.0));
    return Particle(clip, v.uv, vec3(opacity, softness, layer));
}

@fragment
fn fragment(in: Particle) -> @location(0) vec4<f32> {
    let q = abs(in.uv);
    let softness = in.shape.y;
    var alpha = in.shape.x;
    if (in.shape.z > 3.5) {
        let r = dot(q, q);
        alpha *= (1.0 - smoothstep(0.01, 0.88, r)) * (1.0 - 0.4 * softness);
    } else if (in.shape.z > 2.5) {
        let curl = in.uv + vec2(0.15 * (q.y - 0.5), 0.11 * sin(5.0 * in.uv.x));
        alpha *= 1.0 - smoothstep(0.03, 0.88, dot(curl, curl));
    } else if (in.shape.z > 1.5) {
        // Narrow trailing brush stroke, denser at the windward end.
        let head = 0.5 + 0.5 * in.uv.x;
        alpha *= (1.0 - smoothstep(0.0, 1.0, q.y)) *
                 smoothstep(0.0, 0.77, head) * (1.0 - smoothstep(0.72, 1.0, head));
    } else {
        // Flat facets with a softer rim and a small, bright spine.
        let bevel = max(q.y, dot(q, vec2(0.866, 0.5)));
        let crystal = mix(bevel, q.x + q.y, softness);
        let spine = 1.0 - smoothstep(0.0, 0.34, min(q.x, q.y));
        alpha *= (1.0 - smoothstep(0.24 + softness * 0.2, 1.0, crystal)) * (0.8 + 0.2 * spine);
    }
    let tint = mix(vec3(0.15, 0.26, 0.42), vec3(0.94, 0.99, 1.08), air.sky.w);
    return vec4(tint * alpha, alpha);
}
