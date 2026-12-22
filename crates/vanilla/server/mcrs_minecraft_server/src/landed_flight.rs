use bevy_app::{App, Plugin, Update};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::{Changed, Local, Populated, Res, Single, With};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::schedule::common_conditions::resource_exists;
use mcrs_minecraft_collision_query::{NoBodies, Scratch, View};
use mcrs_minecraft_collision_table::BlockWorld;
use mcrs_minecraft_collision_world::QueryEntity;
use mcrs_minecraft_engine_dimension::Dimension;
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob::PhysicsTables;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player_flow::InboundPlayerSpawnSet;
use mcrs_minecraft_engine_player_state::{ListedGameMode, ShiftKey, player_scale};
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_engine_shared::PlayerFlying;
use mcrs_minecraft_entity_key::EntityUuid;
use mcrs_minecraft_game_mode::PlayerGameMode;
use mcrs_minecraft_player_tick::near_ground;
use mcrs_minecraft_pose::Pose;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LandedFlightPlugin;

impl Plugin for LandedFlightPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            stop_flight_near_ground
                .run_if(resource_exists::<PhysicsTables>)
                .before(InboundPlayerSpawnSet),
        );
    }
}

fn stop_flight_near_ground(
    dimension: Single<Entity, With<Dimension>>,
    world: WorldView,
    tables: Res<PhysicsTables>,
    mut players: Populated<
        (
            &Transform,
            &ShiftKey,
            &Pose,
            &PlayerGameMode,
            &ListedGameMode,
            Option<&Attributes>,
            &mut PlayerFlying,
        ),
        (With<Player>, Changed<PlayerGameMode>),
    >,
    mut scratch: Local<Scratch>,
) {
    let Some(blocks) = world.get(*dimension) else {
        return;
    };
    let block_world = BlockWorld {
        blocks: &blocks,
        table: tables.collision(),
    };
    let view = View::new(&block_world, &NoBodies, tables.tables());
    for (transform, &ShiftKey(shift), pose, mode, listed, attributes, mut flying) in &mut players {
        if !flying.0 || mode.0 == listed.0 || mode.always_flies() {
            continue;
        }
        let entity = QueryEntity {
            key: EntityUuid::default(),
            position: transform.translation,
            fall_distance: 0.0,
            shift,
            powder_snow_solid: false,
            walks_on_powder_snow: false,
        };
        let dimensions = pose.player_dimensions().scaled(player_scale(attributes));
        if near_ground(view, &entity, dimensions, &mut scratch) {
            flying.set_if_neq(PlayerFlying(false));
        }
    }
}
