use bevy_app::{App, FixedUpdate, Plugin, Update};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::schedule::common_conditions::any_with_component;
use mcrs_minecraft_client_connection::ConnectionEnded;
use mcrs_minecraft_client_session::{SessionSet, session_boundary};
use mcrs_minecraft_entity_visual::ClientEntityTick;
use mcrs_minecraft_mob_effect::ActiveEffects;
use mcrs_minecraft_protocol_clientbound::clientbound::{ClientboundLogin, ClientboundRespawn};

use crate::receive_effects::{
    drop_player_effects, drop_player_effects_on, on_remove_mob_effect, on_update_mob_effect,
};
use crate::tick_effects::tick_effects;

#[derive(Clone, Copy, Debug, Default)]
pub struct ClientMobEffectPlugin;

impl Plugin for ClientMobEffectPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_update_mob_effect)
            .add_observer(on_remove_mob_effect)
            .add_observer(drop_player_effects_on::<ClientboundLogin>)
            .add_observer(drop_player_effects_on::<ClientboundRespawn>)
            .add_message::<ConnectionEnded>()
            .add_systems(
                FixedUpdate,
                tick_effects
                    .run_if(any_with_component::<ActiveEffects>)
                    .after(ClientEntityTick),
            )
            .add_systems(
                Update,
                drop_player_effects
                    .in_set(SessionSet::Clear)
                    .run_if(session_boundary)
                    .run_if(any_with_component::<ActiveEffects>),
            );
    }
}
