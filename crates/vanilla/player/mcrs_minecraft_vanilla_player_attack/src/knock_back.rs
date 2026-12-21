use bevy_ecs::{
    entity::Entity,
    message::{MessageWriter, Messages},
    query::{Has, With},
    resource::Resource,
    system::{Local, Query, Res, ResMut},
};
use glam::DVec3;
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_collision_shape::Aabb;
use mcrs_minecraft_damage::{DamageTags, DamageTypeRules, Footing, Hit, HitOutcome, Knockback};
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, send_own_entity_state};
use mcrs_minecraft_engine_damage::{Damaged, Dying, Health, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::GameRules;
use mcrs_minecraft_engine_entity::Transform;
use mcrs_minecraft_engine_entity_motion::{Body, motion_row};
use mcrs_minecraft_engine_entity_motion_state::{BodyRequest, BodyWrite};
use mcrs_minecraft_engine_mob::Mob;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player_state::{
    ClientOnGround, PlayerBody, PlayerFileState, PlayerRequest, player_network_id,
};
use mcrs_minecraft_engine_session::Owner;
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_entity_key::{EntityUuid, KeyedStream, WriterKey};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
use mcrs_minecraft_protocol::VarInt;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetEntityMotion;
use mcrs_minecraft_protocol_field::LpVec3;

use crate::attack_knockback::{
    AttackKnockback, AttackKnockbacks, PrimaryDamagedCursor, SweepAttack, SweepDamagedCursor,
    SweepKnockback, SweepKnockbacks,
};
use crate::birth_tick::birth_tick;

const ATTACK_EXHAUSTION: f32 = 0.1;
const MAX_EXHAUSTION: f32 = 40.0;
const SWEEP_KNOCKBACK: f32 = 0.4;
const SWEEP_RANGE_SQ: f64 = 9.0;
const SWEEP_GROW_XZ: f64 = 1.0;
const SWEEP_GROW_Y: f64 = 0.25;

#[derive(Clone, Copy, Debug)]
struct Composed {
    target: Entity,
    velocity: DVec3,
}

#[derive(Resource, Default)]
pub(crate) struct ComposedKnockbacks(Vec<Composed>);

type Players<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static EntityUuid,
        &'static Owner,
        &'static Transform,
        PlayerBody,
        Option<&'static PlayerGameMode>,
        Option<&'static ClientOnGround>,
        Option<&'static Attributes>,
        Option<&'static mut PlayerFileState>,
        Has<Dying>,
    ),
>;

type Mobs<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static EntityUuid,
        &'static EntityType,
        &'static Body,
        Option<&'static Attributes>,
        Has<Health>,
        Has<Dying>,
    ),
    With<Mob>,
>;

type SweepPlayers<'w, 's> = Query<
    'w,
    's,
    (
        &'static EntityUuid,
        &'static Owner,
        &'static Transform,
        Option<&'static ClientOnGround>,
        Option<&'static Attributes>,
        Option<&'static PlayerFileState>,
    ),
>;

struct SweepRequest<'a> {
    attack: &'a AttackKnockback,
    primary_target: Entity,
    sweep: SweepAttack,
    pvp: bool,
}

fn footing(on_ground: bool) -> Footing {
    if on_ground {
        Footing::Ground
    } else {
        Footing::Air
    }
}

fn is_full_knockback(hit: &Damaged, rules: Option<&DamageTypeRules>) -> bool {
    hit.report.outcome == HitOutcome::Full
        && rules.is_none_or(|rules| {
            !rules
                .tags(hit.source.damage_type)
                .contains(DamageTags::NO_KNOCKBACK)
        })
}

struct PlayerTarget<'a> {
    uuid: &'a EntityUuid,
    owner: &'a Owner,
    transform: &'a Transform,
    on_ground: Option<&'a ClientOnGround>,
    attributes: Option<&'a Attributes>,
    file_state: Option<&'a PlayerFileState>,
}

fn apply_player_knockback(
    target: PlayerTarget<'_>,
    push: (Knockback, u64, &str),
    packets: &mut MessageWriter<OutboundPlayerPacket>,
) {
    let (knockback, tick, label) = push;
    let before = target
        .file_state
        .map_or(DVec3::ZERO, |state| DVec3::from_array(state.motion));
    let after = knockback.push(
        before,
        Some(target.transform.translation),
        target
            .attributes
            .and_then(|attributes| attributes.instances().value(Attribute::KnockbackResistance))
            .unwrap_or(0.0),
        footing(target.on_ground.is_some_and(|ground| ground.0)),
        &KeyedStream::new(target.uuid, tick),
    );
    let packet = ClientboundSetEntityMotion {
        entity_id: VarInt(player_network_id(target.owner.0)),
        velocity: LpVec3(after),
    };
    send_own_entity_state(packets, target.owner.0, &packet, label);
}

fn take_sweep(knockbacks: &mut SweepKnockbacks, hit: &Damaged) -> Option<SweepKnockback> {
    knockbacks
        .0
        .extract_if(.., |knockback| {
            knockback.target == hit.target
                && hit.source.cause.direct == Some(knockback.attacker_uuid)
        })
        .next()
}

fn take(knockbacks: &mut AttackKnockbacks, hit: &Damaged) -> Option<AttackKnockback> {
    knockbacks
        .0
        .extract_if(.., |knockback| {
            knockback.target == hit.target
                && hit.source.cause.direct == Some(knockback.attacker_uuid)
        })
        .next()
}

fn queue_sweep_hits(
    request: SweepRequest<'_>,
    players: &Players,
    mobs: &Mobs,
    sweep_targets: &mut Vec<(EntityUuid, HitTarget)>,
    pending: &mut PendingHits,
    sweep_knockbacks: &mut SweepKnockbacks,
) {
    let SweepRequest {
        attack,
        primary_target,
        sweep,
        pvp,
    } = request;
    let area = Aabb::new(
        sweep.target_bounds.min - DVec3::new(SWEEP_GROW_XZ, SWEEP_GROW_Y, SWEEP_GROW_XZ),
        sweep.target_bounds.max + DVec3::new(SWEEP_GROW_XZ, SWEEP_GROW_Y, SWEEP_GROW_XZ),
    );
    sweep_targets.clear();
    if pvp {
        for (entity, key, _, transform, body, mode, _, _, _, dying) in players {
            if entity == primary_target
                || entity == attack.attacker
                || dying
                || mode.is_some_and(|mode| mode.0 == GameMode::Spectator)
                || transform.translation.distance_squared(sweep.attacker_pos) >= SWEEP_RANGE_SQ
            {
                continue;
            }
            let dimensions = body.dimensions();
            let bounds = Aabb::of_body(transform.translation, dimensions.width, dimensions.height);
            if area.intersects(&bounds) {
                sweep_targets.push((
                    *key,
                    HitTarget {
                        entity,
                        key: *key,
                        position: transform.translation,
                    },
                ));
            }
        }
    }
    for (entity, key, kind, body, _, has_health, dying) in mobs {
        if !has_health || dying || entity == primary_target || entity == attack.attacker {
            continue;
        }
        let state = body.state();
        if state.position.distance_squared(sweep.attacker_pos) >= SWEEP_RANGE_SQ {
            continue;
        }
        let Some(row) = motion_row(*kind) else {
            continue;
        };
        let bounds = Aabb::of_body(state.position, row.dimensions.width, row.dimensions.height);
        if area.intersects(&bounds) {
            sweep_targets.push((
                *key,
                HitTarget {
                    entity,
                    key: *key,
                    position: state.position,
                },
            ));
        }
    }
    sweep_targets.sort_unstable_by_key(|(key, _)| *key);
    for &(_, target) in sweep_targets.iter() {
        pending.push(
            target,
            WriterKey::Entity {
                key: attack.attacker_uuid,
            },
            Hit::new(sweep.amount, sweep.source),
            None,
        );
        sweep_knockbacks.0.push(SweepKnockback {
            attacker_uuid: attack.attacker_uuid,
            target: target.entity,
            knockback: Knockback {
                strength: SWEEP_KNOCKBACK,
                yaw: sweep.yaw,
                position: sweep.attacker_pos,
            },
        });
    }
}

fn apply_mob_knockback(
    target: Entity,
    key: &EntityUuid,
    body: &Body,
    attributes: Option<&Attributes>,
    push: (Knockback, bool, u64),
    composed: &mut Vec<Composed>,
    bodies: &mut MessageWriter<BodyRequest>,
) {
    let (knockback, full, tick) = push;
    let state = body.state();
    let earlier = composed
        .iter_mut()
        .find(|composed| composed.target == target);
    let before = earlier
        .as_ref()
        .map_or(state.velocity, |earlier| earlier.velocity);
    let after = knockback.push(
        before,
        full.then_some(state.position),
        attributes
            .and_then(|attributes| attributes.instances().value(Attribute::KnockbackResistance))
            .unwrap_or(0.0),
        footing(state.flags.on_ground),
        &KeyedStream::new(key, tick),
    );
    match earlier {
        Some(earlier) => earlier.velocity = after,
        None => composed.push(Composed {
            target,
            velocity: after,
        }),
    }
    if after != before {
        bodies.write(BodyRequest::new(target, BodyWrite::Impulse(after - before)));
    }
}

pub(crate) fn knock_back(
    mut knockbacks: ResMut<AttackKnockbacks>,
    damaged: Res<Messages<Damaged>>,
    mut primary_cursor: ResMut<PrimaryDamagedCursor>,
    mut sweep_cursor: ResMut<SweepDamagedCursor>,
    rules: Option<Res<DamageTypeRules>>,
    game_rules: Option<Res<GameRules>>,
    clock: Option<Res<BirthClock>>,
    mut players: Players,
    mobs: Mobs,
    mut pending: ResMut<PendingHits>,
    mut sweep_knockbacks: ResMut<SweepKnockbacks>,
    mut bodies: MessageWriter<BodyRequest>,
    mut packets: MessageWriter<OutboundPlayerPacket>,
    mut sprint_stops: MessageWriter<PlayerRequest>,
    mut composed: ResMut<ComposedKnockbacks>,
    mut sweep_targets: Local<Vec<(EntityUuid, HitTarget)>>,
) {
    let tick = birth_tick(clock.as_deref());
    let pvp = game_rules
        .as_deref()
        .is_none_or(|rules| rules.is_on(GameRule::Pvp));
    composed.0.clear();
    for hit in primary_cursor.0.read(&damaged) {
        if hit.report.outcome == HitOutcome::Rejected {
            continue;
        }
        let Some(attack) = take(&mut knockbacks, hit) else {
            continue;
        };
        let full = is_full_knockback(hit, rules.as_deref());
        if let Ok((_, uuid, owner, transform, _, _, on_ground, attributes, file_state, _)) =
            players.get(hit.target)
        {
            if full {
                apply_player_knockback(
                    PlayerTarget {
                        uuid,
                        owner,
                        transform,
                        on_ground,
                        attributes,
                        file_state,
                    },
                    (attack.knockback, tick, "knockback"),
                    &mut packets,
                );
            }
        } else if let Ok((_, key, _, body, attributes, _, _)) = mobs.get(hit.target) {
            apply_mob_knockback(
                hit.target,
                key,
                body,
                attributes,
                (attack.knockback, full, tick),
                &mut composed.0,
                &mut bodies,
            );
        }
        if attack.add_exhaustion
            && let Ok((_, _, _, _, _, _, _, _, Some(mut file_state), _)) =
                players.get_mut(attack.attacker)
        {
            let next = (file_state.food_exhaustion_level + ATTACK_EXHAUSTION).min(MAX_EXHAUSTION);
            if next != file_state.food_exhaustion_level {
                file_state.food_exhaustion_level = next;
            }
        }
        if let Some(sweep) = attack.sweep {
            queue_sweep_hits(
                SweepRequest {
                    attack: &attack,
                    primary_target: hit.target,
                    sweep,
                    pvp,
                },
                &players,
                &mobs,
                &mut sweep_targets,
                &mut pending,
                &mut sweep_knockbacks,
            );
        }
        if attack.knockback.strength <= 0.0 {
            continue;
        }
        sprint_stops.write(PlayerRequest::stop_sprint(
            attack.attacker,
            attack.sprint_changed,
        ));
    }
    knockbacks.0.clear();
    sweep_cursor.0.clear(&damaged);
}

pub(crate) fn sweep_knock_back(
    mut knockbacks: ResMut<SweepKnockbacks>,
    mut cursor: ResMut<SweepDamagedCursor>,
    damaged: Res<Messages<Damaged>>,
    rules: Option<Res<DamageTypeRules>>,
    clock: Option<Res<BirthClock>>,
    players: SweepPlayers,
    mobs: Query<(&EntityUuid, &Body, Option<&Attributes>), With<Mob>>,
    mut bodies: MessageWriter<BodyRequest>,
    mut packets: MessageWriter<OutboundPlayerPacket>,
    mut composed: ResMut<ComposedKnockbacks>,
) {
    let tick = birth_tick(clock.as_deref());
    for hit in cursor.0.read(&damaged) {
        if hit.report.outcome == HitOutcome::Rejected {
            continue;
        }
        let Some(sweep) = take_sweep(&mut knockbacks, hit) else {
            continue;
        };
        let full = is_full_knockback(hit, rules.as_deref());
        if let Ok((uuid, owner, transform, on_ground, attributes, file_state)) =
            players.get(hit.target)
        {
            if full {
                apply_player_knockback(
                    PlayerTarget {
                        uuid,
                        owner,
                        transform,
                        on_ground,
                        attributes,
                        file_state,
                    },
                    (sweep.knockback, tick, "sweep knockback"),
                    &mut packets,
                );
            }
        } else if let Ok((key, body, attributes)) = mobs.get(hit.target) {
            apply_mob_knockback(
                hit.target,
                key,
                body,
                attributes,
                (sweep.knockback, full, tick),
                &mut composed.0,
                &mut bodies,
            );
        }
    }
    knockbacks.0.clear();
}
