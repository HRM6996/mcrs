use crate::gui_atlas_layout::GuiAtlasLayout;
use crate::gui_images::GuiImages;
use crate::gui_sprite_id::GuiSpriteId;
use crate::gui_texture_id::GuiTextureId;
use crate::sprite::{GuiSprite, Scaling};
use crate::stitch_request::{StitchRequest, StitchRequests};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::{IRect, IVec2, UVec2};
use bevy::prelude::*;
use core::num::NonZero;
use mcrs_minecraft_font::{CELL, COLUMNS, Font, MISSING_GLYPH_SIZE, ROWS, missing_glyph_pixels};
use mcrs_minecraft_resource_pack::{PackFiles, RgbaImage};
use std::collections::HashMap;
use wgpu_types::{Extent3d, TextureDimension, TextureFormat};

#[derive(Resource)]
pub struct GuiImageHandles {
    atlas: Handle<Image>,
    glint: Handle<Image>,
}

pub(crate) const ATLAS_WIDTH: u32 = 512;
const GLINT: &str = "misc/enchanted_glint_item";
const SWITCHER: &str = "container/gamemode_switcher";
pub(crate) const SWITCHER_WIDTH: u32 = 125;
pub(crate) const SWITCHER_HEIGHT: u32 = 75;
pub const BLANK: &str = "blank";
pub(crate) const MISSING: &str = "missing";
pub(crate) const MISSING_GLYPH: &str = "font/missing";
pub(crate) const GLYPH_CACHE: &str = "glyph cache";

pub const GUI_TEXTURES: [&str; 24] = [
    "hud/hotbar",
    "hud/hotbar_selection",
    "hud/hotbar_offhand_left",
    "hud/food_empty",
    "hud/food_full",
    "hud/food_half",
    "hud/crosshair",
    "hud/crosshair_attack_indicator_full",
    "hud/crosshair_attack_indicator_background",
    "hud/crosshair_attack_indicator_progress",
    "container/slot_highlight_back",
    "container/slot_highlight_front",
    "container/slot/helmet",
    "container/slot/chestplate",
    "container/slot/leggings",
    "container/slot/boots",
    "container/slot/shield",
    "recipe_book/button",
    "recipe_book/button_highlighted",
    SWITCHER,
    "gamemode_switcher/slot",
    "gamemode_switcher/selection",
    GLINT,
    "icon/chat_modified",
];

fn texture_path(name: &str) -> String {
    match name {
        SWITCHER => format!("minecraft/textures/gui/{name}.png"),
        GLINT => format!("minecraft/textures/{name}.png"),
        _ => format!("minecraft/textures/gui/sprites/{name}.png"),
    }
}

pub struct GuiAtlasParts {
    pub layout: GuiAtlasLayout,
    pub atlas: Image,
    pub glint: Image,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Packed {
    Named(&'static str),
    Page(usize),
}

pub fn load_gui_atlas(
    pack: &PackFiles,
    font: &Font,
    requests: &StitchRequests,
    mut commands: Commands,
) {
    let parts = build_gui_atlas(pack, font, requests);
    let GuiAtlasParts {
        layout,
        atlas,
        glint,
    } = parts;
    let glyph_origin = layout.glyph_origin.as_uvec2();
    commands.insert_resource(layout);
    commands.queue(move |world: &mut World| {
        let Some(mut assets) = world.get_resource_mut::<Assets<Image>>() else {
            error!("the GUI atlas has no Assets<Image> to enter");
            return;
        };
        let handles = GuiImageHandles {
            atlas: assets.add(atlas),
            glint: assets.add(glint),
        };
        let images = GuiImages::new(handles.atlas.id(), handles.glint.id(), glyph_origin);
        world.insert_resource(handles);
        world.insert_resource(images);
    });
}

fn srgb_image(width: u32, height: u32, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn glint_image(glint: Option<RgbaImage>) -> Image {
    let filter = if glint.is_some() {
        ImageFilterMode::Linear
    } else {
        ImageFilterMode::Nearest
    };
    let RgbaImage {
        rgba,
        width,
        height,
    } = glint.unwrap_or_else(RgbaImage::missing);
    let mut image = srgb_image(width, height, rgba);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("enchanted glint".to_owned()),
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: filter,
        min_filter: filter,
        ..default()
    });
    image
}

#[expect(
    clippy::too_many_lines,
    reason = "one load packs every texture in the order each placement depends on the last"
)]
pub fn build_gui_atlas(pack: &PackFiles, font: &Font, requests: &StitchRequests) -> GuiAtlasParts {
    let mut loading = Loading {
        pack,
        images: Vec::new(),
        lacking: Vec::new(),
    };
    for id in GuiTextureId::ALL {
        let image = loading.read(id.name(), &format!("minecraft/{}", id.name()));
        loading.keep(id.name(), image);
    }
    let sprite_scalings = GuiSpriteId::ALL.map(|id| (id, loading.sprite(id.name(), u32::MAX)));
    let mut glint = None;
    for name in GUI_TEXTURES {
        match name {
            GLINT => glint = loading.read(name, &texture_path(name)),
            SWITCHER => {
                let extent = UVec2::new(SWITCHER_WIDTH, SWITCHER_HEIGHT);
                loading.background(name, &texture_path(name), extent);
            }
            _ => {
                loading.sprite(name, u32::MAX);
            }
        }
    }
    for request in requests.iter() {
        match request {
            StitchRequest::Sprite { region } => {
                loading.sprite(region, ATLAS_WIDTH);
            }
            StitchRequest::Background {
                texture,
                region,
                extent,
            } => {
                let path = format!("{}/{}", texture.namespace(), texture.path());
                loading.background(region, &path, extent);
            }
        }
    }
    let Loading {
        mut images,
        lacking,
        ..
    } = loading;
    for (source, page) in font.bitmap_pages() {
        let (width, height) = page.size();
        images.push((
            Packed::Page(source),
            RgbaImage {
                rgba: page.pixels().to_vec(),
                width: width.get(),
                height: height.get(),
            },
        ));
    }
    let blank = RgbaImage {
        rgba: vec![255; 16],
        width: 2,
        height: 2,
    };
    images.push((Packed::Named(BLANK), blank));
    images.push((Packed::Named(MISSING), RgbaImage::missing()));
    images.push((
        Packed::Named(MISSING_GLYPH),
        RgbaImage {
            rgba: missing_glyph_pixels(),
            width: MISSING_GLYPH_SIZE.0,
            height: MISSING_GLYPH_SIZE.1,
        },
    ));
    let (cache_width, cache_height) = ((COLUMNS * CELL) as u32, (ROWS * CELL) as u32);
    images.push((
        Packed::Named(GLYPH_CACHE),
        RgbaImage {
            rgba: vec![0; (cache_width * cache_height * 4) as usize],
            width: cache_width,
            height: cache_height,
        },
    ));
    images.sort_by_key(|(name, image)| (std::cmp::Reverse(image.height), *name));
    let atlas_width = images
        .iter()
        .map(|(_, image)| image.width)
        .fold(ATLAS_WIDTH, u32::max);
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    let mut placed = Vec::new();
    for (name, image) in images {
        let (width, height) = (image.width, image.height);
        if x + width > atlas_width {
            x = 0;
            y += row;
            row = 0;
        }
        placed.push((
            name,
            image.rgba,
            IRect::new(x as i32, y as i32, (x + width) as i32, (y + height) as i32),
        ));
        x += width;
        row = row.max(height);
    }
    let atlas_height = (y + row).next_power_of_two();
    let mut pixels = vec![0u8; (atlas_width * atlas_height * 4) as usize];
    let mut regions = HashMap::new();
    let mut page_origins = Vec::new();
    for (name, source, rect) in placed {
        let Some(row) = NonZero::new(rect.width() as usize * 4) else {
            continue;
        };
        let rows = source.chunks(row.get()).take(source.len() / row);
        for (line, source_row) in rows.enumerate() {
            let start =
                ((rect.min.y as usize + line) * atlas_width as usize + rect.min.x as usize) * 4;
            if let Some(target) = pixels.get_mut(start..start + row.get()) {
                target.copy_from_slice(source_row);
            }
        }
        match name {
            Packed::Named(name) => {
                regions.insert(name, rect);
            }
            Packed::Page(source) => page_origins.push((source, rect.min)),
        }
    }
    let missing_region = regions.get(MISSING).copied().unwrap_or_default();
    regions.extend(lacking.into_iter().map(|name| (name, missing_region)));
    let missing = GuiSprite::new(missing_region, Scaling::Stretch);
    let mut sprites = [missing; GuiSpriteId::ALL.len()];
    for (id, scaling) in sprite_scalings {
        let region = regions.get(id.name());
        if let (Some(slot), Some(&region), Some(scaling)) =
            (sprites.get_mut(id as usize), region, scaling)
        {
            *slot = GuiSprite::new(region, scaling);
        }
    }
    let mut textures = [missing_region; GuiTextureId::ALL.len()];
    for id in GuiTextureId::ALL {
        if let (Some(slot), Some(&region)) = (textures.get_mut(id as usize), regions.get(id.name()))
        {
            *slot = region;
        }
    }
    let missing_glyph = regions.get(MISSING_GLYPH).copied().unwrap_or_default();
    let glyph_origin = regions
        .get(GLYPH_CACHE)
        .map_or(IVec2::ZERO, |region| region.min);
    let chat_modified = regions
        .get("icon/chat_modified")
        .copied()
        .unwrap_or_default();
    let layout = GuiAtlasLayout {
        width: atlas_width,
        height: atlas_height,
        regions,
        sprites,
        textures,
        missing,
        page_origins,
        missing_glyph,
        glyph_origin,
        chat_modified,
    };
    GuiAtlasParts {
        layout,
        atlas: srgb_image(atlas_width, atlas_height, pixels),
        glint: glint_image(glint),
    }
}

struct Loading<'a> {
    pack: &'a PackFiles,
    images: Vec<(Packed, RgbaImage)>,
    lacking: Vec<&'static str>,
}

impl Loading<'_> {
    fn read(&self, name: &str, path: &str) -> Option<RgbaImage> {
        let image = self.pack.image(path);
        image
            .inspect_err(|error| error!("GUI image minecraft:{name}: {error}"))
            .ok()
    }

    fn keep(&mut self, name: &'static str, image: Option<RgbaImage>) {
        match image {
            Some(image) => self.images.push((Packed::Named(name), image)),
            None => self.lacking.push(name),
        }
    }

    fn sprite(&mut self, name: &'static str, limit: u32) -> Option<Scaling> {
        let path = texture_path(name);
        let scaling = Scaling::read(self.pack.metadata(&path))
            .inspect_err(|error| {
                let pack = self.pack.data_pack(&path).map_or("", |pack| pack.id);
                error!(
                    "GUI image minecraft:{name}: the metadata of {path} of the pack {pack}: {error}"
                );
            })
            .ok();
        let image = scaling
            .and_then(|_| self.read(name, &path))
            .filter(|image| {
                let fits = image.width.max(image.height) <= limit;
                if !fits {
                    let (width, height) = (image.width, image.height);
                    error!("GUI image minecraft:{name}: {width}x{height} exceeds the sprite limit of {limit}x{limit}");
                }
                fits
            });
        let scaling = scaling.filter(|_| image.is_some());
        self.keep(name, image);
        scaling
    }

    fn background(&mut self, name: &'static str, path: &str, extent: UVec2) {
        let image = self.read(name, path).map_or_else(
            || RgbaImage::missing().resized(extent.x, extent.y),
            |image| {
                let extent = extent.min(UVec2::new(image.width, image.height));
                RgbaImage {
                    rgba: crop(&image.rgba, image.width, extent.x, extent.y),
                    width: extent.x,
                    height: extent.y,
                }
            },
        );
        self.keep(name, Some(image));
    }
}

pub(crate) fn crop(pixels: &[u8], stride: u32, width: u32, height: u32) -> Vec<u8> {
    let stride = stride as usize * 4;
    let width = width as usize * 4;
    (0..height as usize)
        .flat_map(|row| {
            pixels
                .get(row * stride..row * stride + width)
                .into_iter()
                .flatten()
                .copied()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inflate_zip;
    use mcrs_minecraft_font::FontOptions;
    use mcrs_minecraft_resource::ResourceLocation;
    use mcrs_minecraft_resource_set::resource_set::ResourceSet;
    use mcrs_minecraft_resource_set::vanilla_source::resource_files;
    use std::sync::LazyLock;

    const GUI_FOLDERS: [&str; 4] = [
        "minecraft/font/",
        "minecraft/textures/font/",
        "minecraft/textures/gui/",
        "minecraft/textures/misc/",
    ];

    static FONT: LazyLock<Font> = LazyLock::new(|| {
        Font::load(
            ResourceSet::corpus().unwrap().files(),
            FontOptions::default(),
            inflate_zip,
        )
        .unwrap()
        .font
    });

    static GUI_FILES: LazyLock<Vec<(String, Vec<u8>)>> = LazyLock::new(|| {
        resource_files()
            .iter()
            .filter(|(path, _)| GUI_FOLDERS.iter().any(|folder| path.starts_with(folder)))
            .cloned()
            .collect()
    });

    #[test]
    fn a_requested_sprite_wider_than_the_atlas_is_missing_and_the_core_atlas_is_kept() {
        let font = &*FONT;
        let (_, wide) = GUI_FILES
            .iter()
            .find(|(path, bytes)| {
                path.ends_with(".png")
                    && RgbaImage::decode_png(bytes).is_ok_and(|image| image.width > ATLAS_WIDTH)
            })
            .unwrap();
        let pack = ResourceSet::from_files(GUI_FILES.iter().cloned().chain([(
            "minecraft/textures/gui/sprites/oversized.png".to_owned(),
            wide.clone(),
        )]))
        .unwrap();
        let requests = |paths: &[&'static str]| {
            let mut requests = StitchRequests::default();
            requests.extend(paths.iter().map(|&path| {
                StitchRequest::sprite(ResourceLocation::new("minecraft", path).unwrap()).unwrap()
            }));
            requests
        };
        let GuiAtlasParts { layout: core, .. } =
            build_gui_atlas(pack.files(), font, &requests(&["hud/heart/full"]));
        let GuiAtlasParts { layout: atlas, .. } = build_gui_atlas(
            pack.files(),
            font,
            &requests(&["oversized", "hud/heart/full"]),
        );
        assert_eq!(atlas.find_region("oversized"), Some(atlas.region(MISSING)));
        assert!(atlas.find_region("hud/heart/full").is_some());
        assert_eq!((atlas.width, atlas.height), (core.width, core.height));
        for id in GuiSpriteId::ALL {
            assert_ne!(atlas.sprite(id), atlas.missing, "{}", id.name());
        }
    }

    #[test]
    fn every_sprite_id_is_stitched_and_a_sprite_the_pack_lacks_is_the_missing_sprite() {
        let font = &*FONT;
        let GuiAtlasParts { layout: atlas, .. } = build_gui_atlas(
            ResourceSet::corpus().unwrap().files(),
            font,
            &StitchRequests::default(),
        );
        for id in GuiSpriteId::ALL {
            assert_ne!(atlas.sprite(id), atlas.missing, "{}", id.name());
        }
        for id in GuiTextureId::ALL {
            assert!(atlas.regions.contains_key(id.name()), "{}", id.name());
        }
        let without_button = ResourceSet::from_files(
            GUI_FILES
                .iter()
                .filter(|(path, _)| !path.contains("sprites/widget/button.png"))
                .cloned(),
        )
        .unwrap();
        let GuiAtlasParts { layout: atlas, .. } =
            build_gui_atlas(without_button.files(), font, &StitchRequests::default());
        assert_eq!(atlas.sprite(GuiSpriteId::Button), atlas.missing);
        assert_ne!(atlas.sprite(GuiSpriteId::ButtonHighlighted), atlas.missing);
    }

    #[test]
    fn a_defective_gui_image_changes_only_its_own_element() {
        const HOTBAR: &str = "minecraft/textures/gui/sprites/hud/hotbar.png";
        const INVENTORY: &str = "minecraft/textures/gui/container/inventory.png";
        const GLINT_PATH: &str = "minecraft/textures/misc/enchanted_glint_item.png";
        let mut requests = StitchRequests::default();
        requests.extend(StitchRequest::background(
            ResourceLocation::new("minecraft", "textures/gui/container/inventory.png").unwrap(),
            UVec2::new(176, 166),
        ));
        let pixels = |parts: &GuiAtlasParts, region: &str| {
            let rect = parts.layout.region(region);
            let stride = parts.layout.width as usize;
            let data = parts.atlas.data.as_ref().unwrap().as_chunks::<4>().0;
            let rows = rect.min.y as usize..rect.max.y as usize;
            RgbaImage {
                rgba: rows
                    .flat_map(|y| {
                        let columns = rect.min.x as usize..rect.max.x as usize;
                        data[y * stride..][columns].as_flattened().to_vec()
                    })
                    .collect(),
                width: rect.width() as u32,
                height: rect.height() as u32,
            }
        };
        let regions = ["hud/hotbar", "container/inventory", "hud/crosshair"];
        let shown = |parts: &GuiAtlasParts| {
            (
                regions.map(|region| pixels(parts, region)),
                parts.glint.data.clone(),
                parts.glint.sampler.clone(),
            )
        };
        let build = |path: &str, file: Option<&[u8]>| {
            let kept = GUI_FILES.iter().filter(|(kept, _)| kept != path).cloned();
            let file = file.map(|bytes| (path.to_owned(), bytes.to_vec()));
            let pack = ResourceSet::from_files(kept.chain(file)).unwrap();
            build_gui_atlas(pack.files(), &FONT, &requests)
        };
        let whole = shown(&build("", None));
        let missing = RgbaImage::missing();
        for (path, file) in [
            (HOTBAR, None),
            (HOTBAR, Some(b"broken".as_slice())),
            (
                "minecraft/textures/gui/sprites/hud/hotbar.png.mcmeta",
                Some(br#"{"gui":{"scaling":[]}}"#),
            ),
            (INVENTORY, None),
            (INVENTORY, Some(b"broken")),
            (GLINT_PATH, None),
            (GLINT_PATH, Some(b"broken")),
        ] {
            let mut expected = whole.clone();
            match path {
                INVENTORY => expected.0[1] = missing.resized(176, 166),
                GLINT_PATH => {
                    expected.1 = Some(missing.rgba.clone());
                    if let ImageSampler::Descriptor(sampler) = &mut expected.2 {
                        sampler.mag_filter = ImageFilterMode::Nearest;
                        sampler.min_filter = ImageFilterMode::Nearest;
                    }
                }
                _ => expected.0[0] = missing.clone(),
            }
            assert!(shown(&build(path, file)) == expected, "{path} {file:?}");
        }
    }
}
