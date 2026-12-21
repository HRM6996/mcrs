use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_mob_effect::EffectChange;

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EffectChanged {
    pub(crate) target: Entity,
    pub(crate) change: EffectChange,
}
