use crate::op_level::op_level_packet;
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload, to};
use mcrs_minecraft_engine_player_state::{LevelInfo, level_info_packets};
use mcrs_minecraft_engine_session::PlayerSession;
use mcrs_minecraft_engine_shared::PlayerOpLevel;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundPlayerAbilities, ClientboundPlayerPosition,
};

pub fn enter_level_packets(
    session: PlayerSession,
    op_level: PlayerOpLevel,
    position: ClientboundPlayerPosition,
    abilities: ClientboundPlayerAbilities,
    level: LevelInfo,
    mut push: impl FnMut(OutboundPlayerPacket),
) {
    push(op_level_packet(session, op_level));
    push(to(session, PacketPayload::PlayerPosition(position)));
    push(to(session, PacketPayload::PlayerAbilities(abilities)));
    level_info_packets(session, level, push);
}
