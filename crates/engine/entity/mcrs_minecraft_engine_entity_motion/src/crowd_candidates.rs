use core::fmt;

use crate::pass_queue::PassQueue;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use mcrs_minecraft_collision_query::GridRow;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrowdCandidate {
    pub entity: Entity,
    pub own: GridRow,
    pub candidates: u32,
    pub free: u32,
}

#[derive(Resource, Default)]
pub struct CrowdCandidates {
    pub(crate) queues: PassQueue<CrowdCandidate>,
    sorted: Vec<CrowdCandidate>,
}

impl CrowdCandidates {
    #[must_use]
    pub fn entries(&self) -> &[CrowdCandidate] {
        &self.sorted
    }

    pub(crate) fn collect(&mut self) {
        let Self { queues, sorted } = self;
        sorted.clear();
        sorted.extend(queues.drain());
        sorted.sort_unstable_by_key(|candidate| candidate.own.key);
    }
}

impl fmt::Debug for CrowdCandidates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CrowdCandidates")
            .field("sorted", &self.sorted)
            .finish_non_exhaustive()
    }
}
