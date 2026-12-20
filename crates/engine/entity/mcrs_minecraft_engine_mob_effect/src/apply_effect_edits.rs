use alloc::vec::Vec;
use bevy_ecs::entity::{Entity, EntityHashMap};
use bevy_ecs::message::{MessageReader, MessageWriter};
use bevy_ecs::query::{Or, With};
use bevy_ecs::system::{Commands, Local, Query, Res};
use mcrs_minecraft_engine_entity::Player;
use mcrs_minecraft_engine_mob::Mob;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_type_key::entity_type_tag_keys;
use mcrs_minecraft_mob_effect::{ActiveEffects, EffectChange};
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_resource::{Registered, TagKey};

use crate::effect_changed::EffectChanged;
use crate::effect_edit::{EffectAction, EffectEdit};

type Targets<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static EntityType>,
        Option<&'static mut ActiveEffects>,
    ),
    Or<(With<Mob>, With<Player>)>,
>;

#[derive(Default)]
pub(crate) struct EditScratch {
    changes: Vec<EffectChange>,
    touched: Vec<Entity>,
    fresh: EntityHashMap<ActiveEffects>,
}

pub(crate) fn apply_effect_edits(
    mut edits: MessageReader<EffectEdit>,
    mut changed: MessageWriter<EffectChanged>,
    mut targets: Targets,
    registries: Option<Res<CurrentRegistries>>,
    mut scratch: Local<EditScratch>,
    mut commands: Commands,
) {
    let EditScratch {
        changes,
        touched,
        fresh,
    } = &mut *scratch;
    for edit in edits.read() {
        let Ok((entity_type, effects)) = targets.get_mut(edit.target) else {
            continue;
        };
        let entity_type = entity_type.copied();
        let admits = |kind| !immune(registries.as_deref(), entity_type, kind);
        if let Some(mut effects) = effects {
            apply(&mut effects, &edit.action, admits, changes);
            touched.push(edit.target);
        } else {
            let held = if matches!(edit.action, EffectAction::Add(_)) {
                Some(fresh.entry(edit.target).or_default())
            } else {
                fresh.get_mut(&edit.target)
            };
            if let Some(effects) = held {
                apply(effects, &edit.action, admits, changes);
            }
        }
        publish(edit.target, changes, &mut changed);
    }
    for entity in touched.drain(..) {
        if targets
            .get(entity)
            .is_ok_and(|(_, effects)| effects.is_some_and(ActiveEffects::is_empty))
        {
            commands.entity(entity).remove::<ActiveEffects>();
        }
    }
    for (entity, effects) in fresh.drain() {
        if !effects.is_empty() {
            commands.entity(entity).insert(effects);
        }
    }
}

fn apply(
    effects: &mut ActiveEffects,
    action: &EffectAction,
    admits: impl Fn(MobEffect) -> bool,
    changes: &mut Vec<EffectChange>,
) {
    let _ = match action {
        EffectAction::Add(effect) => effects.add(effect.clone(), admits, changes),
        EffectAction::Remove(kind) => effects.remove(*kind, changes),
        EffectAction::Clear => effects.clear(changes),
    };
}

pub(crate) fn publish(
    target: Entity,
    changes: &mut Vec<EffectChange>,
    changed: &mut MessageWriter<EffectChanged>,
) {
    changed.write_batch(
        changes
            .drain(..)
            .map(|change| EffectChanged { target, change }),
    );
}

fn immune(
    registries: Option<&CurrentRegistries>,
    entity_type: Option<EntityType>,
    kind: MobEffect,
) -> bool {
    let (Some(registries), Some(entity_type), Some(tag)) =
        (registries, entity_type, immunity_tag(kind))
    else {
        return false;
    };
    let Some(tags) = registries.tags::<EntityType>() else {
        return false;
    };
    let Some(tag) = tags.id(tag) else {
        return false;
    };
    let Some(id) = registries.id_of(EntityType::REGISTRY.location(), entity_type.location()) else {
        return false;
    };
    tags.members(tag).any(|member| member.number() == id)
}

fn immunity_tag(kind: MobEffect) -> Option<TagKey<'static, EntityType>> {
    match kind {
        MobEffect::Poison => Some(entity_type_tag_keys::IMMUNE_TO_POISON),
        MobEffect::Wither => Some(entity_type_tag_keys::IMMUNE_TO_WITHER),
        MobEffect::Regeneration => Some(entity_type_tag_keys::IMMUNE_TO_REGENERATION),
        MobEffect::Weakness => Some(entity_type_tag_keys::IMMUNE_TO_WEAKNESS),
        MobEffect::Freezing => Some(entity_type_tag_keys::IMMUNE_TO_FREEZING),
        MobEffect::Infested => Some(entity_type_tag_keys::IMMUNE_TO_INFESTED),
        MobEffect::Oozing => Some(entity_type_tag_keys::IMMUNE_TO_OOZING),
        _ => None,
    }
}
