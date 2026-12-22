use bevy::math::{IRect, Rect, Vec2, Vec4};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AtlasQuad {
    pub corners: [Vec2; 4],
    pub uv: [[f32; 2]; 4],
    pub colors: [u32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipVertex {
    pub pos: Vec2,
    pub uv: [f32; 2],
    pub color: Vec4,
}

impl ClipVertex {
    pub fn argb(&self) -> u32 {
        u32::from_be_bytes(self.color.round().to_array().map(|channel| channel as u8))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ClippedQuad {
    vertices: [ClipVertex; 8],
    len: usize,
}

impl ClippedQuad {
    const EMPTY: Self = Self {
        vertices: [ClipVertex {
            pos: Vec2::ZERO,
            uv: [0.0, 0.0],
            color: Vec4::ZERO,
        }; 8],
        len: 0,
    };

    pub fn as_slice(&self) -> &[ClipVertex] {
        self.vertices.get(..self.len).unwrap_or(&[])
    }
}

impl AtlasQuad {
    pub fn from_rect(rect: Rect, uv: [[f32; 2]; 4], colors: [u32; 4]) -> Self {
        Self {
            corners: [
                rect.min,
                Vec2::new(rect.max.x, rect.min.y),
                rect.max,
                Vec2::new(rect.min.x, rect.max.y),
            ],
            uv,
            colors,
        }
    }

    #[must_use]
    pub fn clip(self, clip: Option<IRect>) -> ClippedQuad {
        let mut polygon = ClippedQuad::EMPTY;
        for (slot, ((pos, uv), color)) in polygon
            .vertices
            .iter_mut()
            .zip(self.corners.into_iter().zip(self.uv).zip(self.colors))
        {
            *slot = ClipVertex {
                pos,
                uv,
                color: Vec4::from_array(color.to_be_bytes().map(f32::from)),
            };
        }
        polygon.len = 4;
        let Some(clip) = clip else {
            return polygon;
        };
        let bounds = clip.as_rect();
        if self.corners.iter().all(|&corner| bounds.contains(corner)) {
            return polygon;
        }
        let mut scratch = ClippedQuad::EMPTY.vertices;
        for edge in [
            ClipEdge::MinX(bounds.min.x),
            ClipEdge::MaxX(bounds.max.x),
            ClipEdge::MinY(bounds.min.y),
            ClipEdge::MaxY(bounds.max.y),
        ] {
            polygon.len = clip_against_edge(polygon.as_slice(), &mut scratch, edge);
            if polygon.len < 3 {
                return ClippedQuad::EMPTY;
            }
            core::mem::swap(&mut polygon.vertices, &mut scratch);
        }
        if polygon_signed_area(polygon.as_slice()).abs() <= 1e-6 {
            return ClippedQuad::EMPTY;
        }
        polygon
    }
}

fn polygon_signed_area(vertices: &[ClipVertex]) -> f32 {
    let Some((first, rest)) = vertices.split_first() else {
        return 0.0;
    };
    let mut sum = 0.0;
    for pair in rest.windows(2) {
        if let [p0, p1] = pair {
            let a = p0.pos - first.pos;
            let b = p1.pos - first.pos;
            sum += a.x * b.y - a.y * b.x;
        }
    }
    sum * 0.5
}

#[derive(Clone, Copy)]
enum ClipEdge {
    MinX(f32),
    MaxX(f32),
    MinY(f32),
    MaxY(f32),
}

impl ClipEdge {
    fn distance(self, pos: Vec2) -> f32 {
        match self {
            Self::MinX(min_x) => pos.x - min_x,
            Self::MaxX(max_x) => max_x - pos.x,
            Self::MinY(min_y) => pos.y - min_y,
            Self::MaxY(max_y) => max_y - pos.y,
        }
    }
}

fn lerp_vertex(a: ClipVertex, b: ClipVertex, t: f32) -> ClipVertex {
    let uv = Vec2::from(a.uv) + (Vec2::from(b.uv) - Vec2::from(a.uv)) * t;
    ClipVertex {
        pos: a.pos + (b.pos - a.pos) * t,
        uv: uv.to_array(),
        color: a.color + (b.color - a.color) * t,
    }
}

fn push_unique(out: &mut [ClipVertex; 8], count: &mut usize, vertex: ClipVertex) {
    if let Some(prev) = count.checked_sub(1).and_then(|idx| out.get(idx))
        && prev.pos.distance_squared(vertex.pos) <= 1e-10
    {
        return;
    }
    if let Some(slot) = out.get_mut(*count) {
        *slot = vertex;
        *count += 1;
    }
}

fn clip_against_edge(input: &[ClipVertex], out: &mut [ClipVertex; 8], edge: ClipEdge) -> usize {
    let Some(&(mut prev)) = input.last() else {
        return 0;
    };
    let mut prev_dist = edge.distance(prev.pos);
    let mut count = 0;
    for &curr in input {
        let curr_dist = edge.distance(curr.pos);
        let prev_in = prev_dist >= 0.0;
        let curr_in = curr_dist >= 0.0;
        if prev_in != curr_in {
            let denom = prev_dist - curr_dist;
            let t = if denom != 0.0 {
                (prev_dist / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            push_unique(out, &mut count, lerp_vertex(prev, curr, t));
        }
        if curr_in {
            push_unique(out, &mut count, curr);
        }
        prev = curr;
        prev_dist = curr_dist;
    }
    while count > 1
        && let (Some(first), Some(last)) = (
            out.first(),
            count.checked_sub(1).and_then(|idx| out.get(idx)),
        )
        && first.pos.distance_squared(last.pos) <= 1e-10
    {
        count -= 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_top_left(polygon: ClippedQuad) -> Vec<ClipVertex> {
        let vertices = polygon.as_slice();
        let start = vertices
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.pos.y, a.pos.x).partial_cmp(&(b.pos.y, b.pos.x)).unwrap())
            .map_or(0, |(index, _)| index);
        vertices[start..]
            .iter()
            .chain(&vertices[..start])
            .copied()
            .collect()
    }

    fn sheared(colors: [u32; 4]) -> AtlasQuad {
        AtlasQuad {
            corners: [
                Vec2::new(11.0, 20.0),
                Vec2::new(16.0, 20.0),
                Vec2::new(14.0, 28.0),
                Vec2::new(9.0, 28.0),
            ],
            uv: [[0.0, 0.0], [5.0, 0.0], [5.0, 8.0], [0.0, 8.0]],
            colors,
        }
    }

    #[test]
    fn a_quad_across_an_edge_of_the_clip_keeps_its_part_inside() {
        let (top, bottom) = (0xFF000000, 0xFF000080);
        let quad = |rect: [i32; 4], uv: [f32; 4], colors: [u32; 2]| {
            AtlasQuad::from_rect(
                IRect::new(rect[0], rect[1], rect[2], rect[3]).as_rect(),
                [
                    [uv[0], uv[1]],
                    [uv[2], uv[1]],
                    [uv[2], uv[3]],
                    [uv[0], uv[3]],
                ],
                [colors[0], colors[0], colors[1], colors[1]],
            )
        };
        let whole = quad([0, 0, 16, 8], [32.0, 48.0, 48.0, 56.0], [top, bottom]);
        for (name, clip, expected) in [
            (
                "across the left edge",
                [4, -10, 100, 100],
                Some(quad([4, 0, 16, 8], [36.0, 48.0, 48.0, 56.0], [top, bottom])),
            ),
            (
                "across the top edge",
                [-10, 2, 100, 100],
                Some(quad(
                    [0, 2, 16, 8],
                    [32.0, 50.0, 48.0, 56.0],
                    [0xFF000020, bottom],
                )),
            ),
            (
                "across the right edge",
                [-10, -10, 10, 100],
                Some(quad([0, 0, 10, 8], [32.0, 48.0, 42.0, 56.0], [top, bottom])),
            ),
            (
                "across the bottom edge",
                [-10, -10, 100, 6],
                Some(quad(
                    [0, 0, 16, 6],
                    [32.0, 48.0, 48.0, 54.0],
                    [top, 0xFF000060],
                )),
            ),
            (
                "across every edge",
                [2, 1, 14, 7],
                Some(quad(
                    [2, 1, 14, 7],
                    [34.0, 49.0, 46.0, 55.0],
                    [0xFF000010, 0xFF000070],
                )),
            ),
            ("inside", [0, 0, 16, 8], Some(whole)),
            ("outside", [20, 0, 30, 8], None),
            ("touching the right edge", [16, 0, 30, 8], None),
        ] {
            let clip = IRect::new(clip[0], clip[1], clip[2], clip[3]);
            let expected = expected.map_or_else(Vec::new, |quad: AtlasQuad| {
                quad.clip(None).as_slice().to_vec()
            });
            assert_eq!(from_top_left(whole.clip(Some(clip))), expected, "{name}");
        }
    }

    #[test]
    fn a_sheared_quad_clips_along_its_slanted_edges() {
        let quad = sheared([0xFFFF_FFFF; 4]);
        assert_eq!(
            quad.clip(None)
                .as_slice()
                .iter()
                .map(|vertex| vertex.pos)
                .collect::<Vec<_>>(),
            quad.corners
        );
        for clip in [
            IRect::new(10, 20, 16, 28),
            IRect::new(9, 20, 15, 28),
            IRect::new(10, 22, 15, 26),
            IRect::new(12, 21, 14, 27),
        ] {
            let clipped = quad.clip(Some(clip));
            assert!(clipped.as_slice().len() >= 3, "{clip:?}");
            let bounds = clip.as_rect();
            for vertex in clipped.as_slice() {
                assert!(vertex.pos.x >= bounds.min.x - 1e-4 && vertex.pos.x <= bounds.max.x + 1e-4);
                assert!(vertex.pos.y >= bounds.min.y - 1e-4 && vertex.pos.y <= bounds.max.y + 1e-4);
                assert!(vertex.uv[0] >= -1e-4 && vertex.uv[0] <= 5.0 + 1e-4);
                assert!(vertex.uv[1] >= -1e-4 && vertex.uv[1] <= 8.0 + 1e-4);
            }
        }
        assert!(
            quad.clip(Some(IRect::new(30, 30, 40, 40)))
                .as_slice()
                .is_empty()
        );
        assert!(
            quad.clip(Some(IRect::new(16, 20, 24, 28)))
                .as_slice()
                .is_empty()
        );
    }

    #[test]
    fn a_sheared_quad_cut_across_its_middle_interpolates_uv_and_colour() {
        let quad = sheared([0xFF00_0000, 0xFF00_0000, 0xFF00_0080, 0xFF00_0080]);
        let cut = from_top_left(quad.clip(Some(IRect::new(0, 24, 100, 28))));
        let expected = [
            (Vec2::new(10.0, 24.0), [0.0, 4.0], 0xFF00_0040),
            (Vec2::new(15.0, 24.0), [5.0, 4.0], 0xFF00_0040),
            (Vec2::new(14.0, 28.0), [5.0, 8.0], 0xFF00_0080),
            (Vec2::new(9.0, 28.0), [0.0, 8.0], 0xFF00_0080),
        ];
        assert_eq!(cut.len(), expected.len());
        for (got, (pos, uv, color)) in cut.iter().zip(expected) {
            assert!((got.pos - pos).length() < 1e-4, "{got:?} vs {pos:?}");
            assert!(
                (got.uv[0] - uv[0]).abs() < 1e-4 && (got.uv[1] - uv[1]).abs() < 1e-4,
                "{got:?} vs {uv:?}"
            );
            assert_eq!(got.argb(), color);
        }
        assert!(polygon_signed_area(&cut) > 0.0);
    }
}
