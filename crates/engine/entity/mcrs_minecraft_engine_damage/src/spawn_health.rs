use bevy_ecs::system::EntityCommands;
use bevy_ecs::world::EntityWorldMut;
use mcrs_minecraft_damage::{DyingState, HealthState, HitRecordState, HurtTimersState};
use mcrs_minecraft_engine_entity::Player;

use crate::count_timers::TimerWork;
use crate::health::{Dying, DyingCause, Health, HitRecord, HurtTimers};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InitialHealth {
    pub health: f32,
    pub absorption: f32,
    pub hurt_time: u8,
    pub death_time: u8,
    pub dying: DyingCause,
}

impl InitialHealth {
    #[must_use]
    pub const fn new(health: f32) -> Self {
        Self {
            health,
            absorption: 0.0,
            hurt_time: 0,
            death_time: 0,
            dying: DyingCause::NoHealth,
        }
    }
}

pub fn spawn_health(mut entity: EntityCommands, initial: InitialHealth) {
    let health = HealthState {
        health: initial.health,
        absorption: initial.absorption,
    };
    let timers = HurtTimersState {
        hurt_time: initial.hurt_time,
        ..HurtTimersState::default()
    };
    entity.insert((
        Health::new(health),
        HurtTimers::new(timers),
        HitRecord::new(HitRecordState::default()),
    ));
    if health.has_health() {
        entity.remove::<Dying>();
    } else {
        entity.insert(Dying::new(
            DyingState {
                death_time: initial.death_time,
            },
            initial.dying,
        ));
    }
    if timers.is_counting() || !health.has_health() {
        entity.queue(add_timer_work);
    }
}

fn add_timer_work(mut entity: EntityWorldMut) {
    let target = entity.id();
    let player = entity.contains::<Player>();
    entity.world_scope(|world| {
        if let Some(mut work) = world.get_resource_mut::<TimerWork>() {
            work.add(target, player);
        }
    });
}
