use alloc::vec::Vec;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::Has;
use bevy_ecs::system::{Commands, Local, Query};
use mcrs_minecraft_engine_damage::Dying;
use mcrs_minecraft_engine_entity::Player;
use mcrs_minecraft_mob_effect::{ActiveEffects, EffectChange};

use crate::apply_effect_edits::publish;
use crate::effect_changed::EffectChanged;

pub(crate) fn tick_effects(
    mut entities: Query<(Entity, &mut ActiveEffects, Has<Dying>, Has<Player>)>,
    mut changed: MessageWriter<EffectChanged>,
    mut changes: Local<Vec<EffectChange>>,
    mut commands: Commands,
) {
    for (entity, mut effects, dying, player) in &mut entities {
        if player && dying {
            continue;
        }
        effects.tick(&mut changes);
        publish(entity, &mut changes, &mut changed);
        if effects.is_empty() {
            commands.entity(entity).remove::<ActiveEffects>();
        }
    }
}
