use mcrs_minecraft_block::block_schema::PropertySet;
use mcrs_voxel::BlockStateId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub state: BlockStateId,
    pub stays: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteKind {
    Set,
    Place { expected: BlockStateId },
    Adapt { listed: PropertySet },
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
    TargetChanged,
    Unsupported,
    Obstructed,
}
