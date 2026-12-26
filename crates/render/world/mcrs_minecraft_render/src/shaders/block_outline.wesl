import mcrs_minecraft_render_layout::shaders::include::block_outline_layout::{frame, stroke};
import mcrs_minecraft_render_layout::shaders::include::fields::SECTION_SIZE;
import mcrs_minecraft_render_layout::shaders::include::fog::{fog_mix, fog_value};

const PERSPECTIVE_SCALE: f32 = (4095.0 / 4096.0) * (255.0 / 256.0);
const ORTHO_Z_BIAS: f32 = 1.0 / 512.0;
const VIEW_SCALE: f32 = 255.0 / 256.0;
const NEAR_Z: f32 = -0.01;
const REFERENCE_WIDTH: f32 = 1920.0;

struct Instance {
    @location(0) start: vec3<f32>,
    @location(1) end: vec3<f32>,
};

struct Fragment {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) offset: vec3<f32>,
};

fn layer_view(p: vec3<f32>) -> vec3<f32> {
    if frame.is_ortho != 0u {
        return vec3<f32>(p.x, p.y, p.z + ORTHO_Z_BIAS) * VIEW_SCALE;
    }
    return p * PERSPECTIVE_SCALE;
}

fn stroke_width() -> f32 {
    if stroke.is_scaled != 0u {
        return max(frame.viewport.x / REFERENCE_WIDTH * stroke.width, stroke.width);
    }
    return stroke.width;
}

@vertex
fn vertex(@builtin(vertex_index) vid: u32, in: Instance) -> Fragment {
    var out: Fragment;
    let base = vec3<f32>(stroke.block - frame.section * i32(SECTION_SIZE));
    var rel_a = base + in.start;
    var rel_b = base + in.end;
    var va = layer_view((frame.view_from_relative * vec4<f32>(rel_a, 1.0)).xyz);
    var vb = layer_view((frame.view_from_relative * vec4<f32>(rel_b, 1.0)).xyz);

    if va.z > NEAR_Z && vb.z > NEAR_Z {
        out.clip_position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        out.offset = vec3<f32>(0.0);
        return out;
    }
    if va.z > NEAR_Z {
        let t = (NEAR_Z - va.z) / (vb.z - va.z);
        va = mix(va, vb, t);
        rel_a = mix(rel_a, rel_b, t);
    } else if vb.z > NEAR_Z {
        let t = (NEAR_Z - vb.z) / (va.z - vb.z);
        vb = mix(vb, va, t);
        rel_b = mix(rel_b, rel_a, t);
    }

    let ca = frame.clip_from_view * vec4<f32>(va, 1.0);
    let cb = frame.clip_from_view * vec4<f32>(vb, 1.0);
    let sa = (ca.xy / ca.w) * frame.viewport * 0.5;
    let sb = (cb.xy / cb.w) * frame.viewport * 0.5;
    let dir = sb - sa;
    let len = length(dir);
    let perp = select(vec2<f32>(1.0, 0.0), vec2<f32>(-dir.y, dir.x) / len, len > 1e-4);

    let at_end = vid == 1u || vid == 2u || vid == 4u;
    let side = select(-1.0, 1.0, vid == 2u || vid == 4u || vid == 5u);
    let clip = select(ca, cb, at_end);
    let rel = select(rel_a, rel_b, at_end);
    let offset_ndc = perp * (side * stroke_width() / frame.viewport);

    out.clip_position = vec4<f32>(clip.xy + offset_ndc * clip.w, clip.z, clip.w);
    out.offset = rel - frame.camera_offset;
    return out;
}

@fragment
fn fragment(in: Fragment) -> @location(0) vec4<f32> {
    let fog = fog_value(in.offset, frame.fog_environmental, frame.fog_render_distance);
    return vec4<f32>(fog_mix(stroke.color.rgb, fog, frame.fog_color.rgb), stroke.color.a);
}
