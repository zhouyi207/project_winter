import bevy_pbr::render::{
    mesh_functions::{get_tag, get_world_from_local, mesh_position_local_to_world,
                     mesh_normal_local_to_world, mesh_tangent_local_to_world},
    view_transformations::position_world_to_clip,
};
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> timber: u32;

// Authored in metres, not object axes. The normal and faded crown share the
// trunk's origin, even when the GLB has an arbitrary yaw and height scale.
fn strain(q: vec3<f32>, tag: u32) -> vec3<f32> {
    let bytes = unpack4x8unorm(tag) * 255.0;
    let dir = (bytes.xy - 128.0) * (1.0 / 127.0);
    let t = bytes.z / 255.0;
    let finish = (tag & 0x80000000u) != 0u;
    let force = f32((tag >> 24u) & 127u) / 127.0;
    let root = max(0.0, q.y - 0.18);
    let hinge = smoothstep(0.0, 0.85, root);
    var p = q;
    if (timber != 0u) {
        // The wave moves up the trunk before the weight of the snow pulls
        // the tips back. Differentiate along height, not across mesh seams.
        let time = max(0.0, t - min(root * 0.013, 0.095));
        let spring = sin(time * 16.8) * exp(-4.8 * time) * (1.0 - smoothstep(0.65, 1.0, t));
        let bend = force * spring * hinge * (0.104 + 0.062 * root);
        p += vec3(dir.x * bend, -0.12 * abs(bend), dir.y * bend);
        if (finish) {
            let u = smoothstep(0.09, 1.0, t);
            let tilt = 1.12 * u;
            let stem = max(p.y - 0.56, 0.0);
            let along = dot(p.xz, dir) * smoothstep(0.0, 0.8, stem);
            let offset = stem * sin(tilt) + along * (cos(tilt) - 1.0);
            p += vec3(dir.x * offset, stem * (cos(tilt) - 1.0) - along * sin(tilt), dir.y * offset);
            // Fold only the crown into the powder. The real cut stump
            // underneath stays planted and does not participate in the fall.
            p *= 1.0 - smoothstep(0.37, 1.0, t) * 0.96;
        }
    } else {
        let t2 = t * t;
        let strike = force * sin(17.1 * t) * exp(-3.72 * t) * (1.0 - t2);
        let shift = dir * strike * (0.175 + 0.045 * root) * smoothstep(0.0, 0.38, root);
        p += vec3(shift.x, -0.089 * abs(strike) * hinge, shift.y);
        if (finish) {
            let breakage = smoothstep(0.12, 1.0, t);
            let spread = q.xz * (0.17 * sin(3.14159 * breakage) - 0.24 * breakage);
            p += vec3(spread.x, -0.94 * breakage * max(0.0, p.y), spread.y);
        }
    }
    return p;
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let i = input.instance_index;
    let v = decompress_vertex(input, i);
    let model = get_world_from_local(i);
    let tag = get_tag(i);
    let base = mesh_position_local_to_world(model, vec4(v.position, 1.0));
    var out: VertexOutput;
    out.world_position = base;
    if (tag != 0u) {
        let pivot = model[3].xyz;
        out.world_position = vec4(pivot + strain(base.xyz - pivot, tag), 1.0);
    }
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
    @if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_normal_local_to_world(v.normal, i);
    @if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_tangent_local_to_world(model, v.tangent, i);
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = i;
    return out;
}
