use bevy::asset::embedded_asset;
use bevy::core_pipeline::schedule::Core3d;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResourcePlugin;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

use mcrs_minecraft_render_frame::{WorldFrameViewSystems, WorldPass};

use crate::overlay_state::{BlockOverlay, load_destroy_stages};
use crate::pass::{OverlayPass, draw_block_overlay, init_pass, prepare, prepare_bind_groups};

pub struct BlockOverlayPlugin;

impl Plugin for BlockOverlayPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/block_outline.wgsl");
        embedded_asset!(app, "shaders/block_crack.wgsl");
        app.init_resource::<BlockOverlay>()
            .add_plugins(ExtractResourcePlugin::<BlockOverlay>::default())
            .add_systems(
                Startup,
                load_destroy_stages.run_if(resource_exists::<AssetServer>.and_then(
                    |overlay: Res<BlockOverlay>| overlay.destroy_stages.iter().all(Option::is_none),
                )),
            );
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pass)
            .add_systems(
                Render,
                (
                    prepare
                        .in_set(RenderSystems::Prepare)
                        .after(WorldFrameViewSystems)
                        .run_if(resource_exists::<OverlayPass>)
                        .run_if(resource_exists::<BlockOverlay>),
                    prepare_bind_groups
                        .in_set(RenderSystems::PrepareBindGroups)
                        .run_if(resource_exists::<OverlayPass>)
                        .run_if(resource_exists::<BlockOverlay>),
                ),
            )
            .add_systems(Core3d, draw_block_overlay.in_set(WorldPass::Overlay));
    }
}
