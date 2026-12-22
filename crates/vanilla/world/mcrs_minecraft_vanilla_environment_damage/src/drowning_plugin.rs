use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::schedule::common_conditions::resource_exists_and_changed;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use mcrs_minecraft_engine_damage::{DamagePlugin, DamageSet};
use mcrs_minecraft_engine_tick::TickSet;
use mcrs_minecraft_registries::CurrentRegistries;

use crate::drowning::tick_player_air;
use crate::drowning_types::{DrowningTypes, bake_drowning_types};

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DrowningSet;

#[derive(Clone, Copy, Debug, Default)]
pub struct DrowningPlugin;

impl Plugin for DrowningPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<DamagePlugin>() {
            app.add_plugins(DamagePlugin);
        }
        app.init_resource::<DrowningTypes>().add_systems(
            FixedUpdate,
            (
                bake_drowning_types
                    .run_if(resource_exists_and_changed::<CurrentRegistries>)
                    .in_set(TickSet::DomainInput),
                tick_player_air
                    .in_set(DamageSet::Collect)
                    .in_set(DrowningSet),
            ),
        );
    }
}
