use core::fmt;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use glam::DVec3;
use mcrs_minecraft_engine_damage::CrowdMember;
use mcrs_minecraft_entity_key::EntityUuid;

use crate::pass_queue::PassQueue;
use crate::pass_queue::QueueList;
use crate::pass_queue::QueueWriter;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrowdCandidate {
    pub entity: Entity,
    pub key: EntityUuid,
    pub position: DVec3,
    pub candidates: u32,
    pub free: u32,
    start: usize,
    end: usize,
}

#[derive(Default)]
pub(crate) struct CrowdList {
    entries: Vec<CrowdCandidate>,
    members: Vec<CrowdMember>,
}

impl CrowdCandidate {
    pub(crate) fn new(
        entity: Entity,
        key: EntityUuid,
        position: DVec3,
        candidates: u32,
        free: u32,
    ) -> Self {
        Self {
            entity,
            key,
            position,
            candidates,
            free,
            start: 0,
            end: 0,
        }
    }
}

impl QueueList for CrowdList {
    fn len(&self) -> usize {
        self.entries.len()
    }
}

impl CrowdList {
    pub(crate) fn push(
        &mut self,
        candidate: CrowdCandidate,
        members: impl Iterator<Item = CrowdMember>,
    ) {
        let start = self.members.len();
        self.members.extend(members);
        self.entries.push(CrowdCandidate {
            start,
            end: self.members.len(),
            ..candidate
        });
    }
}

#[derive(Resource, Default)]
pub struct CrowdCandidates {
    queues: PassQueue<CrowdList>,
    sorted: Vec<CrowdCandidate>,
    members: Vec<CrowdMember>,
}

impl CrowdCandidates {
    #[must_use]
    pub fn entries(&self) -> &[CrowdCandidate] {
        &self.sorted
    }

    #[must_use]
    pub fn members(&self, candidate: &CrowdCandidate) -> &[CrowdMember] {
        self.members
            .get(candidate.start..candidate.end)
            .unwrap_or_default()
    }

    pub(crate) fn writer(&mut self) -> QueueWriter<'_, CrowdList> {
        self.queues.writer()
    }

    pub(crate) fn is_queued(&self) -> bool {
        !self.queues.is_empty()
    }

    pub(crate) fn collect(&mut self) {
        let Self {
            queues,
            sorted,
            members,
        } = self;
        sorted.clear();
        members.clear();
        for list in queues.drain_lists() {
            let base = members.len();
            members.append(&mut list.members);
            sorted.extend(list.entries.drain(..).map(|entry| CrowdCandidate {
                start: entry.start + base,
                end: entry.end + base,
                ..entry
            }));
        }
        sorted.sort_unstable_by_key(|candidate| candidate.key);
    }
}

impl fmt::Debug for CrowdCandidates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CrowdCandidates")
            .field("sorted", &self.sorted)
            .field("members", &self.members)
            .finish_non_exhaustive()
    }
}
