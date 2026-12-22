use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Populated, Res, ResMut};
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block::eyes_in_water;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_damage::{DamageSource, Hit};
use mcrs_minecraft_engine_block::eye_position;
use mcrs_minecraft_engine_damage::{Dying, Health, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player::PlayerSignal;
use mcrs_minecraft_engine_player_state::{PlayerBody, PlayerFileState};
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_entity_key::{EntityUuid, KeyedStream, WriterKey};
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode};
use mcrs_minecraft_mob_effect::ActiveEffects;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_replication::MobSignal;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::BlockPos;

use crate::drowning_types::DrowningTypes;

const MAX_AIR: i16 = 300;
const REFILL_STEP: i16 = 4;
const DROWN_THRESHOLD: i16 = -20;
const DROWN_DAMAGE: f32 = 2.0;
const OXYGEN_BONUS_DRAW: u64 = 0;

type BreathingPlayer<'a> = (
    Entity,
    &'a EntityUuid,
    &'a Transform,
    PlayerBody,
    &'a InDimension,
    &'a PlayerGameMode,
    Option<&'a Health>,
    Option<&'a Attributes>,
    Option<&'a ActiveEffects>,
    &'a mut PlayerFileState,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Breath {
    Drain,
    Hold,
    Refill,
}

fn breath_under_water(breathes_water: bool, effects: Option<&ActiveEffects>) -> Breath {
    let has = |kind| effects.is_some_and(|effects| effects.get(kind).is_some());
    if has(MobEffect::WaterBreathing) || has(MobEffect::ConduitPower) {
        Breath::Refill
    } else if has(MobEffect::BreathOfTheNautilus) {
        Breath::Hold
    } else if breathes_water {
        Breath::Refill
    } else {
        Breath::Drain
    }
}

fn spared_by_bonus(bonus: f64, stream: &KeyedStream) -> bool {
    bonus > 0.0 && stream.unit(OXYGEN_BONUS_DRAW) >= 1.0 / (bonus + 1.0)
}

pub(crate) fn tick_player_air(
    mut players: Populated<BreathingPlayer<'static>, (With<Player>, Without<Dying>)>,
    world: WorldView,
    blocks: Option<Res<Blocks>>,
    clock: Option<Res<BirthClock>>,
    types: Res<DrowningTypes>,
    mut pending: ResMut<PendingHits>,
    mut signals: MessageWriter<PlayerSignal>,
) {
    let Some(blocks) = blocks.as_deref() else {
        return;
    };
    let tick = clock.map_or(0, |clock| clock.0);
    for (
        entity,
        uuid,
        transform,
        body,
        dimension,
        mode,
        health,
        attributes,
        effects,
        mut file_state,
    ) in &mut players
    {
        if health.is_some_and(|health| !health.has_health()) {
            continue;
        }
        let Some(view) = world.get(dimension.0) else {
            continue;
        };
        let eye = eye_position(transform.translation, body.dimensions());
        let eye_block = view.block(BlockPos::from(eye));
        if eye_block == Err(Unavailable::Unloaded) {
            continue;
        }
        let in_bubble_column = eye_block
            .is_ok_and(|state| blocks.block_index(state) == Some(Block::BubbleColumn.id()));
        let submerged = !in_bubble_column && eyes_in_water(blocks, eye, |pos| view.block(pos).ok());
        let breath = if submerged {
            let breathes_water = types.player_breathes_water || Abilities::new(mode.0).invulnerable;
            breath_under_water(breathes_water, effects)
        } else {
            Breath::Refill
        };
        let current = file_state.air;
        let next = match breath {
            Breath::Refill if current < MAX_AIR => current.saturating_add(REFILL_STEP).min(MAX_AIR),
            Breath::Refill | Breath::Hold => current,
            Breath::Drain => {
                let bonus = attributes
                    .and_then(|attributes| attributes.instances().value(Attribute::OxygenBonus))
                    .unwrap_or(0.0);
                if spared_by_bonus(bonus, &KeyedStream::new(uuid, tick)) {
                    current
                } else {
                    current.saturating_sub(1)
                }
            }
        };
        if breath == Breath::Drain && next <= DROWN_THRESHOLD {
            file_state.air = 0;
            signals.write(PlayerSignal::new(entity, MobSignal::Drown));
            if let Some(damage_type) = types.damage_type {
                pending.push(
                    HitTarget {
                        entity,
                        key: *uuid,
                        position: transform.translation,
                    },
                    WriterKey::Entity { key: *uuid },
                    Hit::new(DROWN_DAMAGE, DamageSource::of(damage_type)),
                    None,
                );
            }
        } else if next != current {
            file_state.air = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oxygen_bonus_drains_with_the_inverse_probability() {
        let uuid = EntityUuid::from_u128(1);
        let drained = |bonus| {
            (0..10_000)
                .filter(|&tick| !spared_by_bonus(bonus, &KeyedStream::new(&uuid, tick)))
                .count()
        };
        assert_eq!(drained(0.0), 10_000);
        let quarter = drained(3.0);
        assert!((2300..=2700).contains(&quarter), "drained={quarter}");
        let rare = drained(1024.0);
        assert!(rare < 50, "drained={rare}");
    }
}
