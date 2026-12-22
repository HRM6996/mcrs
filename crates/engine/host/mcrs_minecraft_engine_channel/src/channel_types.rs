use crate::command_handoff::CommandHandoff;
use crate::join_preparation::PrepareJoin;
use alloc::boxed::Box;
use mcrs_minecraft_engine_player_flow::OrderedPlayer;
use mcrs_minecraft_engine_player_flow::PlayerTransfer;
use mcrs_minecraft_engine_shared::{InboundPlayerDespawn, InboundPlayerSpawn};

#[derive(Debug)]
pub enum ToDim {
    Prepare(PrepareJoin),
    Spawn(InboundPlayerSpawn),
    Despawn(InboundPlayerDespawn),
    Transfer(Box<PlayerTransfer>),
    Order(OrderedPlayer),
    Command(Box<CommandHandoff>),
}
