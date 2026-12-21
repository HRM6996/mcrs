use bevy_ecs::{
    change_detection::Tick,
    entity::Entity,
    message::{MessageCursor, Messages},
    resource::Resource,
    system::{Res, ResMut},
};
use glam::DVec3;
use mcrs_minecraft_collision_shape::Aabb;
use mcrs_minecraft_damage::{DamageSource, Knockback};
use mcrs_minecraft_engine_damage::Damaged;
use mcrs_minecraft_entity_key::EntityUuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SweepAttack {
    pub(crate) amount: f32,
    pub(crate) source: DamageSource,
    pub(crate) target_bounds: Aabb,
    pub(crate) attacker_pos: DVec3,
    pub(crate) yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AttackKnockback {
    pub(crate) attacker: Entity,
    pub(crate) attacker_uuid: EntityUuid,
    pub(crate) target: Entity,
    pub(crate) knockback: Knockback,
    pub(crate) sprint_changed: Tick,
    pub(crate) sweep: Option<SweepAttack>,
    pub(crate) add_exhaustion: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SweepKnockback {
    pub(crate) attacker_uuid: EntityUuid,
    pub(crate) target: Entity,
    pub(crate) knockback: Knockback,
}

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct AttackKnockbacks(pub(crate) Vec<AttackKnockback>);

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct SweepKnockbacks(pub(crate) Vec<SweepKnockback>);

#[derive(Resource, Debug, Default)]
pub(crate) struct SweepDamagedCursor(pub(crate) MessageCursor<Damaged>);

#[derive(Resource, Debug, Default)]
pub(crate) struct PrimaryDamagedCursor(pub(crate) MessageCursor<Damaged>);

pub(crate) fn clear_primary_cursor(
    mut cursor: ResMut<PrimaryDamagedCursor>,
    damaged: Res<Messages<Damaged>>,
) {
    cursor.0.clear(&damaged);
}

pub(crate) fn has_attack_knockbacks(knockbacks: Res<AttackKnockbacks>) -> bool {
    !knockbacks.0.is_empty()
}

pub(crate) fn has_sweep_knockbacks(knockbacks: Res<SweepKnockbacks>) -> bool {
    !knockbacks.0.is_empty()
}
