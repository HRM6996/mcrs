use core::num::NonZero;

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
        let image =
            RgbaImage::decode_png(pack.read(texture)?).map_err(|error| SpriteError::Decode {
                path: texture.to_owned(),
                error,
            })?;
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

    pub(crate) fn crop(self, rectangle: &Rectangle) -> Option<Self> {
        let width = NonZero::new(self.width as usize)?;
        let data = self
            .data
            .as_chunks::<4>()
            .0
            .chunks(width.get())
            .skip(rectangle.y as usize)
            .take(rectangle.height as usize)
            .flat_map(|row| {
                row.iter()
                    .skip(rectangle.x as usize)
                    .take(rectangle.width as usize)
            })
            .flatten()
            .copied()
            .collect();
        Some(Self {
            data,
            width: rectangle.width,
            height: rectangle.height,
            ..self
        })
    }
}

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
