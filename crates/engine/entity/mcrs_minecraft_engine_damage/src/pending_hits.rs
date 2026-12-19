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
    pub(crate) requests: Vec<DamageRequest>,
    pub(crate) members: Vec<CrowdMember>,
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
        self.requests.push(DamageRequest {
            target,
            position,
            hit,
            writer,
            tick,
            sequence: u32::try_from(self.requests.len()).unwrap_or(u32::MAX),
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

    pub(crate) fn clear(&mut self) {
        self.requests.clear();
        self.members.clear();
    }
}

pub(crate) fn has_pending_hits(pending: Res<PendingHits>) -> bool {
    !pending.is_empty()
}
