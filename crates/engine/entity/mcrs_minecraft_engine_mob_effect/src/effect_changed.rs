use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_mob_effect::EffectChange;

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectChanged {
    pub target: Entity,
    pub change: EffectChange,
}
