use crate::definition::{BlockDefinitions, FluidState};
use glam::{DVec3, IVec3};
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_core::Direction;
use mcrs_voxel::{BlockPos, BlockStateId};

const FLUID_BOX_INSET: f64 = 0.001;
const LOADED_MARGIN: f64 = 1.0;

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

pub fn camera_in_water(
    defs: &BlockDefinitions,
    camera: DVec3,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let cell = BlockPos::from(camera);
    read(cell)
        .and_then(|state| water_surface(defs, cell, state, &read))
        .is_some_and(|surface| camera.y < surface)
}

pub fn body_in_water(
    defs: &BlockDefinitions,
    min: DVec3,
    max: DVec3,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let min = min + FLUID_BOX_INSET;
    let (first, last) = (BlockPos::from(min), BlockPos::from(max - FLUID_BOX_INSET));
    (first.y..=last.y)
        .flat_map(|y| (first.z..=last.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| (first.x..=last.x).map(move |x| BlockPos::new(x, y, z)))
        .any(|cell| {
            read(cell)
                .and_then(|state| water_surface(defs, cell, state, &read))
                .is_some_and(|surface| surface >= min.y)
        })
}

pub fn eyes_in_water(
    defs: &BlockDefinitions,
    eye: DVec3,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let at_eye = read(BlockPos::from(eye)).unwrap_or(BlockStateId::AIR);
    water_covers(defs, eye, at_eye, &read)
}

pub fn eyes_submerged(
    defs: &BlockDefinitions,
    eye: DVec3,
    body_width: f32,
    read: impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let Some(at_eye) = read(BlockPos::from(eye)) else {
        return false;
    };
    let in_bubble_column = defs.block_index(at_eye) == Some(Block::BubbleColumn.id());
    !in_bubble_column
        && water_covers(defs, eye, at_eye, &read)
        && surroundings_loaded(eye, body_width, &read)
}

fn surroundings_loaded(
    eye: DVec3,
    body_width: f32,
    read: &impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let reach = f64::from(body_width) / 2.0 - FLUID_BOX_INSET + LOADED_MARGIN;
    [
        (-reach, -reach),
        (-reach, reach),
        (reach, -reach),
        (reach, reach),
    ]
    .into_iter()
    .all(|(x, z)| read(BlockPos::from(eye + DVec3::new(x, 0.0, z))).is_some())
}

fn water_covers(
    defs: &BlockDefinitions,
    eye: DVec3,
    at_eye: BlockStateId,
    read: &impl Fn(BlockPos) -> Option<BlockStateId>,
) -> bool {
    let cell = BlockPos::from(eye);
    let below = cell - IVec3::Y;
    let covers = |cell, state| {
        water_surface(defs, cell, state, read).is_some_and(|surface| eye.y <= surface)
    };
    covers(cell, at_eye)
        || (eye.y <= f64::from(cell.y) && read(below).is_some_and(|state| covers(below, state)))
}

fn water_surface(
    defs: &BlockDefinitions,
    cell: BlockPos,
    state: BlockStateId,
    read: &impl Fn(BlockPos) -> Option<BlockStateId>,
) -> Option<f64> {
    let water = defs
        .state(state)
        .fluid
        .filter(|held| held.fluid == Fluid::Water.id())?;
    let above = read(cell + IVec3::Y).unwrap_or(BlockStateId::AIR);
    Some(f64::from(cell.y) + fluid_height(defs, water, above))
}
