use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Populated, Res, ResMut};
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_damage::{DamageSource, Hit};
use mcrs_minecraft_engine_damage::{Dying, Health, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::{GameRules, InDimension, LevelRandom};
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob::PhysicsTables;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player::PlayerSignal;
use mcrs_minecraft_engine_player_state::{PlayerBody, PlayerFileState, UnloadedClient};
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_entity_key::{EntityUuid, WriterKey};
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
use mcrs_minecraft_random::Random;
use mcrs_minecraft_replication::MobSignal;

use crate::drown_damage_type::DrownDamageType;
use crate::water_eye::{EyeMedium, eye_medium};

const MAX_AIR: i16 = 300;
const REFILL_STEP: i16 = 4;
const DROWN_THRESHOLD: i16 = -20;
const DROWN_DAMAGE: f32 = 2.0;

type BreathingPlayer<'a> = (
    Entity,
    &'a EntityUuid,
    &'a Transform,
    PlayerBody,
    &'a InDimension,
    &'a PlayerGameMode,
    Option<&'a Health>,
    Option<&'a Attributes>,
    &'a mut PlayerFileState,
);

type DrownResources<'w> = (
    Option<Res<'w, Blocks>>,
    Option<Res<'w, PhysicsTables>>,
    Option<Res<'w, GameRules>>,
    Res<'w, DrownDamageType>,
);

fn decreases_with_bonus<R: Random>(bonus: f64, random: &mut R) -> bool {
    if bonus > 0.0 && bonus.is_finite() {
        random.next_f64() < 1.0 / (bonus + 1.0)
    } else {
        true
    }
}

pub(crate) fn tick_player_air(
    mut players: Populated<
        BreathingPlayer<'static>,
        (With<Player>, Without<Dying>, Without<UnloadedClient>),
    >,
    world: WorldView,
    (blocks, tables, rules, drown_type): DrownResources,
    mut random: Option<ResMut<LevelRandom>>,
    mut pending: ResMut<PendingHits>,
    mut signals: MessageWriter<PlayerSignal>,
) {
    let (Some(blocks), Some(tables)) = (blocks.as_deref(), tables.as_deref()) else {
        return;
    };
    let drowning_damage = rules
        .as_deref()
        .is_none_or(|rules| rules.is_on(GameRule::DrowningDamage));
    for (entity, uuid, transform, body, dimension, mode, health, attributes, mut file_state) in
        &mut players
    {
        if health.is_some_and(|health| !health.has_health()) {
            continue;
        }
        let Some(view) = world.get(dimension.0) else {
            continue;
        };
        let medium = eye_medium(
            &view,
            blocks,
            tables.collision(),
            transform.translation,
            body.dimensions().eye_height,
        );
        let current = file_state.air;
        let can_drown = medium == EyeMedium::Water && !Abilities::new(mode.0).invulnerable;
        let next = if can_drown {
            let bonus = attributes
                .and_then(|attributes| attributes.instances().value(Attribute::OxygenBonus))
                .unwrap_or(0.0);
            let decreases = if bonus > 0.0 && bonus.is_finite() {
                random
                    .as_deref_mut()
                    .is_none_or(|random| decreases_with_bonus(bonus, &mut random.0))
            } else {
                true
            };
            let drained = if decreases {
                current.saturating_sub(1)
            } else {
                current
            };
            if drained <= DROWN_THRESHOLD {
                if drowning_damage && let Some(damage_type) = drown_type.0 {
                    signals.write(PlayerSignal::new(entity, MobSignal::Drown));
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
                0
            } else {
                drained
            }
        } else {
            current.saturating_add(REFILL_STEP).min(MAX_AIR)
        };
        if next != current {
            file_state.air = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use mcrs_minecraft_random::xoroshiro::XoroshiroRandom;

    use super::decreases_with_bonus;

    #[test]
    fn zero_bonus_always_decreases_without_drawing_rng() {
        let mut rng = XoroshiroRandom::new(7);
        let before = rng.clone();
        for _ in 0..16 {
            assert!(decreases_with_bonus(0.0, &mut rng));
        }
        assert_eq!(rng, before);
    }

    #[test]
    fn positive_bonus_matches_inverse_bonus_plus_one_probability() {
        let mut rng = XoroshiroRandom::new(7);
        let drained = (0..10_000)
            .filter(|_| decreases_with_bonus(3.0, &mut rng))
            .count();
        assert!((2300..=2700).contains(&drained), "drained={drained}");

        let high_bonus_drained = (0..10_000)
            .filter(|_| decreases_with_bonus(1024.0, &mut rng))
            .count();
        assert!(
            high_bonus_drained < 50,
            "high_bonus_drained={high_bonus_drained}"
        );
    }
}
