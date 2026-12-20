use bevy::prelude::*;
use mcrs_minecraft_dimension_key::registry_keys::{Dimension, DimensionType};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_game_mode::GameMode;
use mcrs_minecraft_protocol::table::Row;
use mcrs_minecraft_protocol::{Encode, VarInt};
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundLogin;
use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
use mcrs_minecraft_resource::ResourceKeyBuf;
use mcrs_minecraft_resource_id::Id;

pub(crate) fn receive<P: Encode + Row>(app: &mut App, connection: Entity, packet: &P) {
    let mut bytes = Vec::new();
    packet.encode(&mut bytes).unwrap();
    app.world_mut()
        .trigger(Received::<P>::new(connection, bytes.into()));
    app.world_mut().flush();
}

pub(crate) fn login(app: &mut App, connection: Entity, dimension: ResourceKeyBuf<Dimension>) {
    let packet = ClientboundLogin {
        player_id: 1,
        hardcore: false,
        dimensions: vec![dimension.clone()],
        max_players: VarInt(1),
        chunk_radius: VarInt(8),
        simulation_distance: VarInt(8),
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        player_spawn_info: PlayerSpawnInfo::new(
            Id::<DimensionType>::checked(0, 4).unwrap(),
            dimension,
            GameMode::Survival,
        ),
        online_mode: false,
        enforces_secure_chat: false,
    };
    receive(app, connection, &packet);
}
