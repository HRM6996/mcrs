use std::cmp::Reverse;

use crate::rgba_image::RgbaImage;

const LEAST_WIDTH: u32 = 512;
const MAX_SIDE: u32 = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSheet {
    pub image: RgbaImage,
    pub origins: Vec<Option<(u32, u32)>>,
}

impl ImageSheet {
    #[must_use]
    pub fn pack(images: &[RgbaImage], required: usize, limit: u32) -> Self {
        let limit = limit.min(MAX_SIDE);
        let mut kept: Vec<(usize, &RgbaImage)> = images
            .iter()
            .enumerate()
            .filter(|(index, image)| *index < required || image.width.max(image.height) <= limit)
            .collect();
        kept.sort_by_key(|(index, image)| (Reverse(image.height), *index));
        let mut width = kept
            .iter()
            .map(|(_, image)| image.width)
            .fold(LEAST_WIDTH.min(limit), u32::max);
        let (origins, height) = loop {
            let (origins, height) = shelves(&kept, width);
            if height <= limit {
                break (origins, height);
            }
            if width < limit {
                width = width.saturating_mul(2).min(limit);
                continue;
            }
            let largest = kept
                .iter()
                .filter(|(index, _)| *index >= required)
                .max_by_key(|(_, image)| u64::from(image.width) * u64::from(image.height))
                .map(|(index, _)| *index);
            let Some(largest) = largest else {
                break (origins, height);
            };
            kept.retain(|(index, _)| *index != largest);
        };
        let mut sheet = Self {
            image: RgbaImage {
                rgba: Vec::new(),
                width,
                height: height.next_power_of_two().min(limit.max(height)),
            },
            origins: vec![None; images.len()],
        };
        let stride = width as usize;
        let mut texels = vec![[0; 4]; stride * sheet.image.height as usize];
        for ((index, image), origin) in kept.into_iter().zip(origins) {
            let start = origin.1 as usize * stride + origin.0 as usize;
            let source = image.rgba.as_chunks::<4>().0;
            for (line, row) in source.chunks(image.width.max(1) as usize).enumerate() {
                let at = start + line * stride;
                if let Some(target) = texels.get_mut(at..at + row.len()) {
                    target.copy_from_slice(row);
                }
            }
            if let Some(slot) = sheet.origins.get_mut(index) {
                *slot = Some(origin);
            }
        }
        sheet.image.rgba = texels.into_flattened();
        sheet
    }
}

fn shelves(images: &[(usize, &RgbaImage)], width: u32) -> (Vec<(u32, u32)>, u32) {
    let (mut x, mut y, mut shelf) = (0, 0u32, 0);
    let origins = images
        .iter()
        .map(|(_, image)| {
            if x + image.width > width {
                x = 0;
                y = y.saturating_add(shelf);
                shelf = 0;
            }
            let origin = (x, y);
            x += image.width;
            shelf = shelf.max(image.height);
            origin
        })
        .collect();
    (origins, y.saturating_add(shelf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_grows_to_its_limit_and_then_drops_its_largest_optional_image() {
        type Case = (&'static [(u32, u32)], u32, (u32, u32), &'static [usize]);
        let cases: [Case; 5] = [
            (&[(16, 16), (600, 8), (100, 40)], 2048, (600, 64), &[]),
            (&[(16, 16), (512, 400), (512, 400)], 600, (600, 512), &[2]),
            (&[(16, 16), (512, 400), (512, 400)], 1024, (512, 1024), &[]),
            (&[(16, 16), (601, 1), (8, 8)], 600, (512, 16), &[1]),
            (&[(300, 600), (300, 600), (9, 9)], 600, (600, 600), &[1]),
        ];
        for (sizes, limit, size, dropped) in cases {
            let images: Vec<RgbaImage> = (1u8..)
                .zip(sizes)
                .map(|(shade, &(width, height))| RgbaImage {
                    rgba: vec![shade; (width * height * 4) as usize],
                    width,
                    height,
                })
                .collect();
            let ImageSheet { image, origins } = ImageSheet::pack(&images, 1, limit);
            assert_eq!((image.width, image.height), size, "{sizes:?} in {limit}");
            let texels = image.rgba.as_chunks::<4>().0;
            for (index, (source, origin)) in images.iter().zip(origins).enumerate() {
                assert_eq!(
                    origin.is_none(),
                    dropped.contains(&index),
                    "{sizes:?} in {limit}"
                );
                let Some((x, y)) = origin else { continue };
                for (line, row) in (y..).zip(source.rgba.chunks(source.width as usize * 4)) {
                    let at = (line * image.width + x) as usize;
                    let drawn = &texels[at..at + source.width as usize];
                    assert_eq!(drawn.as_flattened(), row, "{sizes:?} in {limit}");
                }
            }
        }
    }
}
