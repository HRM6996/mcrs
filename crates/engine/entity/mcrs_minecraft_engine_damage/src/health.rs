use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Commands, EntityCommands};
use mcrs_minecraft_damage::{DyingState, HealthState, HitRecordState, HurtTimersState};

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

pub fn spawn_health(mut entity: EntityCommands, health: f32) {
    entity.insert_if_new((
        Health::new(HealthState::new(health)),
        HurtTimers::new(HurtTimersState::default()),
        HitRecord::new(HitRecordState::default()),
    ));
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
