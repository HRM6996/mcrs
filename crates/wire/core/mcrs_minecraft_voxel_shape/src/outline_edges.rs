use alloc::vec::Vec;

use glam::Vec3;

use crate::Aabb;

const EPS: f32 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineEdge {
    pub start: [f32; 3],
    pub end: [f32; 3],
}

#[must_use]
pub fn outline_edges(boxes: &[Aabb]) -> Vec<OutlineEdge> {
    let solid: Vec<Aabb> = boxes.iter().copied().filter(non_degenerate).collect();
    if let ([_], [only]) = (boxes, solid.as_slice()) {
        return box_edges(only).to_vec();
    }
    let xs = coordinates(&solid, |corner| corner.x);
    let ys = coordinates(&solid, |corner| corner.y);
    let zs = coordinates(&solid, |corner| corner.z);
    let mut filled = Vec::new();
    for x in centers(&xs) {
        for y in centers(&ys) {
            for z in centers(&zs) {
                let center = Vec3::new(x, y, z);
                filled.push(
                    solid
                        .iter()
                        .any(|b| center.cmpgt(b.min).all() && center.cmplt(b.max).all()),
                );
            }
        }
    }

    let [nx, ny, nz] = [&xs, &ys, &zs].map(|coords| coords.len().saturating_sub(1));
    let is_filled = |[x, y, z]: [usize; 3]| {
        x < nx && y < ny && z < nz && filled.get((x * ny + y) * nz + z) == Some(&true)
    };
    let mut edges = Vec::new();
    for (axis, [along, us, vs]) in [[&xs, &ys, &zs], [&ys, &zs, &xs], [&zs, &xs, &ys]]
        .into_iter()
        .enumerate()
    {
        for (iu, &u) in us.iter().enumerate() {
            for (iv, &v) in vs.iter().enumerate() {
                let mut run_start = None;
                for (ia, &a) in along.iter().enumerate() {
                    let [before_u, before_v] = [iu.wrapping_sub(1), iv.wrapping_sub(1)];
                    let [c00, c10, c01, c11] = [
                        (before_u, before_v),
                        (iu, before_v),
                        (before_u, iv),
                        (iu, iv),
                    ]
                    .map(|(cu, cv)| is_filled(to_xyz(axis, [ia, cu, cv])));
                    let is_edge = (c00 != c10 || c01 != c11) && (c00 != c01 || c10 != c11);
                    match (run_start, is_edge) {
                        (None, true) => run_start = Some(a),
                        (Some(start), false) => {
                            edges.push(OutlineEdge {
                                start: to_xyz(axis, [start, u, v]),
                                end: to_xyz(axis, [a, u, v]),
                            });
                            run_start = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    edges
}

const fn to_xyz<T: Copy>(axis: usize, [along, u, v]: [T; 3]) -> [T; 3] {
    match axis {
        0 => [along, u, v],
        1 => [v, along, u],
        _ => [u, v, along],
    }
}

fn non_degenerate(b: &Aabb) -> bool {
    (b.max - b.min).cmpgt(Vec3::splat(EPS)).all()
}

fn coordinates(boxes: &[Aabb], component: impl Fn(Vec3) -> f32) -> Vec<f32> {
    let mut values: Vec<f32> = boxes
        .iter()
        .flat_map(|b| [component(b.min), component(b.max)])
        .collect();
    values.sort_unstable_by(f32::total_cmp);
    values.dedup_by(|value, kept| *value - *kept <= EPS);
    values
}

fn centers(coordinates: &[f32]) -> impl Iterator<Item = f32> {
    coordinates
        .iter()
        .zip(coordinates.iter().skip(1))
        .map(|(low, high)| 0.5 * (low + high))
}

fn box_edges(only: &Aabb) -> [OutlineEdge; 12] {
    let [x0, y0, z0] = only.min.to_array();
    let [x1, y1, z1] = only.max.to_array();
    [
        ([x0, y0, z0], [x1, y0, z0]),
        ([x0, y1, z0], [x1, y1, z0]),
        ([x0, y0, z1], [x1, y0, z1]),
        ([x0, y1, z1], [x1, y1, z1]),
        ([x0, y0, z0], [x0, y1, z0]),
        ([x1, y0, z0], [x1, y1, z0]),
        ([x0, y0, z1], [x0, y1, z1]),
        ([x1, y0, z1], [x1, y1, z1]),
        ([x0, y0, z0], [x0, y0, z1]),
        ([x1, y0, z0], [x1, y0, z1]),
        ([x0, y1, z0], [x0, y1, z1]),
        ([x1, y1, z0], [x1, y1, z1]),
    ]
    .map(|(start, end)| OutlineEdge { start, end })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aabb(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb {
            min: Vec3::from(min),
            max: Vec3::from(max),
        }
    }

    fn total_length(edges: &[OutlineEdge]) -> f32 {
        edges
            .iter()
            .map(|e| {
                let d = Vec3::from(e.end) - Vec3::from(e.start);
                d.length()
            })
            .sum()
    }

    fn has_edge(edges: &[OutlineEdge], a: [f32; 3], b: [f32; 3]) -> bool {
        let same = |p: [f32; 3], q: [f32; 3]| (Vec3::from(p) - Vec3::from(q)).length() < 1e-4;
        edges
            .iter()
            .any(|e| (same(e.start, a) && same(e.end, b)) || (same(e.start, b) && same(e.end, a)))
    }

    #[test]
    fn outline_edges_match_canonical_block_shapes() {
        let unit = aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let bottom_slab = aabb([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]);
        let top_slab = aabb([0.0, 0.5, 0.0], [1.0, 1.0, 1.0]);
        let stair_top = aabb([0.0, 0.5, 0.0], [1.0, 1.0, 0.5]);
        let fence_post = aabb([0.375, 0.0, 0.375], [0.625, 1.0, 0.625]);
        let fence_east = aabb([0.625, 0.375, 0.4375], [1.0, 0.5625, 0.5625]);
        let diag_a = aabb([0.0, 0.0, 0.0], [0.5, 0.5, 1.0]);
        let diag_b = aabb([0.5, 0.5, 0.0], [1.0, 1.0, 1.0]);

        let out = outline_edges(&[]);
        assert!(out.is_empty());

        let out = outline_edges(&[aabb([0.0, 0.0, 0.0], [0.0, 1.0, 1.0])]);
        assert!(out.is_empty());

        let out = outline_edges(&[unit]);
        assert_eq!(out.len(), 12);
        assert!((total_length(&out) - 12.0).abs() < 1e-4);

        let out = outline_edges(&[bottom_slab]);
        assert_eq!(out.len(), 12);
        assert!((total_length(&out) - 10.0).abs() < 1e-4);

        let out = outline_edges(&[bottom_slab, top_slab]);
        assert_eq!(out.len(), 12, "stacked half slabs merge with no seam");
        assert!((total_length(&out) - 12.0).abs() < 1e-4);

        let out = outline_edges(&[bottom_slab, stair_top]);
        assert!(has_edge(&out, [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_edge(&out, [0.0, 0.5, 0.5], [1.0, 0.5, 0.5]));
        assert!(!has_edge(&out, [0.0, 0.5, 0.0], [1.0, 0.5, 0.0]));

        let out = outline_edges(&[fence_post, fence_east]);
        assert_eq!(out.len(), 24);
        assert!(has_edge(&out, [0.625, 0.375, 0.4375], [1.0, 0.375, 0.4375]));
        assert!((total_length(&out) - 8.75).abs() < 1e-4);

        let out = outline_edges(&[diag_a, diag_b]);
        assert!(
            has_edge(&out, [0.5, 0.5, 0.0], [0.5, 0.5, 1.0]),
            "diagonal touch retains the shared edge"
        );
    }
}
