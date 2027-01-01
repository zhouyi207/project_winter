// Projected metres in the orthographic outdoor view. Premultiplied alpha
// darkens unlit props as well as snow; only scattered firelight is additive.
struct Exposure {
    stage: vec4<f32>,
    eye: vec4<f32>,
    ground: vec4<f32>,
    weather: vec4<f32>,
    pools: array<vec4<f32>, 112>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> field: Exposure;

@fragment
fn fragment(@location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let p = (uv - vec2(0.5)) * field.stage.xy;
    let distance_to_eye = length(p - field.eye.xy);
    let horizon = field.stage.w;
    let night = field.stage.z;
    let t = field.weather.x;
    let squall = field.weather.z;
    // Long, wind-sheared veils anchored to the snow instead of the camera.
    // In a whiteout the banks roll in from the edges; leave the footing clear.
    let world = field.ground.xy + p.x * field.ground.zw + p.y * vec2(field.ground.w, -field.ground.z);
    let gust = world - vec2(0.47 * field.weather.y, 0.18 * t);
    let ridge = sin(dot(gust, vec2(0.58, 1.19)) + sin(world.x * 0.31 - t * 0.47));
    let drift = 0.52 * ridge + 0.31 * sin(gust.y * 2.1 + gust.x * 0.28 + 1.2 * ridge)
              + 0.17 * sin(1.8 * gust.x - gust.y * 1.16 + t);
    let bank = smoothstep(2.1, 13.5, distance_to_eye) * squall * (0.24 + 0.18 * drift);
    let reach = horizon * (1.0 + drift * 0.065);
    let air = (1.0 - bank) * (1.0 - smoothstep(0.54 * reach, reach, distance_to_eye));
    // Keep the survivor's silhouette and their immediate footing readable
    // without giving them a light source merely for holding the camera.
    var sight = 0.86 * (1.0 - smoothstep(0.82, field.eye.z + 1.12, distance_to_eye));
    var gold = 0.0;
    for (var i = 0u; i < u32(field.eye.w); i += 1u) {
        let light = field.pools[i];
        let q = (p - light.xy) * light.z;
        let r2 = dot(q, q);
        if (r2 < 1.08) {
            // A faintly uneven penumbra. Vary the edge, never the bright core.
            let edge = 0.036 * drift + 0.027 * sin(dot(q, vec2(6.4, -4.7)) + 0.85 * t);
            let r = sqrt(r2) * (1.0 + edge);
            let soft = 1.0 - smoothstep(0.37, 1.0, r);
            let pool = soft * (0.66 + 0.34 * light.w);
            sight = max(sight, pool);
            gold = max(gold, light.w * soft * (1.0 - smoothstep(0.08, 0.88, r)));
        }
    }
    let shade = night * (1.0 - sight);
    let ink = vec3(0.0011, 0.0019, 0.0042);
    let frost = mix(vec3(0.23, 0.30, 0.38), vec3(0.61, 0.74, 0.86), squall);
    let clouds = mix(frost, vec3(0.105, 0.125, 0.16), field.weather.w);
    let fog = mix(clouds * (1.0 + 0.11 * drift), ink, night);
    let warmth = night * gold * vec3(0.053, 0.017, 0.0024);
    let color = mix(fog, shade * ink + warmth, air);
    return vec4(color, 1.0 - (1.0 - shade) * air);
}
