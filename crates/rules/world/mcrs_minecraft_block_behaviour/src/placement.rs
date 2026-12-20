use mcrs_minecraft_core::direction::DirectionSet;
use mcrs_voxel::BlockStateId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub state: BlockStateId,
    pub stays: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub sides: DirectionSet,
    pub up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteKind {
    Set,
    Place,
    Adapt { given: Given },
}
