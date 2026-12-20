use bevy::prelude::*;
use mcrs_minecraft_client_session::{LocalPlayer, LocalPlayerSpawned};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetExperience;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Experience {
    pub progress: f32,
    pub level: i32,
    pub total: i32,
}

pub(crate) fn reset_experience(mut player: Query<&mut Experience, With<LocalPlayer>>) {
    if let Ok(mut experience) = player.single_mut() {
        experience.set_if_neq(Experience::default());
    }
}

pub(crate) fn on_set_experience(
    event: On<Received<ClientboundSetExperience>>,
    mut player: Query<&mut Experience, With<LocalPlayer>>,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let Ok(mut experience) = player.single_mut() else {
        return;
    };
    experience.set_if_neq(Experience {
        progress: packet.experience_progress,
        level: packet.experience_level.0,
        total: packet.total_experience.0,
    });
}

pub(crate) fn on_local_player_spawned(
    _: On<LocalPlayerSpawned>,
    player: Query<&mut Experience, With<LocalPlayer>>,
) {
    reset_experience(player);
}
