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
    Place,
    Adapt { listed: PropertySet },
}
