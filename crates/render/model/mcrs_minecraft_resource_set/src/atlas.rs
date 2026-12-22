use crate::anim;
use crate::atlas_notice::AtlasNotice;
use crate::atlas_sources::{Atlases, Listing, Origin, Rectangle};
use crate::resource_set::ResourceSet;
use crate::sprite_atlas::SpriteAtlas;
use crate::sprite_error::SpriteError;
use bevy::prelude::*;
use core::num::NonZero;
use mcrs_minecraft_mesh_format::pack::{MAX_SPRITE_ARRAYS, MAX_SPRITES};
use mcrs_minecraft_mesh_format::pass::Pass;
use mcrs_minecraft_resource::ResourceLocation;
use mcrs_minecraft_resource_pack::{MISSING_SIZE, RgbaImage, missing_pixels, pack_path};
use std::collections::HashMap;
use std::sync::LazyLock;

pub const MISSING_SPRITE: &str = "minecraft:missingno";

pub const ARRAY_LAYERS: usize = 2048;

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Opacity {
    Solid,
    Cutout,
    Translucent,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct Sprite {
    pub array: u8,
    pub layer: u16,
    pub animation: Option<u16>,
    pub atlas: SpriteAtlas,
}

pub struct Animation {
    pub array: u8,
    pub first_layer: u16,
    pub count: u32,
    pub frametime: u32,
    pub interpolate: bool,
}

struct SpriteArray {
    size: u32,
    layers: Vec<Opacity>,
    pixels: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct SpriteMark {
    sprites: usize,
    layers: Vec<u32>,
}

pub struct SpriteDelta<'a> {
    pub arrays: Vec<ArrayDelta>,
    pub first_sprite: u32,
    pub sprites: &'a [Sprite],
    pub animations: &'a [Animation],
}

pub struct ArrayDelta {
    pub size: u32,
    pub layers: u32,
    pub first: u32,
    pub mips: Vec<Vec<u8>>,
}

#[derive(Default)]
pub struct SpriteRegistry {
    arrays: Vec<SpriteArray>,
    index: HashMap<String, u16>,
    table: Vec<Sprite>,
    animations: Vec<Animation>,
    atlases: Atlases,
}

struct Source {
    data: Vec<u8>,
    width: u32,
    height: u32,
    animation: Option<anim::Animation>,
    atlas: SpriteAtlas,
}

impl Source {
    fn read(pack: &ResourceSet, texture: &str, atlas: SpriteAtlas) -> Result<Self, SpriteError> {
        Ok(Self {
            animation: anim::read(pack, texture)?,
            ..Self::image(pack, texture, atlas)?
        })
    }

    fn image(pack: &ResourceSet, texture: &str, atlas: SpriteAtlas) -> Result<Self, SpriteError> {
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

    fn missing(atlas: SpriteAtlas) -> Self {
        Self {
            data: missing_pixels(),
            width: MISSING_SIZE,
            height: MISSING_SIZE,
            animation: None,
            atlas,
        }
    }

    fn crop(self, rectangle: &Rectangle) -> Self {
        let data = self
            .data
            .as_chunks::<4>()
            .0
            .chunks(self.width as usize)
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
        Self {
            data,
            width: rectangle.width,
            height: rectangle.height,
            ..self
        }
    }
}

impl SpriteRegistry {
    #[expect(
        clippy::len_without_is_empty,
        reason = "the registry is addressed by sprite index and nothing asks whether it is empty"
    )]
    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn sprite(&self, id: u16) -> Option<Sprite> {
        self.table.get(usize::from(id)).copied()
    }

    pub fn side(&self, id: u16) -> Option<u32> {
        let sprite = self.sprite(id)?;
        self.arrays
            .get(usize::from(sprite.array))
            .map(|array| array.size)
    }

    #[must_use]
    pub fn mark(&self) -> SpriteMark {
        SpriteMark {
            sprites: self.table.len(),
            layers: self.arrays.iter().map(SpriteArray::layers).collect(),
        }
    }

    #[must_use]
    pub fn delta(&self, mark: &SpriteMark) -> Option<SpriteDelta<'_>> {
        let sprites = self
            .table
            .get(mark.sprites..)
            .filter(|sprites| !sprites.is_empty())?;
        let arrays = self
            .arrays
            .iter()
            .enumerate()
            .map(|(index, array)| {
                let first = mark.layers.get(index).copied().unwrap_or(0);
                ArrayDelta {
                    size: array.size,
                    layers: array.layers(),
                    first,
                    mips: array.mips(first as usize),
                }
            })
            .collect();
        Some(SpriteDelta {
            arrays,
            first_sprite: mark.sprites as u32,
            sprites,
            animations: &self.animations,
        })
    }

    pub fn atlas(&self, id: u16) -> SpriteAtlas {
        self.sprite(id)
            .map_or(SpriteAtlas::Block, |sprite| sprite.atlas)
    }

    pub fn opacity(&self, id: u16) -> Opacity {
        self.sprite(id)
            .and_then(|sprite| {
                let array = self.arrays.get(usize::from(sprite.array))?;
                array.layers.get(usize::from(sprite.layer)).copied()
            })
            .unwrap_or(Opacity::Translucent)
    }

    pub fn load_atlases(&mut self, pack: &ResourceSet) -> Result<Vec<AtlasNotice>, SpriteError> {
        let mut notices = Vec::new();
        self.atlases = Atlases::load(pack, &mut notices)?;
        for (name, &id) in &self.index {
            if let Some(sprite) = self.table.get_mut(usize::from(id)) {
                sprite.atlas = match self.atlases.find(pack, ResourceLocation::read(name)?)? {
                    Listing::Listed { atlas, .. } => atlas,
                    Listing::Removed | Listing::Unlisted => SpriteAtlas::Block,
                };
            }
        }
        Ok(notices)
    }

    fn source(&self, pack: &ResourceSet, id: &str) -> Result<Source, SpriteError> {
        let location = ResourceLocation::read(id)?;
        let path = pack_path(location, "textures", "png");
        match self.atlases.find(pack, location)? {
            Listing::Listed {
                atlas,
                origin: Origin::Texture(texture),
            } => Source::read(pack, &texture, atlas),
            Listing::Listed {
                atlas,
                origin: Origin::Permuted { texture, mapping },
            } => {
                let mut source = Source::image(pack, texture, atlas)?;
                for pixel in source.data.as_chunks_mut::<4>().0 {
                    *pixel = rgba(mapping.apply(argb(pixel)));
                }
                Ok(source)
            }
            Listing::Listed {
                atlas,
                origin:
                    Origin::Region {
                        texture,
                        region,
                        divisor,
                    },
            } => {
                let image = Source::image(pack, texture, atlas)?;
                Ok(
                    match region.rectangle(divisor, (image.width, image.height)) {
                        Some(rectangle) => image.crop(&rectangle),
                        None => Source::missing(atlas),
                    },
                )
            }
            Listing::Listed {
                atlas,
                origin: Origin::Missing,
            } => Ok(Source::missing(atlas)),
            Listing::Unlisted if pack.get(&path).is_some() => {
                Source::read(pack, &path, SpriteAtlas::Block)
            }
            Listing::Unlisted if location == MISSING_SPRITE => {
                Ok(Source::missing(SpriteAtlas::Block))
            }
            Listing::Removed | Listing::Unlisted => Err(SpriteError::NotInPack { path }),
        }
    }

    pub fn frames(&self, id: u16) -> Vec<&[u8]> {
        let Some(sprite) = self.sprite(id) else {
            return Vec::new();
        };
        let Some(array) = self.arrays.get(usize::from(sprite.array)) else {
            return Vec::new();
        };
        let count = sprite.animation.map_or(1, |index| {
            self.animations
                .get(usize::from(index))
                .map_or(1, |animation| animation.count as usize)
        });
        (0..count)
            .filter_map(|step| array.layer(usize::from(sprite.layer) + step))
            .collect()
    }

    fn array_with_room(
        &mut self,
        id: &str,
        side: u32,
        layers: usize,
    ) -> Result<usize, SpriteError> {
        let fits =
            |array: &SpriteArray| array.size == side && array.layers.len() + layers <= ARRAY_LAYERS;
        if let Some(index) = self.arrays.iter().position(fits) {
            return Ok(index);
        }
        if self.arrays.len() >= MAX_SPRITE_ARRAYS {
            let coarser = |array: &SpriteArray| {
                array.size > side
                    && array.size.is_multiple_of(side)
                    && (array.size / side).is_power_of_two()
                    && array.layers.len() + layers <= ARRAY_LAYERS
            };
            let finest = self
                .arrays
                .iter()
                .enumerate()
                .filter(|(_, array)| coarser(array));
            if let Some((index, _)) = finest.min_by_key(|(_, array)| array.size) {
                return Ok(index);
            }
            return Err(SpriteError::TooManyArrays {
                id: id.to_owned(),
                needed: self.arrays.len() + 1,
                limit: MAX_SPRITE_ARRAYS,
            });
        }
        self.arrays.push(SpriteArray {
            size: side,
            layers: Vec::new(),
            pixels: Vec::new(),
        });
        Ok(self.arrays.len() - 1)
    }

    pub fn intern(&mut self, pack: &ResourceSet, id: &str) -> Result<u16, SpriteError> {
        if let Some(&sprite) = self.index.get(id) {
            return Ok(sprite);
        }
        if self.table.len() >= MAX_SPRITES {
            return Err(SpriteError::TooManySprites {
                id: id.to_owned(),
                limit: MAX_SPRITES,
            });
        }
        let path = pack_path(ResourceLocation::read(id)?, "textures", "png");
        let Source {
            data,
            width,
            height,
            animation,
            atlas,
        } = entity_square(id, self.source(pack, id)?);
        let image_size = (width, height);
        let (frame_width, frame_height) = match &animation {
            Some(animation) => animation.frame_size(image_size),
            None => (width, width),
        };
        if frame_width != frame_height {
            return Err(SpriteError::FrameNotSquare {
                path,
                width: frame_width,
                height: frame_height,
            });
        }
        let Some(side) = NonZero::new(frame_width as usize) else {
            return Err(SpriteError::EmptyFrame { path });
        };

        let sequence = match &animation {
            Some(animation) => animation.unroll(id, image_size),
            None => anim::Unrolled {
                frames: Vec::new(),
                frametime: 1,
            },
        };
        let frames: &[u32] = if sequence.frames.is_empty() {
            &[0]
        } else {
            &sequence.frames
        };
        let mut pixels =
            Vec::with_capacity(frames.len() * (frame_width * frame_width * 4) as usize);
        for &frame in frames {
            let cut = cut(&data, image_size.0, frame_width, frame).ok_or_else(|| {
                SpriteError::NoFrame {
                    path: path.clone(),
                    frame,
                }
            })?;
            pixels.extend_from_slice(&cut);
        }
        let opacity = opacity_of(&pixels);

        let index = self.array_with_room(id, frame_width, frames.len())?;
        let array = self
            .arrays
            .get_mut(index)
            .ok_or_else(|| SpriteError::NoArray {
                id: id.to_owned(),
                index,
            })?;
        let layer = array.layers.len() as u16;
        array
            .layers
            .extend(std::iter::repeat_n(opacity, frames.len()));
        if array.size == frame_width {
            array.pixels.extend_from_slice(&pixels);
        } else {
            array
                .pixels
                .extend(scale_up(&pixels, side, array.size / frame_width));
        }
        let animation = (!sequence.frames.is_empty()).then(|| {
            self.animations.push(Animation {
                array: index as u8,
                first_layer: layer,
                count: frames.len() as u32,
                frametime: sequence.frametime,
                interpolate: animation.is_some_and(|a| a.interpolate),
            });
            (self.animations.len() - 1) as u16
        });
        let sprite = self.table.len() as u16;
        self.table.push(Sprite {
            array: index as u8,
            layer,
            animation,
            atlas,
        });
        self.index.insert(id.to_string(), sprite);
        Ok(sprite)
    }

    pub fn intern_or_missing(
        &mut self,
        pack: &ResourceSet,
        id: &str,
        lacking: &mut Vec<SpriteError>,
    ) -> Result<u16, SpriteError> {
        match self.intern(pack, id) {
            Err(
                error @ (SpriteError::TooManySprites { .. } | SpriteError::TooManyArrays { .. }),
            ) => Err(error),
            Err(error) => {
                if !lacking.contains(&error) {
                    lacking.push(error);
                }
                self.intern(pack, MISSING_SPRITE)
            }
            found => found,
        }
    }
}

pub(crate) fn argb(rgba: &[u8; 4]) -> u32 {
    u32::from_be_bytes([rgba[3], rgba[0], rgba[1], rgba[2]])
}

pub fn rgba(argb: u32) -> [u8; 4] {
    let [a, r, g, b] = argb.to_be_bytes();
    [r, g, b, a]
}

fn entity_square(id: &str, source: Source) -> Source {
    let entity = id
        .split_once(':')
        .map_or(id, |(_, path)| path)
        .starts_with("entity/");
    if !entity || source.animation.is_some() || source.width == source.height {
        return source;
    }
    let Some(width) = NonZero::new(source.width as usize) else {
        return source;
    };
    let side = NonZero::new(source.height as usize).map_or(width, |height| width.max(height));
    let Ok(extent) = u32::try_from(side.get()) else {
        return source;
    };
    Source {
        data: pad_square(&source.data, width, side),
        width: extent,
        height: extent,
        animation: None,
        atlas: source.atlas,
    }
}

fn pad_square(data: &[u8], width: NonZero<usize>, side: NonZero<usize>) -> Vec<u8> {
    let mut out = vec![[0u8; 4]; side.get() * side.get()];
    let rows = data
        .as_chunks::<4>()
        .0
        .chunks(width.get())
        .filter(|texels| texels.len() == width.get());
    for (target, row) in out.chunks_mut(side.get()).zip(rows) {
        for (texel, source) in target.iter_mut().zip(row) {
            *texel = *source;
        }
    }
    out.into_iter().flatten().collect()
}

fn cut(data: &[u8], image_width: u32, side: u32, frame: u32) -> Option<Vec<u8>> {
    let columns = (image_width / side).max(1);
    let (left, top) = (frame % columns * side, frame / columns * side);
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for row in 0..side {
        let start = (((top + row) * image_width + left) * 4) as usize;
        pixels.extend_from_slice(data.get(start..start + (side * 4) as usize)?);
    }
    Some(pixels)
}

fn opacity_of(pixels: &[u8]) -> Opacity {
    let mut opaque = true;
    let mut binary = true;
    for &[.., alpha] in pixels.as_chunks::<4>().0 {
        if alpha != 255 {
            opaque = false;
        }
        if alpha != 255 && alpha != 0 {
            binary = false;
        }
    }
    match (opaque, binary) {
        (true, _) => Opacity::Solid,
        (false, true) => Opacity::Cutout,
        (false, false) => Opacity::Translucent,
    }
}

fn scale_up(pixels: &[u8], side: NonZero<usize>, factor: u32) -> impl Iterator<Item = u8> + '_ {
    let factor = factor as usize;
    pixels
        .as_chunks::<4>()
        .0
        .chunks(side.get())
        .filter(move |texels| texels.len() == side.get())
        .flat_map(move |texels| {
            let wide = texels
                .iter()
                .flat_map(move |texel| std::iter::repeat_n(texel, factor))
                .flatten();
            std::iter::repeat_n(wide, factor).flatten().copied()
        })
}

impl SpriteArray {
    fn layers(&self) -> u32 {
        self.layers.len() as u32
    }

    fn layer(&self, layer: usize) -> Option<&[u8]> {
        let stride = (self.size * self.size * 4) as usize;
        self.pixels.get(layer * stride..(layer + 1) * stride)
    }

    fn mips(&self, from: usize) -> Vec<Vec<u8>> {
        let stride = (self.size * self.size * 4) as usize;
        mip_levels(
            self.pixels.get(from * stride..).unwrap_or_default(),
            self.layers.get(from..).unwrap_or_default(),
            self.size as usize,
        )
    }
}

const TEXEL_BYTES: NonZero<usize> = NonZero::new(4).unwrap();

fn layer_bytes(side: NonZero<usize>) -> Option<NonZero<usize>> {
    side.checked_mul(side)?.checked_mul(TEXEL_BYTES)
}

fn mip_levels(pixels: &[u8], opacities: &[Opacity], size: usize) -> Vec<Vec<u8>> {
    let Some(mut side) = NonZero::new(size) else {
        return Vec::new();
    };
    let Some(mut layer) = layer_bytes(side) else {
        return Vec::new();
    };
    let layers = opacities.len();
    let size = side.get();
    let first_layers = pixels
        .chunks(layer.get())
        .filter(|chunk| chunk.len() == layer.get())
        .zip(opacities);
    let targets: Vec<Option<f32>> = first_layers
        .clone()
        .map(|(layer, &opacity)| {
            (opacity == Opacity::Cutout).then(|| coverage(layer, size * size, 1.0))
        })
        .collect();

    let first: Vec<u8> = first_layers.flat_map(|(layer, _)| layer).copied().collect();
    let mut levels = vec![first];
    while let Some((half_side, half_layer)) = NonZero::new(side.get() / 2)
        .and_then(|half_side| Some((half_side, layer_bytes(half_side)?)))
    {
        let (size, half) = (side.get(), half_side.get());
        let Some(previous) = levels.last() else {
            break;
        };
        let mut level = vec![0u8; half_layer.get() * layers];
        let sources = previous.chunks(layer.get());
        let targets_by_layer = level.chunks_mut(half_layer.get()).zip(&targets);
        for (src, (dst, target)) in sources.zip(targets_by_layer) {
            for (index, texel) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (index % half, index / half);
                *texel = downsample_2x2(src, size, x * 2, y * 2);
            }
            if let Some(target) = *target {
                match_coverage(dst, half * half, target);
            }
        }
        levels.push(level);
        side = half_side;
        layer = half_layer;
    }
    levels
}

static SRGB_TO_LINEAR: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|byte| Srgba::gamma_function(byte as f32 / 255.0)));

fn srgb_to_linear(byte: u8) -> f32 {
    SRGB_TO_LINEAR
        .get(usize::from(byte))
        .copied()
        .unwrap_or(0.0)
}

fn linear_to_srgb(light: f32) -> u8 {
    (Srgba::gamma_function_inverse(light) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn coverage(pixels: &[u8], texels: usize, scale: f32) -> f32 {
    let kept = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .take(texels)
        .filter(|&&[.., alpha]| f32::from(alpha) * scale >= 128.0)
        .count();
    kept as f32 / texels as f32
}

fn match_coverage(pixels: &mut [u8], texels: usize, target: f32) {
    let (mut lo, mut hi) = (0.0f32, 4.0f32);
    for _ in 0..10 {
        let mid = 0.5 * (lo + hi);
        if coverage(pixels, texels, mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    for [.., alpha] in pixels.as_chunks_mut::<4>().0.iter_mut().take(texels) {
        *alpha = (f32::from(*alpha) * hi).round().min(255.0) as u8;
    }
}

fn downsample_2x2(src: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let mut light = [0f32; 3];
    let mut alpha = 0u32;
    let mut weight = 0f32;
    for dy in 0..2 {
        for dx in 0..2 {
            let start = ((y + dy) * stride + x + dx) * 4;
            let Some(&[r, g, b, a]) = src.get(start..start + 4) else {
                continue;
            };
            for (sum, channel) in light.iter_mut().zip([r, g, b]) {
                *sum += srgb_to_linear(channel) * f32::from(a);
            }
            alpha += u32::from(a);
            weight += f32::from(a);
        }
    }
    if weight == 0.0 {
        return [0; 4];
    }
    let [r, g, b] = light.map(|sum| linear_to_srgb(sum / weight));
    [r, g, b, (alpha / 4) as u8]
}

impl From<Opacity> for Pass {
    fn from(opacity: Opacity) -> Pass {
        match opacity {
            Opacity::Solid => Pass::Solid,
            Opacity::Cutout => Pass::Cutout,
            Opacity::Translucent => Pass::Translucent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas_sources::permutation_count;

    fn one_sprite(size: usize, opacity: Opacity, pixels: Vec<u8>) -> SpriteArray {
        SpriteArray {
            size: size as u32,
            layers: vec![opacity],
            pixels,
        }
    }

    fn stencil(size: usize, keep: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let mut pixels = vec![255u8; size * size * 4];
        for y in 0..size {
            for x in 0..size {
                pixels[(y * size + x) * 4 + 3] = keep(x, y);
            }
        }
        pixels
    }

    fn level_coverage(level: &[u8]) -> f32 {
        coverage(level, level.len() / 4, 1.0)
    }

    #[test]
    fn a_sprite_past_a_full_array_goes_into_the_finest_coarser_one() {
        let mut registry = SpriteRegistry::default();
        for size in [16, 256, 48, 32] {
            registry.arrays.push(SpriteArray {
                size,
                layers: Vec::new(),
                pixels: Vec::new(),
            });
        }
        registry.arrays[0].layers = vec![Opacity::Solid; ARRAY_LAYERS];
        assert_eq!(registry.array_with_room("a", 16, 1).unwrap(), 3);
        registry.arrays[3].layers = vec![Opacity::Solid; ARRAY_LAYERS];
        assert_eq!(registry.array_with_room("b", 16, 1).unwrap(), 1);
        assert!(registry.array_with_room("c", 20, 1).is_err());
    }

    #[test]
    fn scaling_up_repeats_every_texel_on_both_axes() {
        let pixels: Vec<u8> = (0..4u8).flat_map(|texel| [texel; 4]).collect();
        let scaled: Vec<u8> = scale_up(&pixels, NonZero::new(2).unwrap(), 2)
            .step_by(4)
            .collect();
        assert_eq!(scaled, [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3]);
    }

    #[test]
    fn downsampling_averages_light_rather_than_encoded_bytes() {
        let src = [0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0];
        let dst = downsample_2x2(&src, 2, 0, 0);
        assert_eq!(&dst[..3], &[188, 188, 188]);
    }

    #[test]
    fn an_alpha_tested_sprite_keeps_its_coverage_in_every_mip() {
        let size = 16;
        let pixels = stencil(size, |x, y| if (x + y) % 2 == 0 { 255 } else { 0 });
        let levels = one_sprite(size, Opacity::Cutout, pixels).mips(0);
        assert_eq!(levels.len(), 5);
        for (level, data) in levels.iter().enumerate() {
            let kept = level_coverage(data);
            assert!(kept >= 0.5, "level {level} kept only {kept} of the sprite");
        }
    }

    #[test]
    fn a_translucent_sprite_keeps_its_alpha_as_it_is() {
        let size = 16;
        let levels = one_sprite(size, Opacity::Translucent, stencil(size, |_, _| 100)).mips(0);
        for (level, data) in levels.iter().enumerate() {
            let alpha: Vec<u8> = data.iter().skip(3).step_by(4).copied().collect();
            assert!(
                alpha.iter().all(|&a| a == 100),
                "level {level} rescaled a translucent alpha"
            );
        }
    }

    mod jar {
        use super::*;

        #[test]
        fn sprites_and_atlases_read_the_resource_pack() {
            the_mips_of_a_tail_of_stills_match_the_whole_chain();
            sprites_of_different_sizes_land_in_different_arrays();
            a_sequence_that_revisits_a_frame_lays_it_down_twice();
            a_sequence_starting_part_way_through_the_image_starts_there();
            an_animation_names_its_own_layers_whatever_order_the_interning_took();
            a_sprite_is_interned_once();
            every_atlas_parses_and_the_item_trims_permute_into_sprites();
            the_missing_sprite_is_a_generated_checker();
            sprites_interned_before_the_atlas_lists_load_take_their_atlas();
        }
    }

    fn the_mips_of_a_tail_of_stills_match_the_whole_chain() {
        let mut registry = SpriteRegistry::default();
        for id in [
            "minecraft:block/stone",
            "minecraft:block/dirt",
            "minecraft:block/oak_leaves",
        ] {
            registry.intern(ResourceSet::corpus().unwrap(), id).unwrap();
        }
        let array = &registry.arrays[0];
        let whole = array.mips(0);
        let tail = array.mips(1);
        assert_eq!(tail.len(), whole.len());
        for (level, (all, some)) in whole.iter().zip(&tail).enumerate() {
            let size = (array.size as usize >> level).max(1);
            let stride = size * size * 4;
            assert_eq!(&all[stride..], &some[..], "level {level}");
        }
    }

    fn sprites_of_different_sizes_land_in_different_arrays() {
        let mut registry = SpriteRegistry::default();
        let small = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/stone")
            .unwrap();
        let large = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/water_flow")
            .unwrap();
        let also_small = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/dirt")
            .unwrap();
        assert_eq!(
            (small, large, also_small),
            (0, 1, 2),
            "ids count up as interned"
        );
        let (small, large, also_small) = (
            registry.sprite(small).unwrap(),
            registry.sprite(large).unwrap(),
            registry.sprite(also_small).unwrap(),
        );
        assert_ne!(small.array, large.array, "16x16 and 32x32 share an array");
        assert_eq!(small.array, also_small.array);
        assert_eq!(
            (small.layer, also_small.layer),
            (0, 1),
            "layers restart per array"
        );
        assert_eq!(large.layer, 0);
        assert_eq!(large.animation, Some(0));

        let sizes: Vec<u32> = registry.arrays.iter().map(|array| array.size).collect();
        assert_eq!(sizes, [16, 32]);
        let counts: Vec<usize> = (0..registry.arrays.len())
            .map(|array| {
                registry
                    .table
                    .iter()
                    .filter(|s| s.array as usize == array)
                    .count()
            })
            .collect();
        assert_eq!(counts, [2, 1]);
        for array in registry.arrays {
            let expected = (array.size * array.size * 4) as usize * array.layers() as usize;
            assert_eq!(array.pixels.len(), expected);
        }
    }

    fn layer(array: &SpriteArray, layer: usize) -> &[u8] {
        array.layer(layer).unwrap()
    }

    fn a_sequence_that_revisits_a_frame_lays_it_down_twice() {
        let mut registry = SpriteRegistry::default();
        registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/lava_still")
            .unwrap();
        let array = &registry.arrays[0];
        assert_eq!(array.layers(), 38);
        assert_eq!(layer(array, 18), layer(array, 20));
        assert_ne!(layer(array, 18), layer(array, 19));
    }

    fn a_sequence_starting_part_way_through_the_image_starts_there() {
        let mut registry = SpriteRegistry::default();
        registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/fire_0")
            .unwrap();
        let array = &registry.arrays[0];
        assert_eq!(array.layers(), 32);
        let stride = (array.size * array.size * 4) as usize;
        let image = ResourceSet::corpus()
            .unwrap()
            .read(&pack_path(
                ResourceLocation::read("minecraft:block/fire_0").unwrap(),
                "textures",
                "png",
            ))
            .unwrap();
        let data = RgbaImage::decode_png(image).unwrap().rgba;
        assert_eq!(layer(array, 0), &data[16 * stride..17 * stride]);
        assert_eq!(layer(array, 16), &data[..stride]);
    }

    fn source_frames(id: &str) -> Vec<Vec<u8>> {
        let bytes = ResourceSet::corpus()
            .unwrap()
            .read(&pack_path(
                ResourceLocation::read(id).unwrap(),
                "textures",
                "png",
            ))
            .unwrap();
        let image = RgbaImage::decode_png(bytes).unwrap();
        let side = image.width as usize;
        let stride = side * side * 4;
        image
            .rgba
            .chunks_exact(stride)
            .map(<[u8]>::to_vec)
            .collect()
    }

    fn an_animation_names_its_own_layers_whatever_order_the_interning_took() {
        let mut registry = SpriteRegistry::default();
        let stone = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/stone")
            .unwrap();
        let kelp = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/kelp")
            .unwrap();
        let dirt = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/dirt")
            .unwrap();
        let seagrass = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/seagrass")
            .unwrap();

        let array = &registry.arrays[0];
        let layer = |index: usize| array.layer(index).unwrap();

        assert_eq!(
            (
                registry.sprite(stone).unwrap().layer,
                registry.sprite(dirt).unwrap().layer,
            ),
            (0, 21),
            "a still takes the layer after whatever came before it"
        );
        assert_eq!(layer(0), &source_frames("minecraft:block/stone")[0][..]);
        assert_eq!(layer(21), &source_frames("minecraft:block/dirt")[0][..]);

        for (id, sprite) in [
            ("minecraft:block/kelp", kelp),
            ("minecraft:block/seagrass", seagrass),
        ] {
            let sprite = registry.sprite(sprite).unwrap();
            let animation =
                &registry.animations[sprite.animation.expect("the sprite animates") as usize];
            let base = animation.first_layer as usize;
            assert_eq!(base, sprite.layer as usize);
            let frames = source_frames(id);
            assert_eq!(animation.count as usize, frames.len());
            for (step, frame) in frames.iter().enumerate().take(animation.count as usize) {
                assert_eq!(layer(base + step), &frame[..], "{id} step {step}");
            }
        }
    }

    #[test]
    fn a_frame_is_cut_out_of_the_grid_it_sits_in() {
        let mut image = vec![0u8; 4 * 4 * 4];
        for y in 0..4usize {
            for x in 0..4usize {
                image[(y * 4 + x) * 4] = (y / 2 * 2 + x / 2) as u8;
            }
        }
        for frame in 0..4u32 {
            let cut = cut(&image, 4, 2, frame).expect("the frame is inside the image");
            assert!(
                cut.iter().step_by(4).all(|&byte| u32::from(byte) == frame),
                "frame {frame} was cut from the wrong cell",
            );
        }
        assert!(
            cut(&image, 4, 2, 4).is_none(),
            "a frame past the last one is not there"
        );
    }

    #[test]
    fn opacity_is_taken_over_every_frame_rather_than_the_first() {
        let opaque = [255u8, 255, 255, 255];
        let half = [255u8, 255, 255, 128];
        let cut_out = [255u8, 255, 255, 0];
        assert_eq!(opacity_of(&opaque), Opacity::Solid);
        assert_eq!(opacity_of(&[opaque, opaque].concat()), Opacity::Solid);
        assert_eq!(opacity_of(&[opaque, cut_out].concat()), Opacity::Cutout);
        assert_eq!(opacity_of(&[opaque, half].concat()), Opacity::Translucent);
        assert_eq!(opacity_of(&[cut_out, half].concat()), Opacity::Translucent);
    }

    fn a_sprite_is_interned_once() {
        let mut registry = SpriteRegistry::default();
        let first = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/stone")
            .unwrap();
        let again = registry
            .intern(ResourceSet::corpus().unwrap(), "minecraft:block/stone")
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn downsampling_ignores_the_colour_of_transparent_texels() {
        let src = [255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let dst = downsample_2x2(&src, 2, 0, 0);
        assert_eq!(&dst[..3], &[255, 255, 255]);
        assert_eq!(dst[3], 63);
    }

    fn every_atlas_parses_and_the_item_trims_permute_into_sprites() {
        let pack = ResourceSet::corpus().unwrap();
        assert_eq!(permutation_count(pack), 64);
        let mut registry = SpriteRegistry::default();
        assert_eq!(registry.load_atlases(pack).unwrap(), []);
        let quartz = registry
            .intern(pack, "minecraft:trims/items/chestplate_trim_quartz")
            .unwrap();
        let base = registry
            .intern(pack, "minecraft:trims/items/chestplate_trim")
            .unwrap();
        let quartz_pixels = registry.frames(quartz)[0].to_vec();
        let base_pixels = registry.frames(base)[0].to_vec();
        assert_ne!(quartz_pixels, base_pixels);
        for (q, b) in quartz_pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(base_pixels.as_chunks::<4>().0)
        {
            assert_eq!(q[3] == 0, b[3] == 0);
        }
        assert!(
            registry
                .intern(pack, "minecraft:trims/items/chestplate_trim_nope")
                .is_err()
        );
    }

    #[test]
    fn a_sprite_that_a_filter_removes_is_not_in_the_pack() {
        const STONE: &str = "minecraft/textures/block/stone.png";
        let mut pack = ResourceSet::default();
        for (path, text) in [
            (STONE, ""),
            (
                "minecraft/atlases/blocks.json",
                r#"{"sources":[{"type":"directory","source":"block","prefix":"block/"},{"type":"filter","pattern":{"path":"stone"}}]}"#,
            ),
        ] {
            pack.add_file(path, text.as_bytes().to_vec()).unwrap();
        }
        let mut registry = SpriteRegistry::default();
        assert_eq!(registry.load_atlases(&pack).unwrap(), []);
        assert_eq!(
            registry.intern(&pack, "minecraft:block/stone").unwrap_err(),
            SpriteError::NotInPack {
                path: STONE.to_owned()
            }
        );
        assert!(registry.intern(&pack, MISSING_SPRITE).is_ok());
    }

    fn sprites_interned_before_the_atlas_lists_load_take_their_atlas() {
        let pack = ResourceSet::corpus().unwrap();
        let mut registry = SpriteRegistry::default();
        let cases = [
            ("minecraft:item/stick", SpriteAtlas::Item),
            ("minecraft:block/stone", SpriteAtlas::Block),
        ];
        let ids: Vec<u16> = cases
            .iter()
            .map(|(id, _)| registry.intern(pack, id).unwrap())
            .collect();
        registry.load_atlases(pack).unwrap();
        for ((name, atlas), id) in cases.iter().zip(ids) {
            assert_eq!(registry.atlas(id), *atlas, "{name}");
        }
    }

    fn the_missing_sprite_is_a_generated_checker() {
        let mut registry = SpriteRegistry::default();
        let sprite = registry
            .intern(ResourceSet::corpus().unwrap(), MISSING_SPRITE)
            .unwrap();
        let pixels = registry.frames(sprite)[0];
        assert_eq!(pixels.len(), 16 * 16 * 4);
        assert_eq!(&pixels[..4], &[0, 0, 0, 0xFF]);
        assert_eq!(&pixels[8 * 4..8 * 4 + 4], &[0xF8, 0, 0xF8, 0xFF]);
        assert_eq!(registry.opacity(sprite), Opacity::Solid);
    }
}
