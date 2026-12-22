use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_mob_effect::Effect;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct EffectEdit {
    pub target: Entity,
    pub action: EffectAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectAction {
    Add(Effect),
    Remove(MobEffect),
    Clear,
}
