use bevy::math::{DVec3, IVec3};
use bevy::prelude::Component;
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_client_column::AIR;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_fog::CameraMedium as Medium;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_minecraft_voxel_shape::{Aabb, FACE_MASK_EMPTY, FACE_MASK_FULL, FACE_RESOLUTION};
use mcrs_voxel::{BlockPos, BlockStateId};

const NEAR_PLANE: f64 = 0.05;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CameraMedium(pub Medium);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NearPlaneFrame {
    pub(crate) position: DVec3,
    pub(crate) forward: DVec3,
    pub(crate) up: DVec3,
    pub(crate) left: DVec3,
    pub(crate) option_fov_degrees: u8,
    pub(crate) aspect_ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FluidKind {
    Water,
    Lava,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CellSample {
    pub(crate) fluid: Option<(FluidKind, u8, bool)>,
    pub(crate) powder_snow: bool,
}

fn bottom_face_full(boxes: &[Aabb]) -> bool {
    let mut mask = FACE_MASK_EMPTY;
    let res = FACE_RESOLUTION as f32;
    for aabb in boxes {
        if aabb.min.y > 0.0 || aabb.max.y <= 0.0 {
            continue;
        }
        let x0 = (aabb.min.x.max(0.0) * res).round() as usize;
        let x1 = (aabb.max.x.min(1.0) * res).round() as usize;
        let z0 = (aabb.min.z.max(0.0) * res).round() as usize;
        let z1 = (aabb.max.z.min(1.0) * res).round() as usize;
        for z in z0..z1.min(FACE_RESOLUTION) {
            for x in x0..x1.min(FACE_RESOLUTION) {
                let bit = z * FACE_RESOLUTION + x;
                if let Some(word) = mask.get_mut(bit / 64) {
                    *word |= 1u64 << (bit % 64);
                }
            }
        }
    }
    mask == FACE_MASK_FULL
}

fn block_at(store: &ColumnStore, pos: BlockPos) -> BlockStateId {
    match store.block(pos) {
        Ok(state) => state,
        Err(Unavailable::Outside | Unavailable::Unloaded | Unavailable::Foreign) => AIR,
    }
}

pub(crate) fn bottom_sturdy_at(
    blocks: &BlockDefinitions,
    store: &ColumnStore,
    pos: BlockPos,
) -> bool {
    let state = block_at(store, pos);
    bottom_face_full(blocks.shape(blocks.support_shape(state)))
}

pub(crate) fn sample_cell(
    blocks: &BlockDefinitions,
    store: &ColumnStore,
    pos: BlockPos,
) -> CellSample {
    let state = block_at(store, pos);
    let data = blocks.state(state);
    let fluid = data.fluid.and_then(|f| {
        let kind = if f.fluid == Fluid::Water.id() {
            FluidKind::Water
        } else if f.fluid == Fluid::Lava.id() {
            FluidKind::Lava
        } else {
            return None;
        };
        Some((kind, f.level, f.source))
    });
    let powder_snow = blocks.block_index(state) == Some(Block::PowderSnow.id());
    CellSample { fluid, powder_snow }
}

fn surface_height(
    pos: BlockPos,
    fluid: (FluidKind, u8, bool),
    sample: &impl Fn(BlockPos) -> CellSample,
    bottom_sturdy: &impl Fn(BlockPos) -> bool,
) -> f64 {
    let (kind, level, source) = fluid;
    let above_pos = pos + IVec3::Y;
    if (source && bottom_sturdy(above_pos))
        || sample(above_pos).fluid.is_some_and(|(k, _, _)| k == kind)
    {
        1.0
    } else {
        f64::from(level) / 9.0
    }
}

fn cell_of(point: DVec3) -> BlockPos {
    let f = point.floor().as_ivec3();
    BlockPos::new(f.x, f.y, f.z)
}

pub(crate) fn is_in_water(
    point: DVec3,
    sample: impl Fn(BlockPos) -> CellSample,
    bottom_sturdy: impl Fn(BlockPos) -> bool,
) -> bool {
    let cell = cell_of(point);
    sample(cell)
        .fluid
        .filter(|(k, _, _)| *k == FluidKind::Water)
        .is_some_and(|fluid| {
            point.y < f64::from(cell.y) + surface_height(cell, fluid, &sample, &bottom_sturdy)
        })
}

pub(crate) fn detect_medium(
    frame: NearPlaneFrame,
    sample: impl Fn(BlockPos) -> CellSample,
    bottom_sturdy: impl Fn(BlockPos) -> bool,
) -> Medium {
    let cell = cell_of(frame.position);
    if let Some(fluid @ (FluidKind::Water, _, _)) = sample(cell).fluid
        && frame.position.y
            < f64::from(cell.y) + surface_height(cell, fluid, &sample, &bottom_sturdy)
    {
        return Medium::Water;
    }
    let h = NEAR_PLANE
        * (f64::from(frame.option_fov_degrees) * 0.5)
            .to_radians()
            .tan();
    let w = h * f64::from(frame.aspect_ratio);
    let center = frame.position + frame.forward * NEAR_PLANE;
    let (up, left) = (frame.up * h, frame.left * w);
    for point in [
        center,
        center + up + left,
        center + up - left,
        center - up + left,
        center - up - left,
    ] {
        let cell = cell_of(point);
        let s = sample(cell);
        match s.fluid {
            Some(fluid @ (FluidKind::Lava, _, _))
                if point.y
                    <= f64::from(cell.y) + surface_height(cell, fluid, &sample, &bottom_sturdy) =>
            {
                return Medium::Lava;
            }
            Some((FluidKind::Water, _, _)) | None if s.powder_snow => {
                return Medium::PowderSnow;
            }
            _ => {}
        }
    }
    Medium::Air
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3;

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

    #[test]
    fn detects_water_lava_and_powder_snow_boundaries() {
        let surface = 62.0 + 8.0 / 9.0;
        let water_snow = |p: BlockPos| CellSample {
            fluid: (p == BlockPos::new(0, 62, 0)).then_some((FluidKind::Water, 8, true)),
            powder_snow: p == BlockPos::new(0, 63, 0),
        };
        let none = |_| false;
        assert_eq!(
            detect_medium(
                frame(DVec3::new(0.5, surface - 1e-4, 0.5)),
                water_snow,
                none
            ),
            Medium::Water
        );
        assert_eq!(
            detect_medium(frame(DVec3::new(0.5, surface, 0.5)), water_snow, none),
            Medium::Air
        );
        assert_eq!(
            detect_medium(frame(DVec3::new(0.5, surface + 0.1, 0.5)), water_snow, none),
            Medium::PowderSnow
        );

        let lava_cap = |p: BlockPos| CellSample {
            fluid: (p == BlockPos::new(0, 10, 0)).then_some((FluidKind::Lava, 8, true)),
            powder_snow: p == BlockPos::new(0, 10, 0),
        };
        let cap = |p: BlockPos| p == BlockPos::new(0, 11, 0);
        assert_eq!(
            detect_medium(frame(DVec3::new(0.5, 11.0, 0.5)), lava_cap, cap),
            Medium::Lava
        );
        assert_eq!(
            detect_medium(frame(DVec3::new(0.5, 11.05, 0.5)), lava_cap, cap),
            Medium::Air
        );
        let lava_uncapped = |p: BlockPos| CellSample {
            fluid: (p == BlockPos::new(0, 10, 0)).then_some((FluidKind::Lava, 8, true)),
            powder_snow: p == BlockPos::new(0, 10, 0),
        };
        assert_eq!(
            detect_medium(frame(DVec3::new(0.5, 10.95, 0.5)), lava_uncapped, none),
            Medium::Air
        );

        let water_below_corner = |p: BlockPos| CellSample {
            fluid: (p == BlockPos::new(0, 62, 0)).then_some((FluidKind::Water, 8, true)),
            powder_snow: false,
        };
        assert_eq!(
            detect_medium(
                frame(DVec3::new(0.5, surface + 0.01, 0.5)),
                water_below_corner,
                none
            ),
            Medium::Air
        );

        let snow_before_lava = |p: BlockPos| CellSample {
            fluid: (p == BlockPos::new(0, 10, 1)).then_some((FluidKind::Lava, 8, true)),
            powder_snow: p == BlockPos::new(0, 10, 0),
        };
        let pitched = NearPlaneFrame {
            position: DVec3::new(0.5, 10.5, 0.99),
            forward: DVec3::NEG_Z,
            up: DVec3::Y,
            left: DVec3::NEG_X,
            option_fov_degrees: 70,
            aspect_ratio: 16.0 / 9.0,
        };
        assert_eq!(
            detect_medium(pitched, snow_before_lava, none),
            Medium::PowderSnow
        );

        assert!(bottom_face_full(&[
            Aabb {
                min: Vec3::new(0.0, 0.0, 0.0),
                max: Vec3::new(0.5, 1.0, 1.0)
            },
            Aabb {
                min: Vec3::new(0.5, 0.0, 0.0),
                max: Vec3::new(1.0, 0.5, 1.0)
            },
        ]));
        assert!(!bottom_face_full(&[Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(0.5, 1.0, 1.0),
        }]));
    }
}
