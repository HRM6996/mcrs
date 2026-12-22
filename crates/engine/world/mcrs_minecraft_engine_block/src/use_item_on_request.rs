use bevy_ecs::entity::Entity;
use bevy_ecs::event::{EntityEvent, Event};
use bevy_ecs::message::Message;
use bevy_ecs::observer::On;
use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Query};
use bevy_ecs::world::World;
use bevy_math::Vec3;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_engine_player_state::UnloadedClient;
use mcrs_minecraft_protocol::VarInt;
use mcrs_minecraft_protocol_field::Hand;
use mcrs_minecraft_protocol_serverbound::serverbound::ServerboundUseItemOn;
use mcrs_voxel::BlockPos;

#[derive(Message, EntityEvent, Clone, Copy, Debug)]
pub struct UseItemOnRequest {
    #[event_target]
    pub entity: Entity,
    pub hand: Hand,
    pub block_pos: BlockPos,
    pub face: Direction,
    pub cursor: Vec3,
    pub sequence: VarInt,
    state: UseItemOnState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseItemOnState {
    Open,
    Claimed,
}

#[derive(Event, Debug)]
pub struct UseItemOnCheck {
    request: UseItemOnRequest,
}

impl UseItemOnRequest {
    #[must_use]
    pub fn state(&self) -> UseItemOnState {
        self.state
    }
}

impl UseItemOnCheck {
    #[must_use]
    pub fn request(&self) -> &UseItemOnRequest {
        &self.request
    }

    #[must_use]
    pub fn claim(&mut self) -> bool {
        let open = self.request.state == UseItemOnState::Open;
        if open {
            self.request.state = UseItemOnState::Claimed;
        }
        open
    }
}

pub(crate) fn handle_use_item_on(
    on: On<Received<ServerboundUseItemOn>>,
    players: Query<(), With<UnloadedClient>>,
    mut commands: Commands,
) {
    let Some(p) = on.packet() else {
        return;
    };
    if players.contains(on.entity) {
        return;
    }
    let request = UseItemOnRequest {
        entity: on.entity,
        hand: p.hand,
        block_pos: p.block_pos,
        face: p.face,
        cursor: Vec3::new(p.cursor_x, p.cursor_y, p.cursor_z),
        sequence: p.sequence,
        state: UseItemOnState::Open,
    };
    commands.queue(move |world: &mut World| settle_use(world, request));
}

fn settle_use(world: &mut World, request: UseItemOnRequest) {
    let mut check = UseItemOnCheck { request };
    world.trigger_ref(&mut check);
    world.flush();
    world.write_message(check.request);
    world.trigger(check.request);
}
