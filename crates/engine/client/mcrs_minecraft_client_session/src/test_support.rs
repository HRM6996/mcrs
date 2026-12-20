use bevy::prelude::*;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol::Encode;
use mcrs_minecraft_protocol::table::Row;

pub(crate) fn receive<P: Encode + Row>(app: &mut App, connection: Entity, packet: &P) {
    let mut bytes = Vec::new();
    packet.encode(&mut bytes).unwrap();
    app.world_mut()
        .trigger(Received::<P>::new(connection, bytes.into()));
    app.world_mut().flush();
}
