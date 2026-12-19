use core::fmt;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_utils::Parallel;
use glam::DVec3;
use mcrs_minecraft_engine_damage::CrowdMember;
use mcrs_minecraft_entity_key::EntityUuid;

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
struct CrowdList {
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

impl CrowdList {
    fn push(&mut self, candidate: CrowdCandidate, members: impl Iterator<Item = CrowdMember>) {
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
    queues: Parallel<CrowdList>,
    queued: usize,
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

    pub(crate) fn push(
        &self,
        candidate: CrowdCandidate,
        members: impl Iterator<Item = CrowdMember>,
    ) {
        self.queues.scope(|list| list.push(candidate, members));
    }

    pub(crate) fn count(&mut self) {
        self.queued = self.queues.iter_mut().map(|list| list.entries.len()).sum();
    }

    pub(crate) fn is_queued(&self) -> bool {
        self.queued != 0
    }

    pub(crate) fn collect(&mut self) {
        let Self {
            queues,
            queued,
            sorted,
            members,
        } = self;
        *queued = 0;
        sorted.clear();
        members.clear();
        for list in queues.iter_mut() {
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
