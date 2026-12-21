use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::schedule::common_conditions::resource_exists_and_changed;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use mcrs_minecraft_engine_damage::DamageSet;
use mcrs_minecraft_engine_tick::{TickSet, tick_runs_normally};
use mcrs_minecraft_registries::CurrentRegistries;

use crate::drown_damage_type::{DrownDamageType, find_drown_damage_type};
use crate::drowning::tick_player_air;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DrowningSet;

#[derive(Clone, Copy, Debug, Default)]
pub struct DrowningPlugin;

impl Plugin for DrowningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DrownDamageType>().add_systems(
            FixedUpdate,
            (
                find_drown_damage_type
                    .run_if(resource_exists_and_changed::<CurrentRegistries>)
                    .in_set(TickSet::DomainInput),
                tick_player_air
                    .run_if(tick_runs_normally)
                    .in_set(DamageSet::Collect)
                    .in_set(DrowningSet),
            ),
        );
    }
}
