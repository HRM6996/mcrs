use bevy::asset::embedded_asset;
use bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT;
use bevy::core_pipeline::schedule::Core3d;
use bevy::ecs::system::SystemParam;
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::render_phase::TrackedRenderPass;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewDepthStencilTexture;
use bevy::render::{
    Extract, ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems,
};
use bevy::shader::Shader;

use crate::block_outline_bindings::BlockOutlineViewEntries;
use mcrs_minecraft_render_deferred::{DeferredFrame, loaded};
use mcrs_minecraft_render_format::{DEPTH_COMPARE, WORLD_IMAGE_FORMAT};
use mcrs_minecraft_render_frame::{
    HighContrastBlockOutline, ImprovedTransparency, PassSlot, PassTimestamps, WorldFrameView,
    WorldFrameViewSystems, WorldPass, descriptor,
};
use mcrs_minecraft_render_layout::{OUTLINE_FRAME_SIZE, OutlineFrame};
use mcrs_minecraft_render_terrain::WorldFog;

const NORMAL_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 102.0 / 255.0];
const HIGH_CONTRAST_OUTER_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const HIGH_CONTRAST_INNER_COLOR: [f32; 4] = [87.0 / 255.0, 1.0, 225.0 / 255.0, 1.0];
const HIGH_CONTRAST_OUTER_WIDTH: f32 = 7.0;
const BASE_WIDTH: f32 = 2.5;
const REFERENCE_WIDTH: f32 = 1920.0;
const SEGMENT_BYTES: u64 = size_of::<OutlineSegment>() as u64;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OutlineSegment {
    pub start: [f32; 3],
    pub end: [f32; 3],
}

#[derive(Resource, Clone, Default, PartialEq)]
pub struct BlockOutline {
    pub block: IVec3,
    pub translucent: bool,
    pub edges: Vec<OutlineSegment>,
    pub revision: u64,
}

pub(crate) struct BlockOutlinePlugin;

impl Plugin for BlockOutlinePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/block_outline.wesl");
        app.init_resource::<BlockOutline>();
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<BlockOutline>()
            .add_systems(RenderStartup, init_outline)
            .add_systems(
                ExtractSchedule,
                extract_block_outline.run_if(outline_extract_due),
            )
            .add_systems(
                Render,
                prepare_outline
                    .in_set(RenderSystems::Prepare)
                    .after(WorldFrameViewSystems)
                    .run_if(resource_exists::<OutlinePass>)
                    .run_if(resource_exists::<BlockOutline>),
            )
            .add_systems(Core3d, draw_overlay.in_set(WorldPass::Overlay));
    }
}

fn outline_extract_due(main: Res<MainWorld>, extracted: Res<BlockOutline>) -> bool {
    let Some(source) = main.get_resource::<BlockOutline>() else {
        return extracted.revision != 0 || !extracted.edges.is_empty();
    };
    extracted.revision != source.revision
}

fn extract_block_outline(
    source: Extract<Option<Res<BlockOutline>>>,
    mut extracted: ResMut<BlockOutline>,
) {
    match source.as_deref() {
        Some(source) => {
            extracted.set_if_neq(source.clone());
        }
        None => {
            extracted.set_if_neq(BlockOutline::default());
        }
    }
}

#[derive(Resource)]
pub(crate) struct OutlinePass {
    normal_depth_write: CachedRenderPipelineId,
    normal_no_depth_write: CachedRenderPipelineId,
    high_contrast_outer: CachedRenderPipelineId,
    high_contrast_inner: CachedRenderPipelineId,
    primary_buffer: Buffer,
    inner_buffer: Buffer,
    primary_group: BindGroup,
    inner_group: BindGroup,
    buffer: Option<Buffer>,
    capacity: u64,
    revision: Option<u64>,
    count: u32,
}

#[derive(SystemParam)]
pub(crate) struct OutlineDraws<'w> {
    pass: Option<Res<'w, OutlinePass>>,
    outline: Option<Res<'w, BlockOutline>>,
    high_contrast: Option<Res<'w, HighContrastBlockOutline>>,
    improved_transparency: Option<Res<'w, ImprovedTransparency>>,
    cache: Res<'w, PipelineCache>,
}

impl OutlineDraws<'_> {
    pub(crate) fn draw_translucent<'pass>(&'pass self, render: &mut TrackedRenderPass<'pass>) {
        let (Some(pass), Some(outline)) = (self.pass.as_deref(), self.outline.as_deref()) else {
            return;
        };
        let high_contrast = self.high_contrast.as_deref().is_some_and(|flag| flag.0);
        if high_contrast || !outline.translucent || pass.count == 0 {
            return;
        }
        let Some(buffer) = pass.buffer.as_ref() else {
            return;
        };
        let improved = self
            .improved_transparency
            .as_deref()
            .is_some_and(|flag| flag.0);
        let id = if improved {
            pass.normal_no_depth_write
        } else {
            pass.normal_depth_write
        };
        let Some(pipeline) = self.cache.get_render_pipeline(id) else {
            return;
        };
        render.set_render_pipeline(pipeline);
        render.set_bind_group(0, &pass.primary_group, &[]);
        render.set_vertex_buffer(0, buffer.slice(..));
        render.draw(0..6, 0..pass.count);
    }
}

fn uniform_buffer(device: &RenderDevice, label: &str) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: OUTLINE_FRAME_SIZE,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn init_outline(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let view_layout = BlockOutlineViewEntries::layout();
    let bind_layout = cache.get_bind_group_layout(&view_layout);
    let primary_buffer = uniform_buffer(&device, "block outline frame");
    let inner_buffer = uniform_buffer(&device, "block outline inner frame");
    let primary_group = device.create_bind_group(
        "block outline frame",
        &bind_layout,
        &BlockOutlineViewEntries {
            frame: &primary_buffer,
        }
        .entries(),
    );
    let inner_group = device.create_bind_group(
        "block outline inner frame",
        &bind_layout,
        &BlockOutlineViewEntries {
            frame: &inner_buffer,
        }
        .entries(),
    );
    let shader = asset_server.load("embedded://mcrs_minecraft_render/shaders/block_outline.wesl");
    let inner_bias = DepthBiasState {
        constant: 1,
        slope_scale: 1.0,
        clamp: 0.0,
    };
    commands.insert_resource(OutlinePass {
        normal_depth_write: queue_pipeline(
            "block outline normal",
            &view_layout,
            &shader,
            &cache,
            Some(BlendState::ALPHA_BLENDING),
            DepthWrite::Enabled,
            DepthBiasState::default(),
        ),
        normal_no_depth_write: queue_pipeline(
            "block outline normal translucent",
            &view_layout,
            &shader,
            &cache,
            Some(BlendState::ALPHA_BLENDING),
            DepthWrite::Disabled,
            DepthBiasState::default(),
        ),
        high_contrast_outer: queue_pipeline(
            "block outline high contrast outer",
            &view_layout,
            &shader,
            &cache,
            None,
            DepthWrite::Enabled,
            DepthBiasState::default(),
        ),
        high_contrast_inner: queue_pipeline(
            "block outline high contrast inner",
            &view_layout,
            &shader,
            &cache,
            None,
            DepthWrite::Enabled,
            inner_bias,
        ),
        primary_buffer,
        inner_buffer,
        primary_group,
        inner_group,
        buffer: None,
        capacity: 0,
        revision: None,
        count: 0,
    });
}

#[derive(Clone, Copy)]
enum DepthWrite {
    Enabled,
    Disabled,
}

fn queue_pipeline(
    label: &str,
    view_layout: &BindGroupLayoutDescriptor,
    shader: &Handle<Shader>,
    cache: &PipelineCache,
    blend: Option<BlendState>,
    depth_write: DepthWrite,
    bias: DepthBiasState,
) -> CachedRenderPipelineId {
    let descriptor = descriptor(
        label.to_owned(),
        vec![view_layout.clone()],
        shader,
        "vertex".into(),
        "fragment".into(),
        WORLD_IMAGE_FORMAT,
        blend,
    );
    cache.queue_render_pipeline(RenderPipelineDescriptor {
        vertex: VertexState {
            buffers: vec![VertexBufferLayout {
                array_stride: SEGMENT_BYTES,
                step_mode: VertexStepMode::Instance,
                attributes: vec![
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    VertexAttribute {
                        format: VertexFormat::Float32x3,
                        offset: 12,
                        shader_location: 1,
                    },
                ],
            }],
            ..descriptor.vertex
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..default()
        },
        depth_stencil: Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(matches!(depth_write, DepthWrite::Enabled)),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: default(),
            bias,
        }),
        ..descriptor
    })
}

fn outline_width(viewport_width: f32) -> f32 {
    (viewport_width / REFERENCE_WIDTH * BASE_WIDTH).max(BASE_WIDTH)
}

fn prepare_outline(
    pass: Option<ResMut<OutlinePass>>,
    outline: Option<Res<BlockOutline>>,
    frame_view: Option<Res<WorldFrameView>>,
    fog: Option<Res<WorldFog>>,
    high_contrast: Option<Res<HighContrastBlockOutline>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let (Some(mut pass), Some(outline)) = (pass, outline) else {
        return;
    };
    if pass.revision != Some(outline.revision) {
        pass.revision = Some(outline.revision);
        pass.count = outline.edges.len() as u32;
        let bytes: &[u8] = bytemuck::cast_slice(outline.edges.as_slice());
        if !bytes.is_empty() {
            if pass.buffer.is_none() || pass.capacity < bytes.len() as u64 {
                let capacity = (bytes.len() as u64 * 2).next_power_of_two();
                pass.buffer = Some(device.create_buffer(&BufferDescriptor {
                    label: Some("block outline edges"),
                    size: capacity,
                    usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
                pass.capacity = capacity;
            }
            if let Some(buffer) = &pass.buffer {
                queue.write_buffer(buffer, 0, bytes);
            }
        }
    }
    if pass.count == 0 {
        return;
    }
    let Some(WorldFrameView(view)) = frame_view.as_deref() else {
        return;
    };
    let fog = fog.as_deref().copied().unwrap_or_default();
    let line_width = outline_width(view.viewport.x);
    let is_ortho = u32::from(view.clip_from_view.w_axis.w == 1.0);
    let base = OutlineFrame {
        view_from_relative: view.view_from_relative.to_cols_array(),
        clip_from_view: view.clip_from_view.to_cols_array(),
        color: NORMAL_COLOR,
        fog_color: [fog.color[0], fog.color[1], fog.color[2], 1.0],
        viewport: view.viewport.to_array(),
        _pad_168: [0; 2],
        fog_environmental: fog.environmental.to_array(),
        _pad_188: 0,
        fog_render_distance: fog.render_distance.to_array(),
        _pad_204: 0,
        camera_offset: view.camera_offset.to_array(),
        line_width,
        section: view.camera_section.to_array(),
        is_ortho,
        block: outline.block.to_array(),
        _pad_252: 0,
    };
    if high_contrast.as_deref().is_some_and(|flag| flag.0) {
        let outer = OutlineFrame {
            color: HIGH_CONTRAST_OUTER_COLOR,
            line_width: HIGH_CONTRAST_OUTER_WIDTH,
            ..base
        };
        let inner = OutlineFrame {
            color: HIGH_CONTRAST_INNER_COLOR,
            line_width,
            ..base
        };
        queue.write_buffer(&pass.primary_buffer, 0, bytemuck::bytes_of(&outer));
        queue.write_buffer(&pass.inner_buffer, 0, bytemuck::bytes_of(&inner));
    } else {
        queue.write_buffer(&pass.primary_buffer, 0, bytemuck::bytes_of(&base));
    }
}

fn draw_overlay(
    view: ViewQuery<&ViewDepthStencilTexture>,
    frame: Option<Res<DeferredFrame>>,
    pass: Res<OutlinePass>,
    outline: Option<Res<BlockOutline>>,
    high_contrast: Option<Res<HighContrastBlockOutline>>,
    improved_transparency: Option<Res<ImprovedTransparency>>,
    cache: Res<PipelineCache>,
    timestamps: Res<PassTimestamps>,
    mut ctx: RenderContext,
) {
    let (Some(frame), Some(outline), Some(buffer)) =
        (frame, outline.as_deref(), pass.buffer.as_ref())
    else {
        return;
    };
    if pass.count == 0 {
        return;
    }
    let high_contrast = high_contrast.as_deref().is_some_and(|flag| flag.0);
    if !high_contrast && outline.translucent {
        return;
    }
    let depth = view.into_inner();
    let color_attachments = [Some(loaded(&frame.world))];
    let (primary, secondary) = if high_contrast {
        let (Some(outer), Some(inner)) = (
            cache.get_render_pipeline(pass.high_contrast_outer),
            cache.get_render_pipeline(pass.high_contrast_inner),
        ) else {
            return;
        };
        (
            (outer, &pass.primary_group),
            Some((inner, &pass.inner_group)),
        )
    } else {
        let improved = improved_transparency.as_deref().is_some_and(|flag| flag.0);
        let id = if improved {
            pass.normal_no_depth_write
        } else {
            pass.normal_depth_write
        };
        let Some(pipeline) = cache.get_render_pipeline(id) else {
            return;
        };
        ((pipeline, &pass.primary_group), None)
    };
    let mut render = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("block outline"),
        color_attachments: &color_attachments,
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: timestamps.render(PassSlot::BlockOutline),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    render.set_vertex_buffer(0, buffer.slice(..));
    render.set_render_pipeline(primary.0);
    render.set_bind_group(0, primary.1, &[]);
    render.draw(0..6, 0..pass.count);
    if let Some((pipeline, group)) = secondary {
        render.set_render_pipeline(pipeline);
        render.set_bind_group(0, group, &[]);
        render.draw(0..6, 0..pass.count);
    }
}
