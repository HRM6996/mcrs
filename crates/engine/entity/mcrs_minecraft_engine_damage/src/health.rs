use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::system::Commands;
use bevy_ecs::world::DeferredWorld;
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

    #[must_use]
    pub const fn has_health(&self) -> bool {
        self.state.has_health()
    }
}

#[derive(Component, Debug, PartialEq)]
#[component(on_insert = track_inserted_timers)]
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
    cause: DyingCause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DyingCause {
    Death,
    NoHealth,
}

impl Dying {
    pub(crate) const fn new(state: DyingState, cause: DyingCause) -> Self {
        Self { state, cause }
    }

    #[must_use]
    pub const fn state(&self) -> &DyingState {
        &self.state
    }

    #[must_use]
    pub const fn died(&self) -> bool {
        matches!(self.cause, DyingCause::Death)
    }

    pub(crate) const fn with_state(&self, state: DyingState) -> Self {
        Self {
            state,
            cause: self.cause,
        }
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

pub(crate) fn follow_health(
    mut commands: Commands,
    work: Option<&mut TimerWork>,
    target: Entity,
    player: bool,
    health: &HealthState,
    timers: &HurtTimersState,
    dying: Option<&Dying>,
) {
    match (health.has_health(), dying) {
        (true, Some(_)) => {
            commands.entity(target).remove::<Dying>();
        }
        (false, None) => {
            commands
                .entity(target)
                .insert(Dying::new(DyingState::default(), DyingCause::Death));
        }
        (true, None) | (false, Some(_)) => {}
    }
    if let Some(work) = work
        && needs_timer_work(health, timers)
    {
        work.add(target, player);
    }
}

const fn needs_timer_work(health: &HealthState, timers: &HurtTimersState) -> bool {
    timers.is_counting() || !health.has_health()
}

fn track_inserted_timers(mut world: DeferredWorld, context: HookContext) {
    let Ok(entity) = world.get_entity(context.entity) else {
        return;
    };
    let (Some(health), Some(timers)) = (entity.get::<Health>(), entity.get::<HurtTimers>()) else {
        return;
    };
    if !needs_timer_work(health.state(), timers.state()) {
        return;
    }
    let player = entity.contains::<Player>();
    if let Some(mut work) = world.get_resource_mut::<TimerWork>() {
        work.add(context.entity, player);
    }
}
