use crate::definition::{BlockDefinitions, FluidState};
use glam::{DVec3, IVec3};
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_core::Direction;
use mcrs_voxel::{BlockPos, BlockStateId};

#[must_use]
pub fn fluid_height(defs: &BlockDefinitions, fluid: FluidState, above: BlockStateId) -> f64 {
    let same_above = defs
        .state(above)
        .fluid
        .is_some_and(|other| other.fluid == fluid.fluid);
    if (fluid.source && defs.full_faces(above).contains(Direction::Down)) || same_above {
        1.0
    } else {
        f64::from(fluid.level) / 9.0
    }
}

pub fn in_water(
    defs: &BlockDefinitions,
    point: DVec3,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let cell = BlockPos::from(point);
    let Some(water) = read(cell)
        .and_then(|state| defs.state(state).fluid)
        .filter(|held| held.fluid == Fluid::Water.id())
    else {
        return false;
    };
    let above = read(cell + IVec3::Y).unwrap_or(BlockStateId::AIR);
    point.y < f64::from(cell.y) + fluid_height(defs, water, above)
}
