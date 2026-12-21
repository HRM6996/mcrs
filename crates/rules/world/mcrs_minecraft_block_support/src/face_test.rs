use mcrs_minecraft_block::placement_filter::FaceTest;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_voxel_shape::{Aabb, FULL_FACE, FaceRect, covers, fill_face_area};

pub(crate) type Rect = FaceRect;

pub fn passes(shape: &[Aabb], direction: Direction, test: FaceTest) -> bool {
    let regions: &[Rect] = match test {
        FaceTest::Full => &[FULL_FACE],
        FaceTest::Center => &[[7.0, 7.0, 9.0, 9.0]],
        FaceTest::Ring => &[
            [0.0, 0.0, 16.0, 2.0],
            [0.0, 14.0, 16.0, 16.0],
            [0.0, 2.0, 2.0, 14.0],
            [14.0, 2.0, 16.0, 14.0],
        ],
    };
    let mut area = Vec::new();
    fill_face_area(shape, direction, &mut area);
    regions.iter().all(|region| covers(&area, region))
}

pub(crate) fn has_area(shape: &[Aabb], direction: Direction) -> bool {
    let mut area = Vec::new();
    fill_face_area(shape, direction, &mut area);
    mcrs_minecraft_voxel_shape::has_area(&area)
}

pub(crate) fn covered_mask(
    shape: &[Aabb],
    direction: Direction,
    regions: &[Rect],
    area: &mut Vec<Rect>,
) -> u32 {
    fill_face_area(shape, direction, area);
    regions
        .iter()
        .enumerate()
        .fold(0u32, |mask, (index, region)| {
            if covers(area, region) {
                mask | (1u32 << index)
            } else {
                mask
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn sixteenths(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb {
            min: Vec3::from(min) / 16.0,
            max: Vec3::from(max) / 16.0,
        }
    }

    #[test]
    fn each_face_test_reads_its_region_of_the_face() {
        let cube = [sixteenths([0.0; 3], [16.0; 3])];
        let bottom_slab = [sixteenths([0.0; 3], [16.0, 8.0, 16.0])];
        let fence_post = [sixteenths([6.0, 0.0, 6.0], [10.0, 24.0, 10.0])];
        let above = [sixteenths([0.0, 18.0, 0.0], [16.0, 24.0, 16.0])];
        let plate_ring = [
            sixteenths([0.0, 0.0, 0.0], [16.0, 16.0, 2.0]),
            sixteenths([0.0, 0.0, 14.0], [16.0, 16.0, 16.0]),
            sixteenths([0.0, 0.0, 2.0], [2.0, 16.0, 14.0]),
            sixteenths([14.0, 0.0, 2.0], [16.0, 16.0, 14.0]),
        ];
        let cases: [(&[Aabb], [bool; 3]); 6] = [
            (&cube, [true, true, true]),
            (&bottom_slab, [false, false, false]),
            (&fence_post, [false, true, false]),
            (&above, [false, false, false]),
            (&plate_ring, [false, false, true]),
            (&[], [false, false, false]),
        ];
        for (shape, expected) in cases {
            let results = [FaceTest::Full, FaceTest::Center, FaceTest::Ring]
                .map(|test| passes(shape, Direction::Up, test));
            assert_eq!(results, expected, "{shape:?}");
        }
        assert!(passes(&bottom_slab, Direction::Down, FaceTest::Full));
        assert!(!passes(&bottom_slab, Direction::East, FaceTest::Full));
    }
}
