use crate::camera_distance::{NEAR_PLANE, near_plane_half_height};
use bevy::math::{DVec3, IVec3};
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_block::{fluid_height, in_fluid};
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_fog::CameraMedium;
use mcrs_voxel::{BlockPos, BlockStateId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NearPlaneFrame {
    pub(crate) position: DVec3,
    pub(crate) forward: DVec3,
    pub(crate) up: DVec3,
    pub(crate) left: DVec3,
    pub(crate) option_fov_degrees: u8,
    pub(crate) aspect_ratio: f32,
}

pub(crate) fn is_in_water(
    blocks: &BlockDefinitions,
    point: DVec3,
    read: impl Fn(BlockPos) -> BlockStateId,
) -> bool {
    in_fluid(blocks, Fluid::Water.id(), point, |pos| Some(read(pos)))
}

pub(crate) fn detect_medium(
    blocks: &BlockDefinitions,
    frame: NearPlaneFrame,
    read: impl Fn(BlockPos) -> BlockStateId,
) -> CameraMedium {
    if is_in_water(blocks, frame.position, &read) {
        return CameraMedium::Water;
    }
    let h = f64::from(near_plane_half_height(f32::from(frame.option_fov_degrees)));
    let w = h * f64::from(frame.aspect_ratio);
    let center = frame.position + frame.forward * f64::from(NEAR_PLANE);
    let (up, left) = (frame.up * h, frame.left * w);
    for point in [
        center,
        center + up + left,
        center + up - left,
        center - up + left,
        center - up - left,
    ] {
        let cell = BlockPos::from(point);
        let state = read(cell);
        let lava = blocks
            .state(state)
            .fluid
            .is_some_and(|fluid| fluid.fluid == Fluid::Lava.id());
        if lava {
            let height = fluid_height(blocks, state, read(cell + IVec3::Y)).unwrap_or(0.0);
            if point.y <= f64::from(cell.y) + height {
                return CameraMedium::Lava;
            }
        } else if blocks.block_index(state) == Some(Block::PowderSnow.id()) {
            return CameraMedium::PowderSnow;
        }
    }
    CameraMedium::Air
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_registry_fixtures::{block_state, corpus};

    fn frame(position: DVec3) -> NearPlaneFrame {
        NearPlaneFrame {
            position,
            forward: DVec3::NEG_Z,
            up: DVec3::Y,
            left: DVec3::NEG_X,
            option_fov_degrees: 70,
            aspect_ratio: 16.0 / 9.0,
        }
    }

    fn world(cells: &[(BlockPos, BlockStateId)]) -> impl Fn(BlockPos) -> BlockStateId + '_ {
        move |pos| {
            cells
                .iter()
                .find(|(at, _)| *at == pos)
                .map_or(BlockStateId::AIR, |(_, state)| *state)
        }
    }

    #[test]
    fn detects_water_lava_and_powder_snow_boundaries() {
        let blocks = corpus();
        let water = block_state("minecraft:water", &[]);
        let lava = block_state("minecraft:lava", &[]);
        let snow = block_state("minecraft:powder_snow", &[]);
        let stone = block_state("minecraft:stone", &[]);
        let detect = |position: DVec3, cells: &[(BlockPos, BlockStateId)]| {
            detect_medium(blocks, frame(position), world(cells))
        };
        let surface = 62.0 + 8.0 / 9.0;
        let water_snow = [
            (BlockPos::new(0, 62, 0), water),
            (BlockPos::new(0, 63, 0), snow),
        ];
        assert_eq!(
            detect(DVec3::new(0.5, surface - 1e-4, 0.5), &water_snow),
            CameraMedium::Water
        );
        assert_eq!(
            detect(DVec3::new(0.5, surface, 0.5), &water_snow),
            CameraMedium::Air
        );
        assert_eq!(
            detect(DVec3::new(0.5, surface + 0.1, 0.5), &water_snow),
            CameraMedium::PowderSnow
        );

        let lava_cap = [
            (BlockPos::new(0, 10, 0), lava),
            (BlockPos::new(0, 11, 0), stone),
        ];
        assert_eq!(
            detect(DVec3::new(0.5, 11.0, 0.5), &lava_cap),
            CameraMedium::Lava
        );
        assert_eq!(
            detect(DVec3::new(0.5, 11.05, 0.5), &lava_cap),
            CameraMedium::Air
        );
        assert_eq!(
            detect(
                DVec3::new(0.5, 10.95, 0.5),
                &[(BlockPos::new(0, 10, 0), lava)]
            ),
            CameraMedium::Air
        );

        assert_eq!(
            detect(
                DVec3::new(0.5, surface + 0.01, 0.5),
                &[(BlockPos::new(0, 62, 0), water)]
            ),
            CameraMedium::Air
        );

        let snow_before_lava = [
            (BlockPos::new(0, 10, 1), lava),
            (BlockPos::new(0, 10, 0), snow),
        ];
        assert_eq!(
            detect(DVec3::new(0.5, 10.5, 0.99), &snow_before_lava),
            CameraMedium::PowderSnow
        );
    }
}
