use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut, SystemParam};
use mcrs_minecraft_engine_block_update::BlockSetRequest;
use mcrs_minecraft_engine_section::DimensionView;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::{BlockPos, BlockStateId};
use rustc_hash::FxHashMap;

#[derive(Resource, Default)]
pub struct PendingWrites(FxHashMap<BlockPos, BlockStateId>);

impl PendingWrites {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(SystemParam)]
pub struct BlockWrites<'w> {
    pending: ResMut<'w, PendingWrites>,
    requests: MessageWriter<'w, BlockSetRequest>,
}

impl BlockWrites<'_> {
    pub fn set(&mut self, dimension: Entity, pos: BlockPos, state: BlockStateId) {
        self.pending.0.insert(pos, state);
        self.requests
            .write(BlockSetRequest::set(dimension, pos, state));
    }

    pub fn place(&mut self, dimension: Entity, pos: BlockPos, state: BlockStateId) {
        self.pending.0.insert(pos, state);
        self.requests
            .write(BlockSetRequest::place(dimension, pos, state));
    }

    pub fn block(
        &self,
        view: &DimensionView<'_>,
        pos: BlockPos,
    ) -> Result<BlockStateId, Unavailable> {
        match self.pending.0.get(&pos) {
            Some(&state) => Ok(state),
            None => view.block(pos),
        }
    }

    pub fn is_pending(&self, pos: BlockPos) -> bool {
        self.pending.0.contains_key(&pos)
    }
}

pub(crate) fn pending_writes_empty(pending: Res<PendingWrites>) -> bool {
    pending.is_empty()
}

pub(crate) fn clear_pending_writes(mut pending: ResMut<PendingWrites>) {
    pending.clear();
}
