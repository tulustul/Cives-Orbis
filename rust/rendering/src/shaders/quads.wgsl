// QuadStore chunk billboards: the base point rides the sphere through the
// globe flatten transform, then the quad extrudes toward the camera in view
// space. Per-quad data rides in the vertex color (rgb tint, alpha = texture
// array layer); alpha masking keeps rendering order-independent.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::view
#import rendering::fog::{fog_apply, fog_factors_of_status}
#import rendering::globe::{GlobeParams, cell_texel, globe_position}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var quad_texture: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var quad_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> globe: GlobeParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var cell_data: texture_2d<u32>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) offset: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) cell: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) cell: u32,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let base = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    ).xyz;
    let bent = globe_position(base, globe);
    // Decal-style extrusion: the quad lies in the surface tangent plane with
    // its up axis toward screen-up, like the old top-down sprites — screen-
    // aligned billboards would clip into the ground under an oblique camera.
    let flatten = globe.east_flatten.w;
    let sphere_normal = normalize(base);
    let normal = normalize(mix(sphere_normal, globe.focus_radius.xyz, flatten));
    let camera_up = view.world_from_view[1].xyz;
    var up = camera_up - normal * dot(camera_up, normal);
    let up_len = length(up);
    if up_len > 1e-4 {
        up /= up_len;
    } else {
        up = globe.north.xyz;
    }
    let right = cross(up, normal);
    let world = bent + right * vertex.offset.x + up * vertex.offset.y + normal * 1.5;

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world);
    out.uv = vertex.uv;
    out.color = vertex.color;
    out.cell = vertex.cell;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(round(in.color.a));
    let sample = textureSample(quad_texture, quad_sampler, in.uv, layer);
    if sample.a < 0.5 {
        discard;
    }
    let status = textureLoad(cell_data, cell_texel(in.cell), 0).a;
    let color = fog_apply(sample.rgb * in.color.rgb, fog_factors_of_status(status));
    return vec4<f32>(color, 1.0);
}
