use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_damage::DamageSource;
use mcrs_minecraft_damage::HitReport;

use crate::HitKey;

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Damaged {
    pub target: Entity,
    pub hit: HitKey,
    pub source: DamageSource,
    pub report: HitReport,
}
