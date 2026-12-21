use bevy_ecs::{
    change_detection::DetectChanges, change_detection::DetectChangesMut, change_detection::Ref,
    entity::Entity, message::MessageWriter, observer::On, query::Has, query::With, system::Query,
    system::Res, system::ResMut,
};
use mcrs_minecraft_attack_cooldown::AttackCounter;
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_collision_shape::Aabb;
use mcrs_minecraft_damage::{DamageSource, Hit, Knockback};
use mcrs_minecraft_engine_block::eye_position;
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload, to};
use mcrs_minecraft_engine_damage::{Dying, Health, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::GameRules;
use mcrs_minecraft_engine_entity::Transform;
use mcrs_minecraft_engine_entity_motion::Body;
use mcrs_minecraft_engine_entity_motion::motion_row;
use mcrs_minecraft_engine_entity_motion_replication::NetworkIds;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_engine_player_state::{
    ClientOnGround, LastMove, PlayerBody, PlayerFileState, PlayerSprinting, UnloadedClient,
};
use mcrs_minecraft_engine_session::Owner;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_entity_attribute::AttributeInstances;
use mcrs_minecraft_entity_data_key::{damage_type_keys::PLAYER_ATTACK, registry_keys::DAMAGE_TYPE};
use mcrs_minecraft_entity_key::{Cause, EntityUuid, WriterKey};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
use mcrs_minecraft_item_key::{item_keys::Item, item_tag_keys::SWORDS};
use mcrs_minecraft_item_stack::Kind;
use mcrs_minecraft_protocol_serverbound::serverbound::ServerboundAttack;
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_resource_id::Id;
use mcrs_minecraft_text::Text;

use crate::attack_knockback::{AttackKnockback, AttackKnockbacks, SweepAttack};
use crate::birth_tick::birth_tick;
use crate::ignores_attacks::ignores_attacks;
use crate::{attack_amount, in_attack_reach};

const FULL_STRENGTH: f32 = 0.9;
const HALF_TICK: f32 = 0.5;
const SPRINT_KNOCKBACK: f32 = 0.5;
const CRITICAL_MULTIPLIER: f32 = 1.5;
const SWEEP_SPEED_SCALE: f32 = 2.5;

type AttackerMotion<'w> = (
    Option<&'w ClientOnGround>,
    Option<&'w LastMove>,
    Option<&'w PlayerFileState>,
    Option<&'w Slots>,
    Option<&'w Selected>,
);

type Attackers<'w, 's> = Query<
    'w,
    's,
    (
        &'static EntityUuid,
        &'static Owner,
        &'static PlayerGameMode,
        &'static Attributes,
        &'static mut AttackCounter,
        &'static Transform,
        PlayerBody,
        Ref<'static, PlayerSprinting>,
        AttackerMotion<'static>,
        Has<Dying>,
        Has<UnloadedClient>,
    ),
>;

type PlayerTargets<'w, 's> = Query<
    'w,
    's,
    (
        &'static EntityUuid,
        &'static Transform,
        PlayerBody,
        Has<Dying>,
    ),
    With<Owner>,
>;

type OtherTargets<'w, 's> = Query<
    'w,
    's,
    (
        &'static EntityUuid,
        &'static EntityType,
        &'static Body,
        Has<Dying>,
        Has<Health>,
    ),
>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetClass {
    Invalid,
    Ignored,
    Attackable,
}

#[derive(Clone, Copy, Debug)]
struct Target {
    hit: HitTarget,
    kind: EntityType,
    alive: bool,
    living: bool,
    bounds: Aabb,
}

fn target_class(kind: EntityType) -> TargetClass {
    match kind {
        EntityType::Item
        | EntityType::ExperienceOrb
        | EntityType::Arrow
        | EntityType::SpectralArrow
        | EntityType::Trident => TargetClass::Invalid,
        EntityType::FallingBlock | EntityType::FireworkRocket | EntityType::EyeOfEnder => {
            TargetClass::Ignored
        }
        _ => TargetClass::Attackable,
    }
}

fn find_target(
    id: i32,
    ids: &NetworkIds,
    players: &PlayerTargets,
    others: &OtherTargets,
) -> Option<Target> {
    let entity = ids.get(id)?;
    if let Ok((&key, transform, body, dying)) = players.get(entity) {
        let dimensions = body.dimensions();
        return Some(Target {
            hit: HitTarget {
                entity,
                key,
                position: transform.translation,
            },
            kind: EntityType::Player,
            alive: !dying,
            living: true,
            bounds: Aabb::of_body(transform.translation, dimensions.width, dimensions.height),
        });
    }
    let (&key, &kind, body, dying, living) = others.get(entity).ok()?;
    let row = motion_row(kind)?;
    Some(Target {
        hit: HitTarget {
            entity,
            key,
            position: body.state().position,
        },
        kind,
        alive: !dying,
        living,
        bounds: Aabb::of_body(
            body.state().position,
            row.dimensions.width,
            row.dimensions.height,
        ),
    })
}

fn attack_knockback(attributes: &AttributeInstances, sprint: bool) -> f32 {
    let base = attributes.value(Attribute::AttackKnockback).unwrap_or(0.0) as f32 / 2.0;
    if sprint {
        base + SPRINT_KNOCKBACK
    } else {
        base
    }
}

fn attack_source(
    registries: Option<&CurrentRegistries>,
    attacker: EntityUuid,
    mode: GameMode,
) -> Option<DamageSource> {
    let damage_type = registries?.id_of(DAMAGE_TYPE.location(), PLAYER_ATTACK.location())?;
    let mut source = DamageSource::of(u32::from(damage_type));
    source.cause = Cause {
        causing: Some(attacker),
        direct: Some(attacker),
    };
    source.by_creative_player = mode == GameMode::Creative;
    Some(source)
}

fn holds_sword(
    registries: Option<&CurrentRegistries>,
    slots: Option<&Slots>,
    selected: Option<&Selected>,
    kinds: &Query<&Kind>,
) -> bool {
    let (Some(registries), Some(slots)) = (registries, slots) else {
        return false;
    };
    let Some(stack) = slots.get(usize::from(selected.map_or(0, |slot| slot.0))) else {
        return false;
    };
    let Ok(kind) = kinds.get(stack) else {
        return false;
    };
    let Some(item_count) = registries.entries::<Item>().map(|entries| entries.len()) else {
        return false;
    };
    let Some(id) = Id::<Item>::checked(kind.0, item_count) else {
        return false;
    };
    registries
        .tags::<Item>()
        .and_then(|tags| tags.id(SWORDS).map(|tag| tags.contains(tag, id)))
        .unwrap_or(false)
}

struct AttackMotion<'a> {
    attributes: &'a AttributeInstances,
    on_ground: Option<&'a ClientOnGround>,
    last_move: Option<&'a LastMove>,
    file_state: Option<&'a PlayerFileState>,
    slots: Option<&'a Slots>,
    selected: Option<&'a Selected>,
    sprinting: bool,
    full_strength: bool,
}

fn can_sweep(
    motion: &AttackMotion<'_>,
    registries: Option<&CurrentRegistries>,
    kinds: &Query<&Kind>,
    critical: bool,
) -> bool {
    let grounded = motion.on_ground.is_some_and(|ground| ground.0);
    let sprint_attack = motion.sprinting && motion.full_strength;
    let move_speed = motion
        .attributes
        .value(Attribute::MovementSpeed)
        .unwrap_or(0.0) as f32;
    let max_move = f64::from(move_speed * SWEEP_SPEED_SCALE);
    let slow_enough = motion
        .last_move
        .copied()
        .map_or(0.0, LastMove::horizontal_distance_sq)
        < max_move * max_move;
    motion.full_strength
        && !critical
        && !sprint_attack
        && grounded
        && slow_enough
        && holds_sword(registries, motion.slots, motion.selected, kinds)
}

struct AttackRequest<'a> {
    attacker: Entity,
    uuid: EntityUuid,
    target: Target,
    source: DamageSource,
    transform: &'a Transform,
    mode: GameMode,
    sprint_changed: bevy_ecs::change_detection::Tick,
    base_amount: f32,
    strength: f32,
}

fn queue_attack(
    request: &AttackRequest<'_>,
    motion: &AttackMotion<'_>,
    registries: Option<&CurrentRegistries>,
    kinds: &Query<&Kind>,
    pending: &mut PendingHits,
    knockbacks: &mut AttackKnockbacks,
) {
    let grounded = motion.on_ground.is_some_and(|ground| ground.0);
    let falling = motion
        .file_state
        .is_some_and(|state| state.fall_distance > 0.0);
    let critical =
        motion.full_strength && falling && !grounded && !motion.sprinting && request.target.living;
    let amount = if critical {
        request.base_amount * CRITICAL_MULTIPLIER
    } else {
        request.base_amount
    };
    let sprint_attack = motion.sprinting && motion.full_strength;
    let sweep = can_sweep(motion, registries, kinds, critical).then(|| {
        let ratio = motion
            .attributes
            .value(Attribute::SweepingDamageRatio)
            .unwrap_or(0.0) as f32;
        SweepAttack {
            amount: (1.0 + ratio * request.base_amount) * request.strength,
            source: request.source,
            target_bounds: request.target.bounds,
            attacker_pos: request.transform.translation,
            yaw: request.transform.rotation.yaw(),
        }
    });
    pending.push(
        request.target.hit,
        WriterKey::Entity { key: request.uuid },
        Hit::new(amount, request.source),
        None,
    );
    knockbacks.0.push(AttackKnockback {
        attacker: request.attacker,
        attacker_uuid: request.uuid,
        target: request.target.hit.entity,
        knockback: Knockback {
            strength: attack_knockback(motion.attributes, sprint_attack),
            yaw: request.transform.rotation.yaw(),
            position: request.transform.translation,
        },
        sprint_changed: request.sprint_changed,
        sweep,
        add_exhaustion: !Abilities::new(request.mode).invulnerable,
    });
}

pub(crate) fn on_attack(
    received: On<Received<ServerboundAttack>>,
    mut attackers: Attackers,
    players: PlayerTargets,
    others: OtherTargets,
    kinds: Query<&Kind>,
    ids: Option<Res<NetworkIds>>,
    rules: Option<Res<GameRules>>,
    registries: Option<Res<CurrentRegistries>>,
    clock: Option<Res<BirthClock>>,
    mut pending: ResMut<PendingHits>,
    mut knockbacks: ResMut<AttackKnockbacks>,
    mut packets: MessageWriter<OutboundPlayerPacket>,
) {
    let Some(packet) = received.packet() else {
        return;
    };
    let attacker = received.entity;
    let Ok((
        uuid,
        owner,
        mode,
        attributes,
        mut counter,
        transform,
        body,
        sprinting,
        (on_ground, last_move, file_state, slots, selected),
        dying,
        unloaded,
    )) = attackers.get_mut(attacker)
    else {
        return;
    };
    if ignores_attacks(unloaded, mode, dying) {
        return;
    }
    let Some(target) = ids
        .as_deref()
        .and_then(|ids| find_target(packet.entity_id.0, ids, &players, &others))
    else {
        return;
    };
    let attributes = attributes.instances();
    let eye = eye_position(transform.translation, body.dimensions());
    let range = attributes.value(Attribute::EntityInteractionRange);
    if !range.is_some_and(|range| in_attack_reach(eye, target.bounds, range)) {
        return;
    }
    let class = target_class(target.kind);
    if target.hit.entity == attacker || class == TargetClass::Invalid {
        packets.write(to(
            owner.0,
            PacketPayload::Disconnect(Text::translate(
                "multiplayer.disconnect.invalid_entity_attacked",
                Vec::new(),
            )),
        ));
        return;
    }
    if class == TargetClass::Ignored || !target.alive {
        return;
    }
    let now = birth_tick(clock.as_deref());
    let previous = *counter;
    counter.set_if_neq(AttackCounter { reset_at: now });
    let pvp = rules
        .as_deref()
        .is_none_or(|rules| rules.is_on(GameRule::Pvp));
    if target.kind == EntityType::Player && !pvp {
        return;
    }
    let Some((speed, damage)) = attributes
        .value(Attribute::AttackSpeed)
        .zip(attributes.value(Attribute::AttackDamage))
    else {
        return;
    };
    let strength = previous.strength(now, speed, HALF_TICK);
    let Some(base_amount) = attack_amount(damage, strength) else {
        return;
    };
    let Some(source) = attack_source(registries.as_deref(), *uuid, mode.0) else {
        return;
    };
    let motion = AttackMotion {
        attributes,
        on_ground,
        last_move,
        file_state,
        slots,
        selected,
        sprinting: sprinting.is_sprinting(),
        full_strength: strength > FULL_STRENGTH,
    };
    let request = AttackRequest {
        attacker,
        uuid: *uuid,
        target,
        source,
        transform,
        mode: mode.0,
        sprint_changed: sprinting.last_changed(),
        base_amount,
        strength,
    };
    queue_attack(
        &request,
        &motion,
        registries.as_deref(),
        &kinds,
        &mut pending,
        &mut knockbacks,
    );
}
