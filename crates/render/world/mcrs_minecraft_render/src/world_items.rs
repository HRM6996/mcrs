use std::num::NonZeroU64;

use bevy::asset::embedded_asset;
use bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT;
use bevy::core_pipeline::schedule::Core3d;
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d_array, uniform_buffer_sized,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::view::ViewDepthStencilTexture;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;
use mcrs_minecraft_mesh_format::face_shade;
use mcrs_minecraft_render_deferred::{ColorLoad, DeferredFrame};
use mcrs_minecraft_render_format::{DEPTH_COMPARE, GBUFFER_FORMATS};
use mcrs_minecraft_render_frame::{
    PassSlot, PassTimestamps, RenderPath, TerrainShade, WorldFrameView, WorldFrameViewSystems,
    WorldPass, uniform_buffer,
};
use mcrs_minecraft_render_sprites::{Sprites, SpritesSystems, Words, world_shader_defs};

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct WorldItemVertex {
    pub block: [i32; 3],
    pub offset: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
    pub light: [f32; 2],
    pub sprite: u32,
}

#[derive(Resource, Default)]
pub struct WorldItems {
    pub vertices: Vec<WorldItemVertex>,
    pub revision: u64,
}

impl WorldItems {
    pub fn clear(&mut self) {
        if !self.vertices.is_empty() {
            self.vertices.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn replace(&mut self, vertices: &[WorldItemVertex]) {
        if self.vertices != vertices {
            self.vertices.clear();
            self.vertices.extend_from_slice(vertices);
            self.revision = self.revision.wrapping_add(1);
        }
    }
}

#[derive(Resource, Default)]
struct ExtractedWorldItems {
    vertices: Vec<WorldItemVertex>,
    revision: u64,
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct WorldItemsFrame {
    clip_from_relative: [f32; 16],
    section: [i32; 3],
    shade_table: u32,
    camera_offset: [f32; 3],
    _pad: u32,
}

const FRAME_BYTES: u64 = size_of::<WorldItemsFrame>() as u64;
const VERTEX_BYTES: u64 = size_of::<WorldItemVertex>() as u64;

pub(crate) struct WorldItemsPlugin;

impl Plugin for WorldItemsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/world_items.wesl");
        app.init_resource::<WorldItems>();
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<ExtractedWorldItems>()
            .add_systems(
                ExtractSchedule,
                extract_world_items.run_if(world_items_extract_due),
            )
            .add_systems(RenderStartup, init_world_items)
            .add_systems(
                Render,
                (
                    prepare_world_items
                        .in_set(RenderSystems::Prepare)
                        .after(WorldFrameViewSystems)
                        .after(SpritesSystems)
                        .run_if(resource_exists::<WorldItemsPass>),
                    prepare_world_items_bind_group
                        .in_set(RenderSystems::PrepareBindGroups)
                        .after(SpritesSystems)
                        .run_if(resource_exists::<WorldItemsPass>)
                        .run_if(resource_exists::<Sprites>),
                ),
            )
            .add_systems(
                Core3d,
                draw_world_items
                    .in_set(WorldPass::Entities)
                    .run_if(resource_exists::<WorldItemsPass>),
            );
    }
}

#[cfg_attr(mcrs_lint, mcrs::event_condition)]
fn world_items_extract_due(main: Res<MainWorld>, extracted: Res<ExtractedWorldItems>) -> bool {
    main.get_resource::<WorldItems>()
        .is_some_and(|items| items.revision != extracted.revision)
}

fn extract_world_items(main: Res<MainWorld>, mut extracted: ResMut<ExtractedWorldItems>) {
    let Some(items) = main.get_resource::<WorldItems>() else {
        return;
    };
    if extracted.revision == items.revision {
        return;
    }
    extracted.vertices.clear();
    extracted.vertices.extend_from_slice(&items.vertices);
    extracted.revision = items.revision;
}

#[derive(Resource)]
struct WorldItemsPass {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedRenderPipelineId,
    frame_buffer: Buffer,
    buffer: Option<Buffer>,
    capacity: u64,
    revision: Option<u64>,
    count: u32,
    atlas_key: Option<[TextureId; 4]>,
    bind_group: Option<BindGroup>,
}

fn vertex_buffer_layout() -> VertexBufferLayout {
    VertexBufferLayout {
        array_stride: VERTEX_BYTES,
        step_mode: VertexStepMode::Vertex,
        attributes: vec![
            VertexAttribute {
                format: VertexFormat::Sint32x3,
                offset: 0,
                shader_location: 0,
            },
            VertexAttribute {
                format: VertexFormat::Float32x3,
                offset: 12,
                shader_location: 1,
            },
            VertexAttribute {
                format: VertexFormat::Float32x3,
                offset: 24,
                shader_location: 2,
            },
            VertexAttribute {
                format: VertexFormat::Float32x2,
                offset: 36,
                shader_location: 3,
            },
            VertexAttribute {
                format: VertexFormat::Float32x3,
                offset: 44,
                shader_location: 4,
            },
            VertexAttribute {
                format: VertexFormat::Float32x2,
                offset: 56,
                shader_location: 5,
            },
            VertexAttribute {
                format: VertexFormat::Uint32,
                offset: 64,
                shader_location: 6,
            },
        ],
    }
}

fn init_world_items(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    path: Res<RenderPath>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "world items",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer_sized(false, NonZeroU64::new(FRAME_BYTES)),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                Words::layout(*path),
                Words::layout(*path),
            ),
        ),
    );
    let shader: Handle<Shader> =
        asset_server.load("embedded://mcrs_minecraft_render/shaders/world_items.wesl");
    let defs = world_shader_defs(*path);
    let targets = GBUFFER_FORMATS
        .map(|format| {
            Some(ColorTargetState {
                format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })
        })
        .into();
    let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("world items".into()),
        layout: vec![layout.clone()],
        vertex: VertexState {
            shader: shader.clone(),
            shader_defs: defs.clone(),
            entry_point: Some("vertex".into()),
            buffers: vec![vertex_buffer_layout()],
            ..default()
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..default()
        },
        depth_stencil: Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: default(),
            bias: default(),
        }),
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            shader,
            shader_defs: defs,
            entry_point: Some("fragment".into()),
            targets,
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(WorldItemsPass {
        layout,
        pipeline,
        frame_buffer: uniform_buffer("world items frame", FRAME_BYTES, &device),
        buffer: None,
        capacity: 0,
        revision: None,
        count: 0,
        atlas_key: None,
        bind_group: None,
    });
}

fn prepare_world_items(
    mut pass: ResMut<WorldItemsPass>,
    extracted: Res<ExtractedWorldItems>,
    frame_view: Option<Res<WorldFrameView>>,
    shade: Option<Res<TerrainShade>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if pass.revision != Some(extracted.revision) {
        pass.revision = Some(extracted.revision);
        pass.count = extracted.vertices.len() as u32;
        let bytes: &[u8] = bytemuck::cast_slice(extracted.vertices.as_slice());
        if !bytes.is_empty() {
            if pass.buffer.is_none() || pass.capacity < bytes.len() as u64 {
                let capacity = (bytes.len() as u64 * 2).next_power_of_two();
                pass.buffer = Some(device.create_buffer(&BufferDescriptor {
                    label: Some("world items vertices"),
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
    if pass.count > 0
        && let Some(WorldFrameView(view)) = frame_view.as_deref()
    {
        let shade_table = shade.map_or(0, |shade| face_shade::shader_index(shade.0));
        queue.write_buffer(
            &pass.frame_buffer,
            0,
            bytemuck::bytes_of(&WorldItemsFrame {
                clip_from_relative: view.clip_from_relative.to_cols_array(),
                section: view.camera_section.to_array(),
                shade_table,
                camera_offset: view.camera_offset.to_array(),
                _pad: 0,
            }),
        );
    }
}

fn prepare_world_items_bind_group(
    mut pass: ResMut<WorldItemsPass>,
    sprites: Res<Sprites>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let key = sprites.atlases.each_ref().map(|slot| slot.texture.id());
    if pass.atlas_key == Some(key) && pass.bind_group.is_some() {
        return;
    }
    let bind_group = device.create_bind_group(
        "world items",
        &cache.get_bind_group_layout(&pass.layout),
        &BindGroupEntries::sequential((
            pass.frame_buffer.as_entire_binding(),
            &sprites.atlases[0].view,
            &sprites.atlases[1].view,
            &sprites.atlases[2].view,
            &sprites.atlases[3].view,
            &sprites.atlas_sampler,
            sprites.frames.binding(),
            sprites.table.binding(),
        )),
    );
    pass.atlas_key = Some(key);
    pass.bind_group = Some(bind_group);
}

fn draw_world_items(
    depth: ViewQuery<&ViewDepthStencilTexture>,
    frame: Option<Res<DeferredFrame>>,
    pass: Res<WorldItemsPass>,
    cache: Res<PipelineCache>,
    timestamps: Res<PassTimestamps>,
    mut ctx: RenderContext,
) {
    if pass.count == 0 {
        return;
    }
    let (Some(frame), Some(buffer), Some(bind_group), Some(pipeline)) = (
        frame.as_deref(),
        pass.buffer.as_ref(),
        pass.bind_group.as_ref(),
        cache.get_render_pipeline(pass.pipeline),
    ) else {
        return;
    };
    let depth = depth.into_inner();
    let mut render = frame.gbuffer_pass(
        &mut ctx,
        "world items",
        depth,
        ColorLoad::Keep,
        timestamps.render(PassSlot::WorldItems),
    );
    render.set_render_pipeline(pipeline);
    render.set_bind_group(0, bind_group, &[]);
    render.set_vertex_buffer(0, buffer.slice(..));
    render.draw(0..pass.count, 0..1);
}
