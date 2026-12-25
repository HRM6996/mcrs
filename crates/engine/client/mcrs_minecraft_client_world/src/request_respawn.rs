use bevy::prelude::*;
use mcrs_minecraft_client_session::JoinedConnection;
use mcrs_minecraft_protocol::WritePacket;
use mcrs_minecraft_protocol_serverbound::serverbound::{
    ClientCommandAction, ServerboundClientCommand,
};

#[derive(Message, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequestRespawn;

pub(crate) fn send_respawn_requests(
    mut requests: MessageReader<RequestRespawn>,
    connection: Option<Single<JoinedConnection>>,
) {
    let Some(mut connection) = connection.and_then(|connection| connection.into_inner().writer())
    else {
        requests.clear();
        return;
    };
    for RequestRespawn in requests.read() {
        connection.write_packet(&ServerboundClientCommand {
            action: ClientCommandAction::PerformRespawn,
        });
    }
}
