use mcrs_minecraft_block::block_schema::PropertySet;
use mcrs_minecraft_core::Direction;
use mcrs_voxel::{BlockPos, BlockStateId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceRequest {
    pub clicked: BlockPos,
    pub face: Direction,
    pub cursor: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub sneaking: bool,
    pub held: BlockStateId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub target: BlockPos,
    pub state: BlockStateId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteKind {
    Set,
    Adapt { listed: PropertySet },
    FollowUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WriteId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteResult {
    Written { state: BlockStateId, changed: bool },
    Refused(WriteRefusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteRefusal {
    Unloaded,
    OutsideWorld,
    NotPlaceable,
    Unsupported,
    Obstructed,
}
