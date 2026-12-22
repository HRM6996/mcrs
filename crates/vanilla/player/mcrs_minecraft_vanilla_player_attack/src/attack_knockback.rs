use bevy_ecs::{change_detection::Tick, entity::Entity, resource::Resource, system::Res};
use mcrs_minecraft_damage::Knockback;
use mcrs_minecraft_engine_damage::HitKey;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AttackHit {
    Primary {
        attacker: Entity,
        sprint_changed: Tick,
        exhaustion: f32,
    },
    Sweep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AttackKnockback {
    pub(crate) key: HitKey,
    pub(crate) knockback: Knockback,
    pub(crate) hit: AttackHit,
}

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct AttackKnockbacks(pub(crate) Vec<AttackKnockback>);

impl AttackKnockbacks {
    pub(crate) fn of(&self, key: HitKey) -> Option<AttackKnockback> {
        let index = self
            .0
            .binary_search_by_key(&key.sequence, |knockback| knockback.key.sequence)
            .ok()?;
        self.0
            .get(index)
            .copied()
            .filter(|knockback| knockback.key == key)
    }
}

pub(crate) fn has_attack_knockbacks(knockbacks: Res<AttackKnockbacks>) -> bool {
    !knockbacks.0.is_empty()
}
