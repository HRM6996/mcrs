use bevy::prelude::*;
use glam::DVec3;
use mcrs_minecraft_block::definition::{BlockDefinitions, Blocks, FluidState};
use mcrs_minecraft_block::placement_filter::FaceTest;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_block_support::face_passes;
use mcrs_minecraft_client_camera::{FovOptions, PlayerCamera};
use mcrs_minecraft_client_column::AIR;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_render_frame::CameraOrigin;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::{BlockPos, BlockStateId};

pub use mcrs_minecraft_fog::CameraMedium;
pub use mcrs_minecraft_render_frame::ActiveCameraMedium;

const NEAR_PLANE: f64 = 0.05;
const FLUID_HEIGHT_DIVISOR: f64 = 9.0;
const DEFAULT_ASPECT_RATIO: f64 = 16.0 / 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraMediumProbe {
    pub position: DVec3,
    pub forward: DVec3,
    pub up: DVec3,
    pub left: DVec3,
    pub fov_option_degrees: f64,
    pub aspect_ratio: f64,
}

#[must_use]
pub fn detect_camera_medium(
    probe: CameraMediumProbe,
    blocks: &BlockDefinitions,
    read_block: impl Fn(BlockPos) -> BlockStateId,
) -> CameraMedium {
    let water_id = Fluid::Water.id();
    let lava_id = Fluid::Lava.id();
    let powder_snow_id = Block::PowderSnow.id();

    let cell = block_pos_of(probe.position);
    let cell_state = read_block(cell);
    if let Some(fluid) = blocks.state(cell_state).fluid
        && fluid.fluid == water_id
    {
        let height = fluid_surface_height(cell, fluid, blocks, &read_block);
        if probe.position.y < f64::from(cell.y) + height {
            return CameraMedium::Water;
        }
    }

    let half_height = NEAR_PLANE * (probe.fov_option_degrees.to_radians() * 0.5).tan();
    let half_width = half_height * probe.aspect_ratio;
    let near = NEAR_PLANE * probe.forward;
    let points = [
        probe.position + near,
        probe.position + near + half_height * probe.up + half_width * probe.left,
        probe.position + near + half_height * probe.up - half_width * probe.left,
        probe.position + near - half_height * probe.up + half_width * probe.left,
        probe.position + near - half_height * probe.up - half_width * probe.left,
    ];

    for point in points {
        let pt_cell = block_pos_of(point);
        let state = read_block(pt_cell);
        let fluid = blocks.state(state).fluid;
        if let Some(fluid) = fluid
            && fluid.fluid == lava_id
        {
            let height = fluid_surface_height(pt_cell, fluid, blocks, &read_block);
            if point.y <= f64::from(pt_cell.y) + height {
                return CameraMedium::Lava;
            }
            continue;
        }
        if fluid.is_none_or(|fluid| fluid.fluid == water_id)
            && blocks.block_index(state) == Some(powder_snow_id)
        {
            return CameraMedium::PowderSnow;
        }
    }

    CameraMedium::Air
}

fn block_pos_of(point: DVec3) -> BlockPos {
    BlockPos::new(
        point.x.floor() as i32,
        point.y.floor() as i32,
        point.z.floor() as i32,
    )
}

fn fluid_surface_height(
    cell: BlockPos,
    fluid: FluidState,
    blocks: &BlockDefinitions,
    read_block: &impl Fn(BlockPos) -> BlockStateId,
) -> f64 {
    let above_pos = BlockPos::new(cell.x, cell.y.saturating_add(1), cell.z);
    let above = read_block(above_pos);
    if fluid.source {
        let support = blocks.support_shape(above);
        if face_passes(blocks.shape(support), Direction::Down, FaceTest::Full) {
            return 1.0;
        }
    }
    if blocks
        .state(above)
        .fluid
        .is_some_and(|above_fluid| above_fluid.fluid == fluid.fluid)
    {
        return 1.0;
    }
    f64::from(fluid.level) / FLUID_HEIGHT_DIVISOR
}

pub(crate) fn update_camera_medium(
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    options: Option<Res<FovOptions>>,
    origin: Option<Res<CameraOrigin>>,
    camera: Query<(&GlobalTransform, &Projection), With<PlayerCamera>>,
    mut medium: ResMut<ActiveCameraMedium>,
) {
    let (Some(blocks), Some(store), Ok((transform, projection))) = (blocks, store, camera.single())
    else {
        medium.set_if_neq(ActiveCameraMedium(CameraMedium::Air));
        return;
    };
    let position = match origin {
        Some(origin) => origin.section.as_dvec3() * 16.0 + origin.offset.as_dvec3(),
        None => transform.translation().as_dvec3(),
    };
    if !position.is_finite() {
        medium.set_if_neq(ActiveCameraMedium(CameraMedium::Air));
        return;
    }
    let aspect_ratio = match projection {
        Projection::Perspective(perspective) if perspective.aspect_ratio.is_finite() => {
            f64::from(perspective.aspect_ratio)
        }
        _ => DEFAULT_ASPECT_RATIO,
    };
    let fov_option_degrees = f64::from(options.map_or(70, |options| options.fov));
    let probe = CameraMediumProbe {
        position,
        forward: transform.forward().as_dvec3(),
        up: transform.up().as_dvec3(),
        left: transform.left().as_dvec3(),
        fov_option_degrees,
        aspect_ratio,
    };
    let detected = detect_camera_medium(probe, &blocks, |pos| match store.block(pos) {
        Ok(state) => state,
        Err(Unavailable::Outside | Unavailable::Unloaded | Unavailable::Foreign) => AIR,
    });
    medium.set_if_neq(ActiveCameraMedium(detected));
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mcrs_minecraft_registry_fixtures::blocks;

    use super::*;

    fn probe_at(position: DVec3) -> CameraMediumProbe {
        CameraMediumProbe {
            position,
            forward: DVec3::NEG_Z,
            up: DVec3::Y,
            left: DVec3::NEG_X,
            fov_option_degrees: 70.0,
            aspect_ratio: 16.0 / 9.0,
        }
    }

    fn single_cell(at: BlockPos, state: BlockStateId) -> impl Fn(BlockPos) -> BlockStateId {
        move |pos| if pos == at { state } else { AIR }
    }

    fn from_cells(cells: &[(BlockPos, BlockStateId)]) -> HashMap<BlockPos, BlockStateId> {
        cells.iter().copied().collect()
    }

    #[test]
    fn camera_medium_strict_water_surface_and_waterlogged() {
        let defs = blocks();
        let water = defs.default_state("minecraft:water").unwrap();
        let lava = defs.default_state("minecraft:lava").unwrap();
        let powder_snow = defs.default_state("minecraft:powder_snow").unwrap();
        let stone = defs.default_state("minecraft:stone").unwrap();
        let slab = defs.block("minecraft:oak_slab").unwrap();
        let waterlogged_slab = slab
            .with_text(slab.default_state_id, "waterlogged", "true")
            .unwrap();

        let h = 8.0 / 9.0;
        let origin = BlockPos::new(0, 64, 0);
        let world_water = single_cell(origin, water);
        assert_eq!(
            detect_camera_medium(probe_at(DVec3::new(0.5, 64.0 + h, 0.5)), defs, &world_water),
            CameraMedium::Air
        );
        assert_eq!(
            detect_camera_medium(
                probe_at(DVec3::new(0.5, 64.0 + h - 1e-6, 0.5)),
                defs,
                &world_water,
            ),
            CameraMedium::Water
        );

        let pitched_into_water = CameraMediumProbe {
            position: DVec3::new(0.5, 64.0 + h + 0.01, 0.5),
            forward: DVec3::NEG_Y,
            up: DVec3::Z,
            ..probe_at(DVec3::ZERO)
        };
        assert_eq!(
            detect_camera_medium(pitched_into_water, defs, &world_water),
            CameraMedium::Air
        );

        let capped = from_cells(&[(origin, water), (BlockPos::new(0, 65, 0), stone)]);
        assert_eq!(
            detect_camera_medium(probe_at(DVec3::new(0.5, 64.95, 0.5)), defs, |pos| {
                capped.get(&pos).copied().unwrap_or(AIR)
            }),
            CameraMedium::Water
        );

        let world_waterlogged = single_cell(origin, waterlogged_slab);
        assert_eq!(
            detect_camera_medium(
                probe_at(DVec3::new(0.5, 64.0 + h - 1e-4, 0.5)),
                defs,
                &world_waterlogged,
            ),
            CameraMedium::Water
        );
        assert_eq!(
            detect_camera_medium(
                probe_at(DVec3::new(0.5, 64.0 + h, 0.5)),
                defs,
                &world_waterlogged,
            ),
            CameraMedium::Air
        );

        let lava_cell = single_cell(BlockPos::new(0, 64, -1), lava);
        assert_eq!(
            detect_camera_medium(probe_at(DVec3::new(0.5, 64.5, 0.02)), defs, lava_cell),
            CameraMedium::Lava
        );

        let split = from_cells(&[
            (BlockPos::new(0, 64, -1), powder_snow),
            (BlockPos::new(1, 64, -1), lava),
        ]);
        let split_probe = CameraMediumProbe {
            position: DVec3::new(0.98, 64.5, 0.02),
            fov_option_degrees: 90.0,
            ..probe_at(DVec3::ZERO)
        };
        assert_eq!(
            detect_camera_medium(split_probe, defs, |pos| {
                split.get(&pos).copied().unwrap_or(AIR)
            }),
            CameraMedium::PowderSnow
        );
    }
}
