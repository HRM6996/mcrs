use alloc::vec::Vec;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[relationship(relationship_target = Passengers)]
pub struct Riding(pub Entity);

#[derive(Component, Debug, Default, PartialEq, Eq)]
#[relationship_target(relationship = Riding)]
pub struct Passengers(Vec<Entity>);
