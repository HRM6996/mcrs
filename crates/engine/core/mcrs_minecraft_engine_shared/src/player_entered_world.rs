use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerEnteredWorld {
    pub player: Entity,
}
