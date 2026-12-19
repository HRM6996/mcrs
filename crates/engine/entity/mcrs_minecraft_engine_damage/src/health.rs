use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Commands, EntityCommands};
use bevy_ecs::world::EntityWorldMut;
use mcrs_minecraft_damage::{DyingState, HealthState, HitRecordState, HurtTimersState};
use mcrs_minecraft_engine_entity::Player;

use crate::count_timers::TimerWork;

#[derive(Component, Debug, PartialEq)]
pub struct Health {
    state: HealthState,
}

impl Health {
    pub(crate) const fn new(state: HealthState) -> Self {
        Self { state }
    }

    #[must_use]
    pub const fn state(&self) -> &HealthState {
        &self.state
    }
}

#[derive(Component, Debug, PartialEq)]
pub struct HurtTimers {
    state: HurtTimersState,
}

impl HurtTimers {
    pub(crate) const fn new(state: HurtTimersState) -> Self {
        Self { state }
    }

    #[must_use]
    pub const fn state(&self) -> &HurtTimersState {
        &self.state
    }
}

#[derive(Component, Debug, PartialEq, Eq)]
#[component(storage = "SparseSet")]
pub struct Dying {
    state: DyingState,
}

impl Dying {
    pub(crate) const fn new(state: DyingState) -> Self {
        Self { state }
    }

    #[must_use]
    pub const fn state(&self) -> &DyingState {
        &self.state
    }
}

#[derive(Component, Debug, PartialEq, Eq)]
pub struct HitRecord {
    state: HitRecordState,
}

impl HitRecord {
    pub(crate) const fn new(state: HitRecordState) -> Self {
        Self { state }
    }

    #[must_use]
    pub const fn state(&self) -> &HitRecordState {
        &self.state
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InitialHealth {
    pub health: f32,
    pub absorption: f32,
    pub hurt_time: u8,
    pub death_time: u8,
}

impl InitialHealth {
    #[must_use]
    pub const fn new(health: f32) -> Self {
        Self {
            health,
            absorption: 0.0,
            hurt_time: 0,
            death_time: 0,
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
        entity.insert(Dying::new(DyingState {
            death_time: initial.death_time,
        }));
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
            work.settle();
        }
    });
}

pub(crate) fn follow_health(
    mut commands: Commands,
    target: Entity,
    health: &HealthState,
    dying: Option<Mut<Dying>>,
    start: DyingState,
) {
    match (health.has_health(), dying) {
        (true, Some(_)) => {
            commands.entity(target).remove::<Dying>();
        }
        (false, None) => {
            commands.entity(target).insert(Dying::new(start));
        }
        (false, Some(mut dying)) => {
            dying.set_if_neq(Dying::new(start));
        }
        (true, None) => {}
    }
}
