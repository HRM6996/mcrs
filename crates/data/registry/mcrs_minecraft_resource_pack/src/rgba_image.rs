use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Transformations};

use crate::missing_texture::{MISSING_SIZE, missing_pixels};
use crate::png_error::PngError;

const MAX_TEXELS: u32 = 1 << 26;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl RgbaImage {
    #[must_use]
    pub fn missing() -> Self {
        Self {
            rgba: missing_pixels(),
            width: MISSING_SIZE,
            height: MISSING_SIZE,
        }
    }

    #[must_use]
    pub fn resized(&self, width: u32, height: u32) -> Self {
        let nearest = |at: u32, side: u32, source: u32| {
            let center = (2 * u64::from(at) + 1) * u64::from(source);
            (center / (2 * u64::from(side))) as usize
        };
        let texels = self.rgba.as_chunks::<4>().0;
        let rows = (0..height).flat_map(|y| {
            let start = nearest(y, height, self.height) * self.width as usize;
            (0..width).map(move |x| start + nearest(x, width, self.width))
        });
        Self {
            rgba: rows
                .flat_map(|at| texels.get(at).copied().unwrap_or_default())
                .collect(),
            width,
            height,
        }
    }

    #[must_use]
    pub fn canvas(&self, width: u32, height: u32) -> Self {
        let columns = width.min(self.width) as usize;
        let mut texels = vec![[0; 4]; width as usize * height as usize];
        let rows = self
            .rgba
            .as_chunks::<4>()
            .0
            .chunks(self.width.max(1) as usize);
        for (target, row) in texels.chunks_mut(width.max(1) as usize).zip(rows) {
            for (texel, source) in target.iter_mut().zip(row.iter().take(columns)) {
                *texel = *source;
            }
        }
        Self {
            rgba: texels.into_flattened(),
            width,
            height,
        }
    }

    pub fn png_size(bytes: &[u8]) -> Result<(u32, u32), PngError> {
        let mut decoder = Decoder::new(Cursor::new(bytes));
        Ok(decoder.read_header_info()?.size())
    }

    pub fn decode_png(bytes: &[u8]) -> Result<Self, PngError> {
        Self::decode_png_within(bytes, MAX_TEXELS)
    }

    pub fn decode_png_within(bytes: &[u8], limit: u32) -> Result<Self, PngError> {
        let (width, height) = Self::png_size(bytes)?;
        let texels = u64::from(width) * u64::from(height);
        if width.max(height) > limit || texels > u64::from(MAX_TEXELS) {
            return Err(PngError::Size {
                width,
                height,
                limit,
                texels: MAX_TEXELS,
            });
        }
        let mut decoder = Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(Transformations::ALPHA | Transformations::STRIP_16);
        let mut reader = decoder.read_info()?;
        let size = reader.output_buffer_size().ok_or(PngError::TooLarge)?;
        let mut pixels = vec![0; size];
        let frame = reader.next_frame(&mut pixels)?;
        pixels.truncate(frame.buffer_size());
        let rgba = match (frame.color_type, frame.bit_depth) {
            (ColorType::Rgba, BitDepth::Eight) => pixels,
            (ColorType::GrayscaleAlpha, BitDepth::Eight) => pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
                .collect(),
            _ => return Err(PngError::Layout),
        };
        Ok(Self {
            rgba,
            width: frame.width,
            height: frame.height,
        })
    }
}
