struct OutlineFrame {
    view_from_relative: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    fog_color: vec4<f32>,
    viewport: vec2<f32>,
    fog_environmental: vec3<f32>,
    fog_render_distance: vec3<f32>,
    camera_offset: vec3<f32>,
    section: vec3<i32>,
    is_ortho: u32,
}

struct OutlineStroke {
    color: vec4<f32>,
    block: vec3<i32>,
    width: f32,
    is_scaled: u32,
}

@group(0) @binding(0) var<uniform> frame: OutlineFrame;
@group(0) @binding(1) var<uniform> stroke: OutlineStroke;
