use alloc::vec::Vec;

use crate::Aabb;

const EPS: f32 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineEdge {
    pub start: [f32; 3],
    pub end: [f32; 3],
}

#[derive(Default)]
pub struct OutlineScratch {
    xs: Vec<f32>,
    ys: Vec<f32>,
    zs: Vec<f32>,
    filled: Vec<bool>,
}

#[cfg(test)]
fn outline_edges(boxes: &[Aabb], out: &mut Vec<OutlineEdge>) {
    outline_edges_with(boxes, &mut OutlineScratch::default(), out);
}

pub fn outline_edges_with(
    boxes: &[Aabb],
    scratch: &mut OutlineScratch,
    out: &mut Vec<OutlineEdge>,
) {
    out.clear();
    if boxes.is_empty() {
        return;
    }
    if let [only] = boxes {
        if non_degenerate(only) {
            emit_box_edges(only, out);
        }
        return;
    }
    let Some(dims) = fill_grid(boxes, scratch) else {
        return;
    };
    let grid = AxisGrid {
        coords: [&scratch.xs, &scratch.ys, &scratch.zs],
        dims,
    };
    emit_grid_edges(&grid, &scratch.filled, out);
}

fn fill_grid(boxes: &[Aabb], scratch: &mut OutlineScratch) -> Option<[usize; 3]> {
    scratch.xs.clear();
    scratch.ys.clear();
    scratch.zs.clear();
    let mut any_valid = false;
    for b in boxes {
        if !non_degenerate(b) {
            continue;
        }
        any_valid = true;
        scratch.xs.push(b.min.x);
        scratch.xs.push(b.max.x);
        scratch.ys.push(b.min.y);
        scratch.ys.push(b.max.y);
        scratch.zs.push(b.min.z);
        scratch.zs.push(b.max.z);
    }
    if !any_valid {
        return None;
    }

    dedup_sorted(&mut scratch.xs);
    dedup_sorted(&mut scratch.ys);
    dedup_sorted(&mut scratch.zs);

    let nx = scratch.xs.len().saturating_sub(1);
    let ny = scratch.ys.len().saturating_sub(1);
    let nz = scratch.zs.len().saturating_sub(1);
    if nx == 0 || ny == 0 || nz == 0 {
        return None;
    }

    let xs = &scratch.xs;
    let ys = &scratch.ys;
    let zs = &scratch.zs;
    scratch.filled.clear();
    scratch.filled.resize(nx * ny * nz, false);
    for ix in 0..nx {
        let (Some(&x0), Some(&x1)) = (xs.get(ix), xs.get(ix + 1)) else {
            continue;
        };
        let cx = 0.5 * (x0 + x1);
        for iy in 0..ny {
            let (Some(&y0), Some(&y1)) = (ys.get(iy), ys.get(iy + 1)) else {
                continue;
            };
            let cy = 0.5 * (y0 + y1);
            for iz in 0..nz {
                let (Some(&z0), Some(&z1)) = (zs.get(iz), zs.get(iz + 1)) else {
                    continue;
                };
                let cz = 0.5 * (z0 + z1);
                if boxes.iter().any(|b| {
                    non_degenerate(b)
                        && cx > b.min.x
                        && cx < b.max.x
                        && cy > b.min.y
                        && cy < b.max.y
                        && cz > b.min.z
                        && cz < b.max.z
                }) && let Some(slot) = scratch.filled.get_mut((ix * ny + iy) * nz + iz)
                {
                    *slot = true;
                }
            }
        }
    }
    Some([nx, ny, nz])
}

fn emit_grid_edges(grid: &AxisGrid<'_>, filled: &[bool], out: &mut Vec<OutlineEdge>) {
    let [nx, ny, nz] = grid.dims;
    let cell = |ix: isize, iy: isize, iz: isize| -> bool {
        if ix < 0 || iy < 0 || iz < 0 {
            return false;
        }
        let (ix, iy, iz) = (ix as usize, iy as usize, iz as usize);
        if ix >= nx || iy >= ny || iz >= nz {
            return false;
        }
        filled
            .get((ix * ny + iy) * nz + iz)
            .copied()
            .unwrap_or(false)
    };

    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let (Some(&na), Some(&nu), Some(&nv)) =
            (grid.dims.get(axis), grid.dims.get(u), grid.dims.get(v))
        else {
            continue;
        };
        for iu in 0..=nu {
            for iv in 0..=nv {
                let mut run_start: Option<usize> = None;
                for ia in 0..na {
                    let is_edge = edge_present(axis, ia, iu, iv, &cell);
                    match (run_start, is_edge) {
                        (None, true) => run_start = Some(ia),
                        (Some(start), false) => {
                            grid.emit_edge(axis, start, ia, [iu, iv], out);
                            run_start = None;
                        }
                        _ => {}
                    }
                }
                if let Some(start) = run_start {
                    grid.emit_edge(axis, start, na, [iu, iv], out);
                }
            }
        }
    }
}

fn non_degenerate(b: &Aabb) -> bool {
    b.max.x - b.min.x > EPS && b.max.y - b.min.y > EPS && b.max.z - b.min.z > EPS
}

fn dedup_sorted(values: &mut Vec<f32>) {
    values.sort_unstable_by(f32::total_cmp);
    let mut write = 0;
    for read in 0..values.len() {
        let Some(&v) = values.get(read) else {
            break;
        };
        let keep = write == 0 || values.get(write - 1).is_none_or(|&prev| v - prev > EPS);
        if keep {
            if let Some(slot) = values.get_mut(write) {
                *slot = v;
            }
            write += 1;
        }
    }
    values.truncate(write);
}

fn edge_present(
    axis: usize,
    ia: usize,
    iu: usize,
    iv: usize,
    cell: &impl Fn(isize, isize, isize) -> bool,
) -> bool {
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
    let sample = |du: isize, dv: isize| -> bool {
        let mut idx = [0isize; 3];
        if let Some(slot) = idx.get_mut(axis) {
            *slot = ia as isize;
        }
        if let Some(slot) = idx.get_mut(u) {
            *slot = iu as isize + du;
        }
        if let Some(slot) = idx.get_mut(v) {
            *slot = iv as isize + dv;
        }
        cell(idx[0], idx[1], idx[2])
    };
    let c00 = sample(-1, -1);
    let c10 = sample(0, -1);
    let c01 = sample(-1, 0);
    let c11 = sample(0, 0);
    let count = u8::from(c00) + u8::from(c10) + u8::from(c01) + u8::from(c11);
    count == 1 || count == 3 || (count == 2 && c00 == c11 && c10 == c01)
}

struct AxisGrid<'a> {
    coords: [&'a [f32]; 3],
    dims: [usize; 3],
}

impl AxisGrid<'_> {
    fn emit_edge(
        &self,
        axis: usize,
        a0: usize,
        a1: usize,
        [iu, iv]: [usize; 2],
        out: &mut Vec<OutlineEdge>,
    ) {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let coord = |ax: usize, i: usize| self.coords.get(ax).and_then(|s| s.get(i)).copied();
        let (Some(sa), Some(ea), Some(cu), Some(cv)) =
            (coord(axis, a0), coord(axis, a1), coord(u, iu), coord(v, iv))
        else {
            return;
        };
        let mut start = [0.0; 3];
        let mut end = [0.0; 3];
        if let (Some(s), Some(e)) = (start.get_mut(axis), end.get_mut(axis)) {
            *s = sa;
            *e = ea;
        }
        if let (Some(s), Some(e)) = (start.get_mut(u), end.get_mut(u)) {
            *s = cu;
            *e = cu;
        }
        if let (Some(s), Some(e)) = (start.get_mut(v), end.get_mut(v)) {
            *s = cv;
            *e = cv;
        }
        out.push(OutlineEdge { start, end });
    }
}

fn emit_box_edges(b: &Aabb, out: &mut Vec<OutlineEdge>) {
    let [x0, y0, z0] = b.min.to_array();
    let [x1, y1, z1] = b.max.to_array();
    let corners = [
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
    ];
    for (start, end) in corners {
        out.push(OutlineEdge { start, end });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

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
        let mut out = Vec::new();
        let unit = aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
        let bottom_slab = aabb([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]);
        let top_slab = aabb([0.0, 0.5, 0.0], [1.0, 1.0, 1.0]);
        let stair_top = aabb([0.0, 0.5, 0.0], [1.0, 1.0, 0.5]);
        let fence_post = aabb([0.375, 0.0, 0.375], [0.625, 1.0, 0.625]);
        let fence_east = aabb([0.625, 0.375, 0.4375], [1.0, 0.5625, 0.5625]);
        let diag_a = aabb([0.0, 0.0, 0.0], [0.5, 0.5, 1.0]);
        let diag_b = aabb([0.5, 0.5, 0.0], [1.0, 1.0, 1.0]);

        outline_edges(&[], &mut out);
        assert!(out.is_empty());

        outline_edges(&[aabb([0.0, 0.0, 0.0], [0.0, 1.0, 1.0])], &mut out);
        assert!(out.is_empty());

        outline_edges(&[unit], &mut out);
        assert_eq!(out.len(), 12);
        assert!((total_length(&out) - 12.0).abs() < 1e-4);

        outline_edges(&[bottom_slab], &mut out);
        assert_eq!(out.len(), 12);
        assert!((total_length(&out) - 10.0).abs() < 1e-4);

        outline_edges(&[bottom_slab, top_slab], &mut out);
        assert_eq!(out.len(), 12, "stacked half slabs merge with no seam");
        assert!((total_length(&out) - 12.0).abs() < 1e-4);

        outline_edges(&[bottom_slab, stair_top], &mut out);
        assert!(has_edge(&out, [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]));
        assert!(has_edge(&out, [0.0, 0.5, 0.5], [1.0, 0.5, 0.5]));
        assert!(!has_edge(&out, [0.0, 0.5, 0.0], [1.0, 0.5, 0.0]));

        outline_edges(&[fence_post, fence_east], &mut out);
        assert_eq!(out.len(), 24);
        assert!(has_edge(&out, [0.625, 0.375, 0.4375], [1.0, 0.375, 0.4375]));
        assert!((total_length(&out) - 8.75).abs() < 1e-4);

        outline_edges(&[diag_a, diag_b], &mut out);
        assert!(
            has_edge(&out, [0.5, 0.5, 0.0], [0.5, 0.5, 1.0]),
            "diagonal touch retains the shared edge"
        );
    }
}
