use mcrs_minecraft_resource_pack::{MISSING_SIZE, RgbaImage, missing_pixels};

use crate::anim;
use crate::resource_set::ResourceSet;
use crate::sprite_atlas::SpriteAtlas;
use crate::sprite_error::SpriteError;

pub(crate) struct Source {
    pub(crate) data: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) animation: Option<anim::Animation>,
    pub(crate) atlas: SpriteAtlas,
}

impl Source {
    pub(crate) fn read(
        pack: &ResourceSet,
        texture: &str,
        atlas: SpriteAtlas,
    ) -> Result<Self, SpriteError> {
        Ok(Self {
            animation: anim::read(pack, texture)?,
            ..Self::image(pack, texture, atlas)?
        })
    }

    pub(crate) fn image(
        pack: &ResourceSet,
        texture: &str,
        atlas: SpriteAtlas,
    ) -> Result<Self, SpriteError> {
        let image = pack.files().image(texture)?;
        Ok(Self {
            data: image.rgba,
            width: image.width,
            height: image.height,
            animation: None,
            atlas,
        })
    }

    pub(crate) fn missing(atlas: SpriteAtlas) -> Self {
        Self {
            data: missing_pixels(),
            width: MISSING_SIZE,
            height: MISSING_SIZE,
            animation: None,
            atlas,
        }
    }

    pub(crate) fn padded_square(self) -> Self {
        if self.animation.is_some() || self.width == self.height {
            return self;
        }
        let side = self.width.max(self.height);
        let image = RgbaImage {
            rgba: self.data,
            width: self.width,
            height: self.height,
        };
        Self {
            data: image.canvas(side, side).rgba,
            width: side,
            height: side,
            ..self
        }
    }

    pub(crate) fn crop(self, rectangle: &Rectangle) -> Self {
        Self {
            data: rows_of(&self.data, self.width, *rectangle)
                .flatten()
                .copied()
                .collect(),
            width: rectangle.width,
            height: rectangle.height,
            ..self
        }
    }

    pub(crate) fn frame(
        &self,
        (width, height): (u32, u32),
        index: u32,
    ) -> impl Iterator<Item = &[u8]> {
        let columns = self.width.checked_div(width).unwrap_or(1).max(1);
        rows_of(
            &self.data,
            self.width,
            Rectangle {
                x: index % columns * width,
                y: index / columns * height,
                width,
                height,
            },
        )
    }
}

fn rows_of(pixels: &[u8], width: u32, rectangle: Rectangle) -> impl Iterator<Item = &[u8]> {
    let columns = rectangle.x as usize..rectangle.x.saturating_add(rectangle.width) as usize;
    pixels
        .as_chunks::<4>()
        .0
        .chunks((width as usize).max(1))
        .skip(rectangle.y as usize)
        .take(rectangle.height as usize)
        .map(move |row| row.get(columns.clone()).unwrap_or_default().as_flattened())
}

pub(crate) fn crop_image(image: &RgbaImage, rectangle: &Rectangle) -> RgbaImage {
    RgbaImage {
        rgba: rows_of(&image.rgba, image.width, *rectangle)
            .flatten()
            .copied()
            .collect(),
        width: rectangle.width,
        height: rectangle.height,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Rectangle {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

pub(crate) fn argb(rgba: &[u8; 4]) -> u32 {
    u32::from_be_bytes([rgba[3], rgba[0], rgba[1], rgba[2]])
}

pub fn rgba(argb: u32) -> [u8; 4] {
    let [a, r, g, b] = argb.to_be_bytes();
    [r, g, b, a]
}
