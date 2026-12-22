use alloc::vec::Vec;

use mcrs_minecraft_core::{Axis, Direction};

use crate::Aabb;

const EPSILON: f32 = 1.0e-4;

pub type FaceRect = [f32; 4];

pub const FULL_FACE: FaceRect = [0.0, 0.0, 16.0, 16.0];

#[must_use]
pub fn is_full_face(shape: &[Aabb], direction: Direction, area: &mut Vec<FaceRect>) -> bool {
    fill_face_area(shape, direction, area);
    covers(area, &FULL_FACE)
}

pub fn fill_face_area(shape: &[Aabb], direction: Direction, area: &mut Vec<FaceRect>) {
    area.clear();
    area.extend(shape.iter().filter_map(|aabb| face_rect(aabb, direction)));
}

#[must_use]
pub fn has_area(area: &[FaceRect]) -> bool {
    area.iter()
        .any(|rect| rect[2] - rect[0] > EPSILON && rect[3] - rect[1] > EPSILON)
}

fn face_rect(aabb: &Aabb, direction: Direction) -> Option<FaceRect> {
    let (min, max) = (aabb.min, aabb.max);
    let (low, high, rect) = match direction.axis() {
        Axis::X => (min.x, max.x, [min.y, min.z, max.y, max.z]),
        Axis::Y => (min.y, max.y, [min.x, min.z, max.x, max.z]),
        Axis::Z => (min.z, max.z, [min.x, min.y, max.x, max.y]),
    };
    let plane = if direction.is_positive() { 1.0 } else { 0.0 };
    let touches = low <= plane + EPSILON && high >= plane - EPSILON;
    touches.then(|| rect.map(|coordinate| coordinate * 16.0))
}

#[must_use]
pub fn covers(rects: &[FaceRect], region: &FaceRect) -> bool {
    let cuts = |span: fn(&FaceRect) -> [f32; 2]| {
        let [low, high] = span(region);
        let mut cuts: Vec<f32> = rects
            .iter()
            .flat_map(span)
            .chain([low, high])
            .filter(|cut| (low..=high).contains(cut))
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| libm::fabsf(*a - *b) < EPSILON);
        cuts
    };
    let (us, vs) = (
        cuts(|rect| [rect[0], rect[2]]),
        cuts(|rect| [rect[1], rect[3]]),
    );
    us.windows(2).all(|u| {
        vs.windows(2).all(|v| {
            let (Some(&[u0, u1]), Some(&[v0, v1])) = (u.first_chunk(), v.first_chunk()) else {
                return true;
            };
            let centre = [(u0 + u1) / 2.0, (v0 + v1) / 2.0];
            rects.iter().any(|rect| {
                (rect[0]..=rect[2]).contains(&centre[0]) && (rect[1]..=rect[3]).contains(&centre[1])
            })
        })
    })
}
