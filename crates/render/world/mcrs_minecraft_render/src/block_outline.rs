use std::ops::Range;

use bevy::asset::embedded_asset;
use bevy::color::{ColorToComponents, Srgba};
use bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT;
use bevy::core_pipeline::schedule::Core3d;
use bevy::ecs::system::SystemParam;
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::render_phase::TrackedRenderPass;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewDepthStencilTexture;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use wgpu::util::align_to;

use crate::block_outline_bindings::BlockOutlineViewEntries;
use crate::world_text::draw_world_text;
use mcrs_minecraft_render_deferred::{DeferredFrame, loaded};
use mcrs_minecraft_render_format::{DEPTH_COMPARE, WORLD_IMAGE_FORMAT};
use mcrs_minecraft_render_frame::{
    HighContrastBlockOutline, ImprovedTransparency, PassSlot, PassTimestamps, RenderFramePlugin,
    WorldFrameView, WorldFrameViewSystems, WorldPass, descriptor, uniform_buffer,
};
use mcrs_minecraft_render_layout::{
    OUTLINE_FRAME_SIZE, OUTLINE_STROKE_SIZE, OutlineFrame, OutlineStroke, RenderLayoutPlugin,
};
use mcrs_minecraft_render_terrain::WorldFog;
use mcrs_minecraft_voxel_shape::{Aabb, OutlineEdge, OutlineScratch, outline_edges_with};
use mcrs_voxel::BlockPos;

const SEGMENT_BYTES: u64 = size_of::<OutlineSegment>() as u64;

#[derive(Component, Clone, Debug, PartialEq)]
#[require(OutlineStyle, Visibility)]
pub struct Outline {
    pub origin: BlockPos,
    pub edges: Vec<OutlineEdge>,
    pub surface: OutlineSurface,
}

impl Outline {
    pub const EMPTY: Self = Self {
        origin: BlockPos::new(0, 0, 0),
        edges: Vec::new(),
        surface: OutlineSurface::Solid,
    };

    #[must_use]
    pub fn from_boxes(origin: BlockPos, boxes: &[Aabb], surface: OutlineSurface) -> Self {
        let mut outline = Self {
            origin,
            surface,
            ..Self::EMPTY
        };
        outline_edges_with(boxes, &mut OutlineScratch::default(), &mut outline.edges);
        outline
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineSurface {
    Solid,
    Translucent,
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct OutlineStyle {
    pub normal: Stroke,
    pub high_contrast_outer: Stroke,
    pub high_contrast_inner: Stroke,
}

impl Default for OutlineStyle {
    fn default() -> Self {
        Self {
            normal: Stroke {
                color: Srgba::new(0.0, 0.0, 0.0, 102.0 / 255.0),
                width: StrokeWidth::Scaled(2.5),
            },
            high_contrast_outer: Stroke {
                color: Srgba::BLACK,
                width: StrokeWidth::Pixels(7.0),
            },
            high_contrast_inner: Stroke {
                color: Srgba::new(87.0 / 255.0, 1.0, 225.0 / 255.0, 1.0),
                width: StrokeWidth::Scaled(2.5),
            },
        }
    }
}

impl OutlineStyle {
    const fn stroke(&self, kind: StrokeKind) -> Stroke {
        match kind {
            StrokeKind::Normal => self.normal,
            StrokeKind::HighContrastOuter => self.high_contrast_outer,
            StrokeKind::HighContrastInner => self.high_contrast_inner,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub color: Srgba,
    pub width: StrokeWidth,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrokeWidth {
    Pixels(f32),
    Scaled(f32),
}

pub struct OutlineRenderPlugin;

impl Plugin for OutlineRenderPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<RenderFramePlugin>() {
            app.add_plugins(RenderFramePlugin);
        }
        if !app.is_plugin_added::<RenderLayoutPlugin>() {
            app.add_plugins(RenderLayoutPlugin);
        }
        embedded_asset!(app, "shaders/block_outline.wesl");
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<OutlineList>()
            .add_systems(RenderStartup, init_outlines)
            .add_systems(ExtractSchedule, extract_outlines.run_if(outlines_changed))
            .add_systems(
                Render,
                prepare_outlines
                    .in_set(RenderSystems::Prepare)
                    .after(WorldFrameViewSystems)
                    .run_if(resource_exists::<OutlinePass>)
                    .run_if(outlines_listed),
            )
            .add_systems(
                Core3d,
                draw_overlay
                    .in_set(WorldPass::Overlay)
                    .before(draw_world_text),
            );
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct OutlineSegment {
    start: [f32; 3],
    end: [f32; 3],
}

struct OutlineRecord {
    entity: Entity,
    origin: BlockPos,
    surface: OutlineSurface,
    style: OutlineStyle,
    segments: Range<u32>,
}

impl OutlineRecord {
    fn stroke(&self, kind: StrokeKind) -> OutlineStroke {
        let Stroke { color, width } = self.style.stroke(kind);
        let (width, is_scaled) = match width {
            StrokeWidth::Pixels(width) => (width, 0),
            StrokeWidth::Scaled(width) => (width, 1),
        };
        OutlineStroke {
            color: color.to_f32_array(),
            block: self.origin.to_array(),
            width,
            is_scaled,
            ..default()
        }
    }

    fn edge_bytes(&self) -> Range<u64> {
        u64::from(self.segments.start) * SEGMENT_BYTES..u64::from(self.segments.end) * SEGMENT_BYTES
    }
}

#[derive(Resource, Default)]
struct OutlineList {
    records: Vec<OutlineRecord>,
    segments: Vec<OutlineSegment>,
    edge_revision: u64,
    stroke_revision: u64,
}

impl OutlineList {
    fn repack<'a>(&mut self, outlines: impl Iterator<Item = OutlineItem<'a>>) {
        self.records.clear();
        self.segments.clear();
        for (entity, outline, style, visibility) in outlines {
            let start = self.segments.len() as u32;
            if visibility.get() {
                self.segments
                    .extend(outline.edges.iter().map(|edge| OutlineSegment {
                        start: edge.start,
                        end: edge.end,
                    }));
            }
            self.records.push(OutlineRecord {
                entity,
                origin: outline.origin,
                surface: outline.surface,
                style: *style,
                segments: start..self.segments.len() as u32,
            });
        }
        self.records.sort_unstable_by_key(|record| record.entity);
        self.edge_revision = self.edge_revision.wrapping_add(1);
        self.stroke_revision = self.stroke_revision.wrapping_add(1);
    }

    fn restyle(&mut self, entity: Entity, style: OutlineStyle) {
        if let Ok(index) = self
            .records
            .binary_search_by_key(&entity, |record| record.entity)
            && let Some(record) = self.records.get_mut(index)
        {
            record.style = style;
            self.stroke_revision = self.stroke_revision.wrapping_add(1);
        }
    }

    fn draws_in(&self, stage: OutlineStage, look: Look) -> bool {
        self.records
            .iter()
            .any(|record| !record.segments.is_empty() && look.stage(record.surface) == stage)
    }
}

type OutlineData = (
    Entity,
    Ref<'static, Outline>,
    Ref<'static, OutlineStyle>,
    Ref<'static, InheritedVisibility>,
);

type OutlineItem<'a> = (
    Entity,
    Ref<'a, Outline>,
    Ref<'a, OutlineStyle>,
    Ref<'a, InheritedVisibility>,
);

type ChangedOutline = (
    With<Outline>,
    Or<(
        Changed<Outline>,
        Changed<OutlineStyle>,
        Changed<InheritedVisibility>,
    )>,
);

fn outlines_changed(
    changed: Extract<Query<(), ChangedOutline>>,
    outlines: Extract<Query<OutlineData>>,
    list: Res<OutlineList>,
) -> bool {
    outlines.iter().len() != list.records.len() || !changed.is_empty()
}

fn extract_outlines(outlines: Extract<Query<OutlineData>>, mut list: ResMut<OutlineList>) {
    let moved = outlines
        .iter()
        .any(|(_, outline, _, visibility)| outline.is_changed() || visibility.is_changed());
    if moved || outlines.iter().len() != list.records.len() {
        list.repack(outlines.iter());
        return;
    }
    for (entity, _, style, _) in &outlines {
        if style.is_changed() {
            list.restyle(entity, *style);
        }
    }
}

fn outlines_listed(list: Res<OutlineList>) -> bool {
    !list.segments.is_empty()
}

#[derive(Clone, Copy)]
enum StrokeKind {
    Normal,
    HighContrastOuter,
    HighContrastInner,
}

impl StrokeKind {
    const ALL: [Self; 3] = [
        Self::Normal,
        Self::HighContrastOuter,
        Self::HighContrastInner,
    ];
}

#[derive(Clone, Copy, PartialEq)]
enum OutlineStage {
    Overlay,
    Translucent,
}

#[derive(Clone, Copy)]
enum Look {
    Normal,
    HighContrast,
}

impl Look {
    const fn strokes(self) -> &'static [StrokeKind] {
        match self {
            Self::Normal => &[StrokeKind::Normal],
            Self::HighContrast => &[StrokeKind::HighContrastOuter, StrokeKind::HighContrastInner],
        }
    }

    const fn stage(self, surface: OutlineSurface) -> OutlineStage {
        match (self, surface) {
            (Self::Normal, OutlineSurface::Translucent) => OutlineStage::Translucent,
            (Self::Normal, OutlineSurface::Solid) | (Self::HighContrast, _) => {
                OutlineStage::Overlay
            }
        }
    }
}

struct StrokeBuffer {
    buffer: Buffer,
    group: BindGroup,
}

#[derive(Resource)]
struct OutlinePass {
    view_layout: BindGroupLayoutDescriptor,
    depth_write: CachedRenderPipelineId,
    no_depth_write: CachedRenderPipelineId,
    inner: CachedRenderPipelineId,
    frame: Buffer,
    edges: Option<Buffer>,
    edge_revision: Option<u64>,
    strokes: Option<StrokeBuffer>,
    stroke_revision: Option<u64>,
    stroke_stride: u32,
    stroke_bytes: Vec<u8>,
}

impl OutlinePass {
    const fn pipeline(
        &self,
        kind: StrokeKind,
        transparency: ImprovedTransparency,
    ) -> CachedRenderPipelineId {
        match kind {
            StrokeKind::Normal if transparency.0 => self.no_depth_write,
            StrokeKind::Normal | StrokeKind::HighContrastOuter => self.depth_write,
            StrokeKind::HighContrastInner => self.inner,
        }
    }

    fn upload_edges(&mut self, list: &OutlineList, device: &RenderDevice, queue: &RenderQueue) {
        if self.edge_revision == Some(list.edge_revision) {
            return;
        }
        self.edge_revision = Some(list.edge_revision);
        let bytes: &[u8] = bytemuck::cast_slice(list.segments.as_slice());
        let len = bytes.len() as u64;
        if self.edges.as_ref().is_none_or(|edges| edges.size() < len) {
            self.edges = Some(roomy_buffer(
                "block outline edges",
                BufferUsages::VERTEX,
                len,
                device,
            ));
        }
        if let Some(edges) = &self.edges {
            queue.write_buffer(edges, 0, bytes);
        }
    }

    fn upload_strokes(
        &mut self,
        list: &OutlineList,
        device: &RenderDevice,
        queue: &RenderQueue,
        cache: &PipelineCache,
    ) {
        if self.stroke_revision == Some(list.stroke_revision) {
            return;
        }
        self.stroke_revision = Some(list.stroke_revision);
        self.stroke_bytes.clear();
        for record in &list.records {
            for kind in StrokeKind::ALL {
                let end = self.stroke_bytes.len() + self.stroke_stride as usize;
                self.stroke_bytes
                    .extend_from_slice(bytemuck::bytes_of(&record.stroke(kind)));
                self.stroke_bytes.resize(end, 0);
            }
        }
        let len = self.stroke_bytes.len() as u64;
        if self
            .strokes
            .as_ref()
            .is_none_or(|strokes| strokes.buffer.size() < len)
        {
            let buffer = roomy_buffer("block outline strokes", BufferUsages::UNIFORM, len, device);
            let group = device.create_bind_group(
                "block outline",
                &cache.get_bind_group_layout(&self.view_layout),
                &BlockOutlineViewEntries {
                    frame: &self.frame,
                    stroke: &buffer,
                }
                .entries(),
            );
            self.strokes = Some(StrokeBuffer { buffer, group });
        }
        if let Some(strokes) = &self.strokes {
            queue.write_buffer(&strokes.buffer, 0, &self.stroke_bytes);
        }
    }
}

fn roomy_buffer(label: &str, usage: BufferUsages, len: u64, device: &RenderDevice) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: (len * 2).next_power_of_two(),
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[derive(SystemParam)]
pub(crate) struct OutlineDraws<'w> {
    pass: Option<Res<'w, OutlinePass>>,
    list: Option<Res<'w, OutlineList>>,
    high_contrast: Option<Res<'w, HighContrastBlockOutline>>,
    improved_transparency: Option<Res<'w, ImprovedTransparency>>,
    cache: Res<'w, PipelineCache>,
}

impl OutlineDraws<'_> {
    fn look(&self) -> Look {
        if self.high_contrast.as_deref().is_some_and(|flag| flag.0) {
            Look::HighContrast
        } else {
            Look::Normal
        }
    }

    fn draws_overlay(&self) -> bool {
        self.list
            .as_deref()
            .is_some_and(|list| list.draws_in(OutlineStage::Overlay, self.look()))
    }

    pub(crate) fn draw_translucent<'pass>(&'pass self, render: &mut TrackedRenderPass<'pass>) {
        self.draw(OutlineStage::Translucent, render);
    }

    fn draw<'pass>(&'pass self, stage: OutlineStage, render: &mut TrackedRenderPass<'pass>) {
        let (Some(pass), Some(list)) = (self.pass.as_deref(), self.list.as_deref()) else {
            return;
        };
        let look = self.look();
        let (Some(edges), Some(strokes)) = (&pass.edges, &pass.strokes) else {
            return;
        };
        if !list.draws_in(stage, look) {
            return;
        }
        let transparency = self
            .improved_transparency
            .as_deref()
            .copied()
            .unwrap_or_default();
        for &kind in look.strokes() {
            let Some(pipeline) = self
                .cache
                .get_render_pipeline(pass.pipeline(kind, transparency))
            else {
                continue;
            };
            render.set_render_pipeline(pipeline);
            for (outline, record) in list.records.iter().enumerate() {
                if record.segments.is_empty() || look.stage(record.surface) != stage {
                    continue;
                }
                let slot = outline * StrokeKind::ALL.len() + kind as usize;
                render.set_bind_group(0, &strokes.group, &[slot as u32 * pass.stroke_stride]);
                render.set_vertex_buffer(0, edges.slice(record.edge_bytes()));
                render.draw(0..6, 0..record.segments.len() as u32);
            }
        }
    }
}

fn init_outlines(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
) {
    let view_layout = BlockOutlineViewEntries::layout();
    let shader = asset_server.load("embedded://mcrs_minecraft_render/shaders/block_outline.wesl");
    let queue = |label, depth_write, bias| {
        queue_pipeline(label, &view_layout, &shader, &cache, depth_write, bias)
    };
    let depth_write = queue(
        "block outline",
        DepthWrite::Enabled,
        DepthBiasState::default(),
    );
    let no_depth_write = queue(
        "block outline without depth write",
        DepthWrite::Disabled,
        DepthBiasState::default(),
    );
    let inner = queue(
        "block outline inner",
        DepthWrite::Enabled,
        DepthBiasState {
            constant: 1,
            slope_scale: 1.0,
            clamp: 0.0,
        },
    );
    commands.insert_resource(OutlinePass {
        view_layout,
        depth_write,
        no_depth_write,
        inner,
        frame: uniform_buffer("block outline frame", OUTLINE_FRAME_SIZE, &device),
        edges: None,
        edge_revision: None,
        strokes: None,
        stroke_revision: None,
        stroke_stride: align_to(
            OUTLINE_STROKE_SIZE as u32,
            device.limits().min_uniform_buffer_offset_alignment,
        ),
        stroke_bytes: Vec::new(),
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
        Some(BlendState::ALPHA_BLENDING),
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

fn prepare_outlines(
    mut pass: ResMut<OutlinePass>,
    list: Res<OutlineList>,
    frame_view: Option<Res<WorldFrameView>>,
    fog: Option<Res<WorldFog>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
) {
    pass.upload_edges(&list, &device, &queue);
    pass.upload_strokes(&list, &device, &queue, &cache);
    let Some(WorldFrameView(view)) = frame_view.as_deref() else {
        return;
    };
    let fog = fog.as_deref().copied().unwrap_or_default();
    let frame = OutlineFrame {
        view_from_relative: view.view_from_relative.to_cols_array(),
        clip_from_view: view.clip_from_view.to_cols_array(),
        fog_color: [fog.color[0], fog.color[1], fog.color[2], 1.0],
        viewport: view.viewport.to_array(),
        fog_environmental: fog.environmental.to_array(),
        fog_render_distance: fog.render_distance.to_array(),
        camera_offset: view.camera_offset.to_array(),
        section: view.camera_section.to_array(),
        is_ortho: u32::from(view.clip_from_view.w_axis.w == 1.0),
        ..default()
    };
    queue.write_buffer(&pass.frame, 0, bytemuck::bytes_of(&frame));
}

fn draw_overlay(
    view: ViewQuery<&ViewDepthStencilTexture>,
    frame: Option<Res<DeferredFrame>>,
    draws: OutlineDraws,
    timestamps: Res<PassTimestamps>,
    mut ctx: RenderContext,
) {
    let Some(frame) = frame.filter(|_| draws.draws_overlay()) else {
        return;
    };
    let depth = view.into_inner();
    let color_attachments = [Some(loaded(&frame.world))];
    let mut render = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("block outline"),
        color_attachments: &color_attachments,
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: timestamps.render(PassSlot::BlockOutline),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    draws.draw(OutlineStage::Overlay, &mut render);
}
