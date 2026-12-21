use bevy_math::DVec3;
use mcrs_minecraft_block::definition::{Blocks, FluidState};
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_collision_shape::{BlockFlags, CollisionTable};
use mcrs_minecraft_volume::BlockVolume;
use mcrs_minecraft_voxel_shape::Aabb;
use mcrs_voxel::{BlockPos, BlockStateId};

const FACE_EPSILON: f32 = 1.0e-4;
const FULL_FLUID_LEVELS: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EyeMedium {
    Air,
    Water,
    BubbleColumn,
}

#[must_use]
pub(crate) fn eye_medium<V: BlockVolume>(
    view: &V,
    blocks: &Blocks,
    collision: &CollisionTable,
    feet: DVec3,
    eye_height: f32,
) -> EyeMedium {
    let eye_y = feet.y + f64::from(eye_height);
    let eye_block = BlockPos::new(
        feet.x.floor() as i32,
        eye_y.floor() as i32,
        feet.z.floor() as i32,
    );
    let Ok(state) = view.block(eye_block) else {
        return EyeMedium::Air;
    };
    if collision
        .state(state)
        .flags
        .contains(BlockFlags::COARSE_BUBBLE_COLUMN)
    {
        return EyeMedium::BubbleColumn;
    }
    if in_water_cell(view, blocks, eye_block, state, eye_y) {
        return EyeMedium::Water;
    }
    if eye_y == f64::from(eye_block.y) {
        let below = eye_block.offset(0, -1, 0);
        if let Ok(below_state) = view.block(below)
            && !collision
                .state(below_state)
                .flags
                .contains(BlockFlags::COARSE_BUBBLE_COLUMN)
            && in_water_cell(view, blocks, below, below_state, eye_y)
        {
            return EyeMedium::Water;
        }
    }
    EyeMedium::Air
}

fn is_water(fluid: Option<FluidState>) -> bool {
    fluid.is_some_and(|fluid| fluid.fluid == Fluid::Water.id())
}

fn in_water_cell<V: BlockVolume>(
    view: &V,
    blocks: &Blocks,
    pos: BlockPos,
    state: BlockStateId,
    eye_y: f64,
) -> bool {
    let Some(fluid) = blocks.state(state).fluid else {
        return false;
    };
    if fluid.fluid != Fluid::Water.id() {
        return false;
    }
    let above = view.block(pos.offset(0, 1, 0)).ok();
    let h_cam = camera_surface_height(blocks, fluid, above);
    let base_y = f64::from(pos.y);
    eye_y >= base_y && eye_y <= base_y + f64::from(h_cam)
}

fn camera_surface_height(blocks: &Blocks, fluid: FluidState, above: Option<BlockStateId>) -> f32 {
    if let Some(above) = above {
        let above_data = blocks.state(above);
        if is_water(above_data.fluid) {
            return 1.0;
        }
        if fluid.source && has_sturdy_down_face(blocks.shape(above_data.collision_shape)) {
            return 1.0;
        }
    }
    f32::from(fluid.level) / FULL_FLUID_LEVELS
}

const MAX_RECTS: usize = 16;
const MAX_CUTS: usize = MAX_RECTS * 2 + 2;

#[derive(Clone, Copy)]
enum Axis {
    X,
    Z,
}

fn collect_cuts(
    rects: &[[f32; 4]; MAX_RECTS],
    rect_count: usize,
    axis: Axis,
    out: &mut [f32; MAX_CUTS],
) -> usize {
    let mut len = 0;
    if let Some(slot) = out.get_mut(len) {
        *slot = 0.0;
        len += 1;
    }
    if let Some(slot) = out.get_mut(len) {
        *slot = 1.0;
        len += 1;
    }
    for &rect in rects.iter().take(rect_count) {
        let [x0, z0, x1, z1] = rect;
        let (lo, hi) = match axis {
            Axis::X => (x0, x1),
            Axis::Z => (z0, z1),
        };
        for value in [lo, hi] {
            if (0.0..=1.0).contains(&value)
                && let Some(slot) = out.get_mut(len)
            {
                *slot = value;
                len += 1;
            }
        }
    }
    let Some(filled) = out.get_mut(..len) else {
        return len.min(out.len());
    };
    for i in 1..filled.len() {
        let mut j = i;
        while j > 0 {
            let prev_idx = j.saturating_sub(1);
            let (Some(&prev), Some(&cur)) = (filled.get(prev_idx), filled.get(j)) else {
                break;
            };
            if prev.total_cmp(&cur).is_le() {
                break;
            }
            if let Some(slot) = filled.get_mut(prev_idx) {
                *slot = cur;
            }
            if let Some(slot) = filled.get_mut(j) {
                *slot = prev;
            }
            j = prev_idx;
        }
    }
    let mut unique: usize = 1;
    for i in 1..len {
        let (Some(&cur), Some(&prev)) = (filled.get(i), filled.get(unique.saturating_sub(1)))
        else {
            break;
        };
        if (cur - prev).abs() >= FACE_EPSILON
            && let Some(slot) = filled.get_mut(unique)
        {
            *slot = cur;
            unique += 1;
        }
    }
    unique
}

fn has_sturdy_down_face(shape: &[Aabb]) -> bool {
    if shape.is_empty() {
        return false;
    }
    let mut rects = [[0.0_f32; 4]; MAX_RECTS];
    let mut rect_count = 0;
    for aabb in shape {
        if aabb.min.y > FACE_EPSILON || aabb.max.y < -FACE_EPSILON {
            continue;
        }
        if aabb.min.x <= FACE_EPSILON
            && aabb.max.x >= 1.0 - FACE_EPSILON
            && aabb.min.z <= FACE_EPSILON
            && aabb.max.z >= 1.0 - FACE_EPSILON
        {
            return true;
        }
        if let Some(slot) = rects.get_mut(rect_count) {
            *slot = [aabb.min.x, aabb.min.z, aabb.max.x, aabb.max.z];
            rect_count += 1;
        }
    }
    if rect_count == 0 {
        return false;
    }
    let mut xs = [0.0_f32; MAX_CUTS];
    let mut zs = [0.0_f32; MAX_CUTS];
    let x_len = collect_cuts(&rects, rect_count, Axis::X, &mut xs);
    let z_len = collect_cuts(&rects, rect_count, Axis::Z, &mut zs);
    let (Some(x_slice), Some(z_slice)) = (xs.get(..x_len), zs.get(..z_len)) else {
        return false;
    };
    for (&x0, &x1) in x_slice.iter().zip(x_slice.iter().skip(1)) {
        let mx = (x0 + x1) * 0.5;
        for (&z0, &z1) in z_slice.iter().zip(z_slice.iter().skip(1)) {
            let mz = (z0 + z1) * 0.5;
            if !rects
                .iter()
                .take(rect_count)
                .any(|&[x0, z0, x1, z1]| x0 <= mx && x1 >= mx && z0 <= mz && z1 >= mz)
            {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sturdy_down_face_covers_full_unit_square() {
        let aabb = |min: [f32; 3], max: [f32; 3]| Aabb {
            min: min.into(),
            max: max.into(),
        };
        let full_cube = [aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])];
        let bottom_slab = [aabb([0.0, 0.0, 0.0], [1.0, 0.5, 1.0])];
        let top_slab = [aabb([0.0, 0.5, 0.0], [1.0, 1.0, 1.0])];
        let split_floor = [
            aabb([0.0, 0.0, 0.0], [0.5, 1.0, 1.0]),
            aabb([0.5, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ];
        let gapped = [
            aabb([0.0, 0.0, 0.0], [0.4, 1.0, 1.0]),
            aabb([0.6, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ];

        for (name, shape, expected) in [
            ("empty", &[][..], false),
            ("full cube", &full_cube[..], true),
            ("bottom slab", &bottom_slab[..], true),
            ("top slab", &top_slab[..], false),
            ("split floor", &split_floor[..], true),
            ("gapped", &gapped[..], false),
        ] {
            assert_eq!(has_sturdy_down_face(shape), expected, "{name}");
        }
    }
}
