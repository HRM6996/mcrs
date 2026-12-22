use bevy::prelude::*;
use mcrs_minecraft_engine_bus::GameTime;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundBlockDestruction;
use mcrs_voxel::BlockPos;

const MAX_STAGE: u8 = 9;
const MAX_PROGRESS: i8 = 9;
const EXPIRY_TICKS: i64 = 400;
const EXPIRY_PERIOD: i64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BlockCrack {
    entity_id: i32,
    pos: BlockPos,
    stage: u8,
    updated_tick: i64,
}

#[derive(Resource, Default, Debug)]
pub(crate) struct BlockDestructions {
    local: Option<BlockCrack>,
    remote: Vec<BlockCrack>,
}

impl BlockDestructions {
    pub(crate) fn set_local(&mut self, entity_id: i32, pos: BlockPos, stage: u8, tick: i64) {
        self.remote.retain(|crack| crack.entity_id != entity_id);
        if stage <= MAX_STAGE {
            self.local = Some(BlockCrack {
                entity_id,
                pos,
                stage,
                updated_tick: tick,
            });
        } else {
            self.local = None;
        }
    }

    pub(crate) fn clear_local(&mut self) {
        self.local = None;
    }

    fn apply_remote(&mut self, entity_id: i32, pos: BlockPos, progress: i8, tick: i64) {
        let valid = (0..=MAX_PROGRESS).contains(&progress);
        let stage = u8::try_from(progress).unwrap_or(0);
        if self.local.is_some_and(|crack| crack.entity_id == entity_id) {
            if valid {
                self.set_local(entity_id, pos, stage, tick);
            } else {
                self.local = None;
            }
            return;
        }
        if !valid {
            self.remote.retain(|crack| crack.entity_id != entity_id);
            return;
        }
        if let Some(existing) = self
            .remote
            .iter_mut()
            .find(|crack| crack.entity_id == entity_id)
        {
            existing.pos = pos;
            existing.stage = stage;
            existing.updated_tick = tick;
        } else {
            self.remote.push(BlockCrack {
                entity_id,
                pos,
                stage,
                updated_tick: tick,
            });
        }
    }

    fn expire(&mut self, world_time: i64) {
        if let Some(local) = self.local
            && world_time.saturating_sub(local.updated_tick) > EXPIRY_TICKS
        {
            self.local = None;
        }
        self.remote
            .retain(|crack| world_time.saturating_sub(crack.updated_tick) <= EXPIRY_TICKS);
    }

    pub(crate) fn clear(&mut self) {
        self.local = None;
        self.remote.clear();
    }

    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.local.is_none() && self.remote.is_empty()
    }

    #[cfg(test)]
    #[must_use]
    fn winner_at(&self, pos: BlockPos) -> Option<BlockCrack> {
        self.iter()
            .filter(|crack| crack.pos == pos)
            .max_by_key(|crack| (crack.stage, crack.entity_id))
    }

    pub(crate) fn has_local(&self) -> bool {
        self.local.is_some()
    }

    fn has_entity(&self, entity_id: i32) -> bool {
        self.iter().any(|crack| crack.entity_id == entity_id)
    }

    fn has_expired(&self, world_time: i64) -> bool {
        self.iter()
            .any(|crack| world_time.saturating_sub(crack.updated_tick) > EXPIRY_TICKS)
    }

    #[cfg(test)]
    #[must_use]
    fn stage_at(&self, pos: BlockPos) -> Option<u8> {
        self.winner_at(pos).map(|crack| crack.stage)
    }

    fn iter(&self) -> impl Iterator<Item = BlockCrack> + '_ {
        self.local.into_iter().chain(self.remote.iter().copied())
    }
}

pub(crate) fn has_destructions(destructions: Res<BlockDestructions>) -> bool {
    !destructions.is_empty()
}

pub(crate) fn on_block_destruction(
    event: On<Received<ClientboundBlockDestruction>>,
    time: Option<Res<GameTime>>,
    mut destructions: ResMut<BlockDestructions>,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let valid = (0..=MAX_PROGRESS).contains(&packet.progress);
    if !valid && !destructions.has_entity(packet.id.0) {
        return;
    }
    let tick = time.map_or(0, |time| time.0);
    destructions.apply_remote(packet.id.0, packet.pos, packet.progress, tick);
}

pub(crate) fn expire_destructions(
    time: Option<Res<GameTime>>,
    mut destructions: ResMut<BlockDestructions>,
) {
    let Some(world_time) = time.map(|time| time.0) else {
        return;
    };
    if world_time.checked_rem_euclid(EXPIRY_PERIOD) != Some(0)
        || !destructions.has_expired(world_time)
    {
        return;
    }
    destructions.expire(world_time);
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: BlockPos = BlockPos::new(1, 2, 3);
    const B: BlockPos = BlockPos::new(4, 5, 6);

    #[test]
    fn cbk_dst_002_tracks_one_crack_per_entity_and_removes_invalid_stages() {
        let mut cracks = BlockDestructions::default();
        cracks.apply_remote(10, A, 3, 1);
        assert_eq!(cracks.stage_at(A), Some(3));

        cracks.apply_remote(10, B, 7, 5);
        assert_eq!(cracks.stage_at(A), None);
        assert_eq!(cracks.stage_at(B), Some(7));

        cracks.apply_remote(10, B, 10, 6);
        assert!(cracks.is_empty());

        cracks.apply_remote(10, A, 4, 7);
        cracks.apply_remote(10, A, -1, 8);
        assert!(cracks.is_empty());

        cracks.set_local(99, A, 2, 9);
        cracks.apply_remote(99, B, 5, 10);
        assert_eq!(cracks.stage_at(A), None);
        assert_eq!(cracks.stage_at(B), Some(5));
        cracks.apply_remote(99, B, -1, 11);
        assert!(cracks.is_empty());

        cracks.apply_remote(50, A, 2, 12);
        cracks.set_local(50, B, 6, 13);
        assert_eq!(cracks.stage_at(A), None);
        assert_eq!(cracks.stage_at(B), Some(6));
        assert_eq!(cracks.iter().count(), 1);
        cracks.clear_local();
        assert!(cracks.is_empty());
    }

    #[test]
    fn cbk_dst_003_picks_highest_stage_then_highest_entity_id() {
        let mut cracks = BlockDestructions::default();
        cracks.apply_remote(2, A, 5, 0);
        cracks.apply_remote(8, A, 5, 0);
        assert_eq!(
            cracks.winner_at(A),
            Some(BlockCrack {
                entity_id: 8,
                pos: A,
                stage: 5,
                updated_tick: 0,
            })
        );

        cracks.set_local(1, A, 6, 0);
        assert_eq!(
            cracks.winner_at(A),
            Some(BlockCrack {
                entity_id: 1,
                pos: A,
                stage: 6,
                updated_tick: 0,
            })
        );
    }

    #[test]
    fn cbk_dst_004_expires_stale_cracks_on_twenty_tick_boundaries_only() {
        let mut app = App::new();
        let mut cracks = BlockDestructions::default();
        cracks.apply_remote(1, A, 3, 100);
        cracks.apply_remote(2, B, 4, 120);
        app.insert_resource(cracks);
        app.add_systems(Update, expire_destructions);

        app.insert_resource(GameTime(500));
        app.update();
        assert_eq!(
            app.world().resource::<BlockDestructions>().stage_at(A),
            Some(3)
        );

        app.insert_resource(GameTime(501));
        app.update();
        assert_eq!(
            app.world().resource::<BlockDestructions>().stage_at(A),
            Some(3)
        );

        app.insert_resource(GameTime(520));
        app.update();
        assert_eq!(
            app.world().resource::<BlockDestructions>().stage_at(A),
            None
        );
        assert_eq!(
            app.world().resource::<BlockDestructions>().stage_at(B),
            Some(4)
        );
    }
}
