use bevy::input::common_conditions::input_just_pressed;
use bevy::prelude::*;
use mcrs_minecraft_client_terrain::cave::CavePlugin;
use mcrs_minecraft_client_terrain::stream;
use mcrs_minecraft_client_terrain::terrain_debug_entry::TerrainDebugEntryPlugin;

use crate::config;
use crate::vanilla::VanillaAssets;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_entity_view::{
    ClientEntityRenderPlugin, NameTagPlugin, NameTagVisibility, SignTextPlugin,
};
use mcrs_minecraft_client_local_player::BlockCracks;
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_client_world::block_target::Target;
use mcrs_minecraft_client_world::frame_target::{FrameTarget, FrameTargetSystems};
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_gui_hud::HudVisibility;
use mcrs_minecraft_render_overlay::{BlockOverlay, BlockOverlayPlugin, load_destroy_stages};
use mcrs_minecraft_volume::BlockVolume;

pub struct ClientTerrainPlugin(pub config::TerrainLimits);

impl Plugin for ClientTerrainPlugin {
    fn build(&self, app: &mut App) {
        let knobs = config::Knobs::of(app);
        let (budget, uploads, cave) = knobs.terrain(self.0);
        app.add_plugins(mcrs_minecraft_render::TerrainPlugin {
            budget: budget.clone(),
            uploads: uploads.clone(),
        })
        .add_plugins(mcrs_minecraft_render_probe::ProbePlugin {
            heat: knobs.gpu_hot(),
            timestamps: knobs.pass_timestamps(),
        })
        .add_plugins(mcrs_minecraft_gui_render::GuiItemsPlugin)
        .add_plugins(ClientEntityRenderPlugin)
        .add_plugins(BlockOverlayPlugin)
        .add_systems(OnEnter(VanillaAssets::Ready), load_destroy_stages)
        .add_systems(PostUpdate, sync_block_overlay.after(FrameTargetSystems))
        .add_plugins(SignTextPlugin)
        .add_plugins(NameTagPlugin)
        .add_systems(
            Update,
            show_name_tags.run_if(resource_exists_and_changed::<HudVisibility>),
        )
        .insert_resource(mcrs_minecraft_render_terrain::Occlusion(knobs.occlusion()))
        .add_plugins(stream::StreamPlugin::new(
            budget,
            uploads,
            stream::MeshPacing {
                per_frame: knobs.mesh_per_frame(),
                in_flight: knobs.mesh_in_flight(),
            },
            VanillaAssets::Ready,
        ))
        .insert_resource(cave)
        .add_plugins(CavePlugin)
        .add_plugins(TerrainDebugEntryPlugin)
        .add_systems(
            Update,
            (
                toggle_culls.run_if(
                    input_just_pressed(KeyCode::KeyO).or_else(input_just_pressed(KeyCode::F8)),
                ),
                step_debug_view.run_if(input_just_pressed(KeyCode::F10)),
            ),
        );
        #[cfg(not(target_family = "wasm"))]
        app.add_plugins(mcrs_minecraft_client_terrain::title::TitlePanoramaPlugin);
        if let Some(tick) = knobs.frozen_time() {
            app.insert_resource(mcrs_minecraft_render_sprites::PinnedTick(tick));
        }
    }
}

fn show_name_tags(hud: Res<HudVisibility>, mut tags: ResMut<NameTagVisibility>) {
    tags.set_if_neq(match *hud {
        HudVisibility::Shown => NameTagVisibility::Shown,
        HudVisibility::Hidden => NameTagVisibility::Hidden,
    });
}

fn sync_block_overlay(
    player: Option<Single<(&FrameTarget, Option<&PlayerGameMode>), With<Player>>>,
    hud: Option<Res<HudVisibility>>,
    cracks: Option<Res<BlockCracks>>,
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    mut overlay: ResMut<BlockOverlay>,
) {
    let (Some(blocks), Some(store)) = (blocks, store) else {
        return;
    };
    let hud_hidden = hud.is_some_and(|hud| *hud == HudVisibility::Hidden);
    match player {
        Some(player) => {
            let (frame_target, mode) = player.into_inner();
            let mode = mode.map_or(GameMode::Survival, |mode| mode.0);
            let pos = match frame_target.0 {
                Some(Target::Block(hit)) => Some(hit.pos),
                _ => None,
            };
            let state = pos.and_then(|pos| store.block(pos).ok());
            overlay.set_selection_state(pos, state, &blocks.0, mode, hud_hidden);
        }
        None => overlay.set_selection(None, &[], GameMode::Spectator, true),
    }
    if let Some(cracks) = cracks {
        overlay.set_crack_states(
            cracks
                .iter()
                .filter_map(|crack| Some((crack.pos, crack.stage, store.block(crack.pos).ok()?))),
            &blocks.0,
        );
    }
}

fn step_debug_view(
    keys: Res<ButtonInput<KeyCode>>,
    views: Res<mcrs_minecraft_render::DebugViews>,
    mut selected: ResMut<mcrs_minecraft_render::SelectedView>,
) {
    if keys.just_pressed(KeyCode::F10) {
        let back = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        selected.set_if_neq(mcrs_minecraft_render::SelectedView(
            views.step(selected.0, back),
        ));
    }
}

fn toggle_culls(
    keys: Res<ButtonInput<KeyCode>>,
    mut occlusion: ResMut<mcrs_minecraft_render_terrain::Occlusion>,
    mut quad_cull: ResMut<mcrs_minecraft_render_terrain::QuadCull>,
) {
    if keys.just_pressed(KeyCode::KeyO) {
        occlusion.0 = !occlusion.0;
        info!(on = occlusion.0, "occlusion culling");
    }
    if keys.just_pressed(KeyCode::F8) {
        quad_cull.0 = !quad_cull.0;
        info!(on = quad_cull.0, "per-quad culling");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_render::{DebugViews, SelectedView};

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn release(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    #[test]
    fn f10_steps_forward_and_shift_f10_steps_back() {
        let mut views = DebugViews::default();
        let first = views.register("first");
        let second = views.register("second");
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SelectedView>()
            .insert_resource(views)
            .add_systems(
                Update,
                step_debug_view.run_if(input_just_pressed(KeyCode::F10)),
            );
        let selected = |app: &App| app.world().resource::<SelectedView>().0;

        press(&mut app, KeyCode::F10);
        assert_eq!(selected(&app), Some(first));
        release(&mut app, KeyCode::F10);
        press(&mut app, KeyCode::F10);
        assert_eq!(selected(&app), Some(second));
        release(&mut app, KeyCode::F10);
        press(&mut app, KeyCode::F10);
        assert_eq!(selected(&app), None);
        release(&mut app, KeyCode::F10);

        press(&mut app, KeyCode::ShiftLeft);
        press(&mut app, KeyCode::F10);
        assert_eq!(selected(&app), Some(second));
    }
}
