use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::event::{EntityEvent, Event};
use mcrs_minecraft_engine_bus::DisconnectCause;
use mcrs_minecraft_engine_shared::GameProfile;
use mcrs_minecraft_protocol::uuid::Uuid;
use mcrs_minecraft_text::Text;

#[derive(Component, Clone, Copy, Debug)]
pub struct HelloProfileId(pub Uuid);

#[derive(Component, Default, Debug)]
pub struct AwaitingCustomQuery;

#[derive(Clone, Debug, PartialEq)]
pub struct LoginRefusal {
    pub cause: DisconnectCause,
    pub reason: Text,
}

#[derive(EntityEvent, Clone, Debug)]
pub struct Auth {
    pub entity: Entity,
    pub refusal: Option<LoginRefusal>,
    pub defer: bool,
}

#[derive(EntityEvent, Clone, Debug)]
pub struct Login {
    pub entity: Entity,
    pub refusal: Option<LoginRefusal>,
}

#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct Join {
    pub entity: Entity,
}

#[derive(Event, Clone, Debug)]
pub struct Leave {
    pub profile: GameProfile,
}
