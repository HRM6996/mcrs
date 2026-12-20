use crate::definition::BlockDefinitions;
use glam::{DVec3, IVec3};
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_resource_id::Id;
use mcrs_voxel::{BlockPos, BlockStateId};

pub fn fluid_height(
    defs: &BlockDefinitions,
    state: BlockStateId,
    above: BlockStateId,
) -> Option<f64> {
    let fluid = defs.state(state).fluid?;
    let same_above = defs
        .state(above)
        .fluid
        .is_some_and(|other| other.fluid == fluid.fluid);
    if (fluid.source && defs.full_faces(above).contains(Direction::Down)) || same_above {
        Some(1.0)
    } else {
        Some(f64::from(fluid.level) / 9.0)
    }
}

pub fn in_fluid(
    defs: &BlockDefinitions,
    fluid: Id<Fluid>,
    point: DVec3,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let cell = BlockPos::from(point);
    let Some(state) = read(cell) else {
        return false;
    };
    let above = read(cell + IVec3::Y).unwrap_or(BlockStateId::AIR);
    defs.state(state)
        .fluid
        .is_some_and(|held| held.fluid == fluid)
        && fluid_height(defs, state, above)
            .is_some_and(|height| point.y < f64::from(cell.y) + height)
}
