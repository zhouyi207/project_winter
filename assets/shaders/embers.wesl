// One small, depth-tested card per fire. Premultiplied colour lets the
// transparent halo add light while keeping the cut-paper flame opaque.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> wind: vec4<f32>;

fn plume(p: vec2<f32>, height: f32, width: f32, phase: f32) -> f32 {
    let v = clamp(p.y / height, 0.0, 1.0);
    let curl = 0.64 * sin(phase - v * 6.7) + 0.36 * sin(1.91 * phase - v * 11.0);
    let centre = v * width * curl;
    let radius = width * (0.75 + 1.45 * v) * (1.0 - v);
    let root = 0.052 * pow(abs((p.x - centre) / width), 2.0) - 0.054;
    return min(min(radius - abs(p.x - centre), height - p.y), p.y - root);
}

@fragment
fn fragment(@location(0) world: vec4<f32>, @location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let flare = wind.w;
    let time = wind.x + 0.087 * world.x - 0.061 * world.z;
    let t = time * 7.7;
    let gust = wind.y * (0.78 + 0.22 * sin(time * 2.3));
    // The foot is at the wick, not at the middle of the texture.
    let pos = (vec2(uv.x, 1.0 - uv.y) - vec2(0.50, 0.22)) * 2.5;
    let rise = max(0.0, pos.y);
    let p = vec2(pos.x - gust * rise * rise, pos.y);
    let pulse = 0.053 * sin(t * 0.77) + 0.042 * sin(t * 1.52);
    let width = mix(1.0, 0.6, flare);
    let h = 0.86 + pulse + 0.10 * sin(t);
    let body = plume(p, h, 0.235 * width, t);
    let left = plume(p + vec2(0.185 * width, -0.012), 0.52 + 0.085 * cos(t), 0.14 * width, t * 1.27 + 1.6);
    let right = plume(p - vec2(0.173 * width, 0.005), 0.48 - 0.14 * sin(t * 0.72), 0.155 * width, t * 0.91 - 1.5);
    let outline = max(body, max(left, right));
    let aa = max(0.008, 0.6 * fwidth(pos.x));
    let alpha = smoothstep(-aa, aa, outline);
    let core = plume(p, 0.53 - 0.08 * sin(t * 1.3), 0.136 * width, t - 0.75);
    let hot = smoothstep(-aa, aa, core);
    let gold = mix(vec3(1.12, 0.435, 0.032), vec3(1.19, 0.083, 0.036), flare);
    let scarlet = mix(vec3(0.96, 0.093, 0.006), vec3(1.14, 0.014, 0.009), flare);
    let flame = mix(mix(scarlet, gold, smoothstep(0.008, 0.065, outline)), vec3(1.18, 0.92, 0.47), hot);
    let haze = (p - vec2(0.0, 0.24)) * vec2(1.12, 1.0);
    let falloff = dot(haze, haze);
    let aura = (0.19 + 0.23 * wind.z + 0.21 * flare + pulse) * exp(-4.75 * falloff);
    var motes = 0.0;
    // Each fleck is born and fades separately. No full-screen particle pass.
    for (var i = 0u; i < 6u; i += 1u) {
        let n = f32(i);
        let age = fract(time * (0.67 + 0.089 * n) + n * 0.417);
        let altitude = 0.33 + age * (0.97 + 0.22 * sin(n * 3.7) + 0.22 * flare);
        let drift = 0.30 * sin(n * 2.9 + 2.4 * age) + 0.092 * cos(n * 1.18 + age * 9.0);
        let at = vec2(drift + gust * altitude * 0.83, altitude);
        let delta = (pos - at) * vec2(1.0, 0.49);
        let radius = (0.021 + 0.009 * sin(3.1 * n) + 0.009 * flare) * (1.0 - 0.53 * age);
        let spark = 1.0 - smoothstep(radius - aa, radius + aa, length(delta));
        motes += spark * smoothstep(0.0, 0.13, age) * (1.0 - smoothstep(0.59, 1.0, age));
    }
    let glow = mix(vec3(1.0, 0.267, 0.021), vec3(1.0, 0.043, 0.011), flare);
    return vec4(flame * alpha + glow * aura + motes * (gold + vec3(0.29)), alpha);
}
