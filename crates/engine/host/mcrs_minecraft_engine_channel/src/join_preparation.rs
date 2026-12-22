use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_dimension_key::registry_keys::Dimension as DimensionKey;
use mcrs_minecraft_engine_entity::{Rotation, Transform};
use mcrs_minecraft_engine_session::PlayerSession;
use mcrs_minecraft_resource::ResourceKeyBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JoinPose {
    At(Transform),
    Facing(Rotation),
}

impl JoinPose {
    #[must_use]
    pub fn rotation(self) -> Rotation {
        match self {
            Self::At(at) => at.rotation,
            Self::Facing(rotation) => rotation,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct PrepareJoin {
    pub session: PlayerSession,
    pub pose: JoinPose,
}

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinPrepared {
    pub dim: Entity,
    pub session: PlayerSession,
}

#[derive(Message, Clone, Debug)]
pub struct JoinRequested {
    pub saved_dimension: Option<ResourceKeyBuf<DimensionKey>>,
    pub join: PrepareJoin,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct JoinPlaced {
    pub dim: Entity,
    pub join: PrepareJoin,
}
