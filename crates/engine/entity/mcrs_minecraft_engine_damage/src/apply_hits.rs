use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{Has, Or, With};
use bevy_ecs::system::Commands;
use bevy_ecs::system::InMut;
use bevy_ecs::system::Local;
use bevy_ecs::system::Query;
use bevy_ecs::system::Res;
use bevy_ecs::system::ResMut;
use glam::DVec3;
use mcrs_minecraft_body_grid::BodyGrid;
use mcrs_minecraft_collision_query::GridRow;
use mcrs_minecraft_damage::DamageTypeRules;
use mcrs_minecraft_damage::Defence;
use mcrs_minecraft_damage::DyingState;
use mcrs_minecraft_damage::HitOutcome;
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_entity_motion_state::MotionState;
use mcrs_minecraft_engine_entity_motion_state::StepOutcome;
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_entity_key::EntityUuid;
use mcrs_minecraft_entity_key::WriterKey;

use crate::DamageRequest;
use crate::Damaged;
use crate::Died;
use crate::PendingHits;
use crate::count_timers::TimerWork;
use crate::health::{Dying, Health, HitRecord, HurtTimers, follow_health};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct HitOrder {
    target: EntityUuid,
    writer: WriterKey,
    tick: u64,
    sequence: u32,
    index: usize,
}

type Targets<'w, 's> = Query<
    'w,
    's,
    (
        Place<'static>,
        &'static mut Health,
        &'static mut HurtTimers,
        &'static mut HitRecord,
        Option<&'static mut Dying>,
        Has<Player>,
        Option<&'static Defence>,
        Option<&'static StepOutcome>,
    ),
    Or<(With<MotionState>, (With<EntityUuid>, With<Transform>))>,
>;

type Place<'a> = (
    Option<&'a MotionState>,
    Option<&'a EntityUuid>,
    Option<&'a Transform>,
);

fn key((motion, uuid, _): Place) -> Option<EntityUuid> {
    motion.map(|motion| motion.0.key).or(uuid.copied())
}

fn position((motion, _, transform): Place) -> Option<DVec3> {
    motion
        .map(|motion| motion.0.body.position)
        .or(transform.map(|transform| transform.translation))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ApplyOrder {
    Queue,
    Target,
}

#[derive(Default)]
pub(crate) struct ApplyScratch {
    order: Vec<HitOrder>,
    dead: Vec<GridRow>,
}

pub(crate) struct Reports<'a, 'd, 'e, 'c, 's> {
    damaged: MessageWriter<'d, Damaged>,
    died: MessageWriter<'e, Died>,
    work: &'a mut TimerWork,
    commands: Commands<'c, 's>,
}

pub(crate) fn apply_hits(
    InMut(apply_order): InMut<ApplyOrder>,
    mut pending: ResMut<PendingHits>,
    types: Res<DamageTypeRules>,
    clock: Option<Res<BirthClock>>,
    grid: Option<Res<BodyGrid>>,
    mut targets: Targets,
    damaged: MessageWriter<Damaged>,
    died: MessageWriter<Died>,
    mut work: ResMut<TimerWork>,
    mut scratch: Local<ApplyScratch>,
    commands: Commands,
) {
    let tick = clock.map(|clock| clock.0);
    let ApplyScratch { order, dead } = &mut *scratch;
    order.clear();
    dead.clear();
    for (index, request) in pending.requests.iter().enumerate() {
        let Some(target) = targets
            .get(request.target)
            .ok()
            .and_then(|(place, ..)| key(place))
        else {
            continue;
        };
        order.push(HitOrder {
            target,
            writer: request.writer,
            tick: request.tick,
            sequence: request.sequence,
            index,
        });
    }
    if *apply_order == ApplyOrder::Target {
        order.sort_unstable();
    }
    let grid = grid.as_deref();
    let mut reports = Reports {
        damaged,
        died,
        work: &mut work,
        commands,
    };
    for group in order.chunk_by(|left, right| left.target == right.target) {
        apply_group(
            group,
            &pending.requests,
            &types,
            tick,
            grid,
            targets.reborrow(),
            dead,
            &mut reports,
        );
    }
    reports.work.settle();
    pending.requests.clear();
}

fn apply_group(
    group: &[HitOrder],
    requests: &[DamageRequest],
    types: &DamageTypeRules,
    tick: Option<u64>,
    grid: Option<&BodyGrid>,
    mut targets: Targets<'_, '_>,
    dead: &mut Vec<GridRow>,
    reports: &mut Reports<'_, '_, '_, '_, '_>,
) {
    let crowd_row = group
        .iter()
        .filter_map(|order| requests.get(order.index))
        .find_map(|request| request.crowd.map(|crowd| crowd.own));
    for order in group {
        let Some(request) = requests.get(order.index) else {
            continue;
        };
        if request.crowd.is_some_and(|crowd| !crowd.overcrowded(dead)) {
            continue;
        }
        let Ok((place, mut health, mut timers, mut record, dying, player, defence, outcome)) =
            targets.get_mut(request.target)
        else {
            continue;
        };
        let Some(position) = position(place) else {
            continue;
        };
        let mut next_health = *health.state();
        let mut next_timers = *timers.state();
        let mut next_record = *record.state();
        let report = mcrs_minecraft_damage::hurt(
            &mut next_health,
            &mut next_timers,
            &mut next_record,
            &defence.copied().unwrap_or_default(),
            types,
            request.hit,
            request.tick,
        );
        health.set_if_neq(Health::new(next_health));
        timers.set_if_neq(HurtTimers::new(next_timers));
        record.set_if_neq(HitRecord::new(next_record));
        if report.outcome == HitOutcome::Rejected {
            continue;
        }
        follow_health(
            reports.commands.reborrow(),
            request.target,
            &next_health,
            dying,
            DyingState::default(),
        );
        reports.work.add(request.target, player);
        let source = request.hit.source;
        reports.damaged.write(Damaged {
            target: request.target,
            source,
            report,
        });
        if report.died {
            reports.died.write(Died {
                target: request.target,
                position,
                source,
            });
            let counted = || counted_row(grid?, key(place)?, position, outcome, tick);
            if let Some(row) = crowd_row.or_else(counted) {
                dead.push(row);
            }
        }
    }
}

fn counted_row(
    grid: &BodyGrid,
    key: EntityUuid,
    position: DVec3,
    outcome: Option<&StepOutcome>,
    tick: Option<u64>,
) -> Option<GridRow> {
    let at = match outcome {
        Some(outcome) if tick.is_some_and(|tick| outcome.is_of(tick)) => outcome.start,
        _ => position,
    };
    grid.row(at, key).copied()
}
