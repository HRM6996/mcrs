use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Populated, Res, ResMut};
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_damage::{DamageSource, Hit};
use mcrs_minecraft_engine_damage::{Dying, Health, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::{GameRules, InDimension};
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob::PhysicsTables;
use mcrs_minecraft_engine_player::PlayerSignal;
use mcrs_minecraft_engine_player_state::{PlayerBody, PlayerFileState, UnloadedClient};
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_entity_key::{EntityUuid, WriterKey};
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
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
    &'a mut PlayerFileState,
);

pub(crate) fn tick_player_air(
    mut players: Populated<
        BreathingPlayer<'static>,
        (With<Player>, Without<Dying>, Without<UnloadedClient>),
    >,
    world: WorldView,
    blocks: Option<Res<Blocks>>,
    tables: Option<Res<PhysicsTables>>,
    rules: Option<Res<GameRules>>,
    drown_type: Res<DrownDamageType>,
    mut pending: ResMut<PendingHits>,
    mut signals: MessageWriter<PlayerSignal>,
) {
    let (Some(blocks), Some(tables)) = (blocks.as_deref(), tables.as_deref()) else {
        return;
    };
    let drowning_damage = rules
        .as_deref()
        .is_none_or(|rules| rules.is_on(GameRule::DrowningDamage));
    for (entity, uuid, transform, body, dimension, mode, health, mut file_state) in &mut players {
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
            let drained = current.saturating_sub(1);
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
