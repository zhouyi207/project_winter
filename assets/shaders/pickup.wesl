import bevy_pbr::render::forward_io::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pigment: vec4<f32>;

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    // Two open brush strokes on the snow, not an extra progress gauge. Their
    // dark outside edge survives both a white sky and a torchlit clearing.
    let q = input.uv * 2.0 - 1.0;
    let r = length(q) + 0.012 * sin(q.y * 15.0 + q.x * 9.0);
    let tip = smoothstep(0.35, 0.76, abs(q.x) - 0.17 * q.x * q.y);
    let dx = max(fwidth(r), 0.028);
    let stroke = 1.0 - smoothstep(0.025, 0.031 + dx, abs(r - 0.80));
    let edge = 1.0 - smoothstep(0.053, 0.07 + dx, abs(r - 0.83));
    let dark = vec3(0.046, 0.066, 0.076);
    let glow = 0.14 * (1.0 - smoothstep(0.25, 0.93, r));
    let a = pigment.w * (0.86 * edge * tip + glow);
    let rgb = mix(dark, pigment.rgb, max(stroke, 1.0 - edge));
    return vec4(rgb * a, a);
}
