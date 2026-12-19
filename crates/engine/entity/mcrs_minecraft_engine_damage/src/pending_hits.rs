use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::Res;
use glam::DVec3;
use mcrs_minecraft_damage::Hit;
use mcrs_minecraft_entity_key::WriterKey;

use crate::DamageRequest;
use crate::crowd_count::{Crowd, CrowdCount, CrowdMember};

#[derive(Resource, Clone, Debug, Default)]
pub struct PendingHits {
    requests: Vec<DamageRequest>,
    pub(crate) members: Vec<CrowdMember>,
    next_sequence: u32,
}

impl PendingHits {
    pub fn push(
        &mut self,
        target: Entity,
        position: DVec3,
        writer: WriterKey,
        tick: u64,
        hit: Hit,
        crowd: Option<Crowd<'_>>,
    ) {
        let crowd = crowd.map(|crowd| {
            let start = self.members.len();
            self.members.extend_from_slice(crowd.members);
            CrowdCount {
                start,
                end: self.members.len(),
                candidates: crowd.candidates,
                free: crowd.free,
                limit: crowd.limit,
            }
        });
        let sequence = self.next_sequence;
        self.next_sequence = sequence.saturating_add(1);
        self.requests.push(DamageRequest {
            target,
            position,
            hit,
            writer,
            tick,
            sequence,
            crowd,
        });
    }

    #[must_use]
    pub fn requests(&self) -> &[DamageRequest] {
        &self.requests
    }

    pub fn retain(&mut self, keep: impl FnMut(&DamageRequest) -> bool) {
        self.requests.retain(keep);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.requests.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.requests.is_empty()
    }

    pub(crate) fn remove_commands(&mut self) {
        self.requests.retain(|request| !request.of_command());
        if self.requests.is_empty() {
            self.clear();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.requests.clear();
        self.members.clear();
        self.next_sequence = 0;
    }
}

pub(crate) fn has_pending_hits(pending: Res<PendingHits>) -> bool {
    !pending.is_empty()
}
