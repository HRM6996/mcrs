use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{Message, Messages};
use bevy_ecs::query::Has;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use mcrs_minecraft_damage::{DyingState, HealthState, HitRecordState, HurtTimersState};
use mcrs_minecraft_engine_entity::Player;
use mcrs_minecraft_entity_key::{RequestOrder, sort_requests};

use crate::count_timers::TimerWork;
use crate::health::{Dying, Health, HitRecord, HurtTimers, follow_health};

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct HealthRequest {
    pub target: Entity,
    pub order: RequestOrder,
    pub write: HealthWrite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HealthWrite {
    Reset { max_health: f32 },
    Set { health: f32 },
    Load(LoadedHealth),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadedHealth {
    pub health: f32,
    pub absorption: f32,
    pub hurt_time: u8,
    pub death_time: u8,
}

type Targets<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Health,
        &'static mut HurtTimers,
        &'static mut HitRecord,
        Option<&'static mut Dying>,
        Has<Player>,
    ),
>;

pub(crate) fn has_health_requests(messages: Option<Res<Messages<HealthRequest>>>) -> bool {
    messages.is_some_and(|messages| !messages.is_empty())
}

pub(crate) fn apply_health_requests(
    mut messages: ResMut<Messages<HealthRequest>>,
    mut run: Local<Vec<HealthRequest>>,
    mut targets: Targets,
    mut work: Option<ResMut<TimerWork>>,
    mut commands: Commands,
) {
    run.clear();
    run.extend(messages.drain());
    sort_requests(&mut run, |request| (request.target, request.order));
    for request in run.drain(..) {
        let Ok((mut health, mut timers, mut record, dying, player)) =
            targets.get_mut(request.target)
        else {
            continue;
        };
        let mut next_health = *health.state();
        let mut next_timers = *timers.state();
        let mut start = dying
            .as_ref()
            .map_or(DyingState::default(), |dying| *dying.state());
        match request.write {
            HealthWrite::Reset { max_health } => {
                next_health = HealthState::new(max_health);
                next_timers = HurtTimersState::default();
                record.set_if_neq(HitRecord::new(HitRecordState::default()));
            }
            HealthWrite::Set { health } => next_health.health = health,
            HealthWrite::Load(loaded) => {
                next_health = HealthState {
                    health: loaded.health,
                    absorption: loaded.absorption,
                };
                next_timers.hurt_time = loaded.hurt_time;
                start = DyingState {
                    death_time: loaded.death_time,
                };
            }
        }
        health.set_if_neq(Health::new(next_health));
        timers.set_if_neq(HurtTimers::new(next_timers));
        follow_health(
            commands.reborrow(),
            request.target,
            &next_health,
            dying,
            start,
        );
        if let Some(work) = work.as_deref_mut()
            && (next_timers.is_counting() || !next_health.has_health())
        {
            work.add(request.target, player);
        }
    }
    if let Some(work) = work.as_deref_mut() {
        work.settle();
    }
}
