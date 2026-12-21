use bevy::prelude::*;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundGameEvent;
use mcrs_minecraft_protocol_clientbound::game_event::GameEventKind;

use mcrs_minecraft_client_session::{ControlledPlayer, JoinSettings};

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RespawnScreen {
    #[default]
    Shown,
    Immediate,
}

impl RespawnScreen {
    #[must_use]
    pub fn from_settings(settings: &JoinSettings) -> Self {
        if settings.show_death_screen {
            Self::Shown
        } else {
            Self::Immediate
        }
    }
}

pub(crate) fn on_game_event(
    event: On<Received<ClientboundGameEvent>>,
    mut screen: Query<&mut RespawnScreen, With<ControlledPlayer>>,
) {
    if let Some(packet) = event.packet()
        && let GameEventKind::ImmediateRespawn(immediate) = packet.game_event
        && let Ok(mut screen) = screen.single_mut()
    {
        screen.set_if_neq(if immediate {
            RespawnScreen::Immediate
        } else {
            RespawnScreen::Shown
        });
    }
}
