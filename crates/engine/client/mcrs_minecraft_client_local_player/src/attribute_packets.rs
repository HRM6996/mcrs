use bevy::prelude::*;
use mcrs_minecraft_engine_mob_attributes::{AttributeEdit, AttributeEditKind};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundUpdateAttributes;

use mcrs_minecraft_client_player::Sprint;
use mcrs_minecraft_client_session::{JoinedGame, LocalPlayerSpawned, Player};

pub(crate) fn clear_modifiers(
    event: On<LocalPlayerSpawned>,
    mut edits: MessageWriter<AttributeEdit>,
) {
    if !event.kept.keeps_attribute_modifiers() {
        edits.write(AttributeEdit {
            target: event.entity,
            kind: AttributeEditKind::ClearModifiers,
        });
    }
}

pub(crate) fn reset_sprint(event: On<LocalPlayerSpawned>, mut sprint: Query<&mut Sprint>) {
    if !event.kept.keeps_entity_data()
        && let Ok(mut sprint) = sprint.get_mut(event.entity)
    {
        sprint.set_if_neq(Sprint::default());
    }
}

pub(crate) fn on_update_attributes(
    event: On<Received<ClientboundUpdateAttributes<'static>>>,
    connections: Query<&JoinedGame>,
    player: Query<Entity, With<LocalPlayer>>,
    mut edits: MessageWriter<AttributeEdit>,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let own = connections
        .get(event.entity)
        .is_ok_and(|joined| joined.player_id == packet.entity_id.0);
    if !own {
        return;
    }
    let Ok(player) = player.single() else {
        return;
    };
    for edit in AttributeEdit::replacements(player, &packet.attributes) {
        match edit {
            Ok(edit) => {
                edits.write(edit);
            }
            Err(error) => {
                warn!(%error, "the server sent an attribute entry that the client skips");
            }
        }
    }
}
