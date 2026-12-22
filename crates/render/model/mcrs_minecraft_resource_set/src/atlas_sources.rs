use std::collections::{BTreeMap, HashMap};

use mcrs_minecraft_datapack::Pattern;
use mcrs_minecraft_resource::{ResourceLocation, ResourceLocationBuf};
use mcrs_minecraft_resource_pack::{RgbaImage, pack_path};
use serde::Deserialize;

use crate::atlas::argb;
use crate::atlas_notice::AtlasNotice;
use crate::resource_set::ResourceSet;
use crate::sprite_atlas::SpriteAtlas;
use crate::sprite_error::SpriteError;

const ITEM_ATLAS: &str = "minecraft:items";
const BLOCK_ATLAS: &str = "minecraft:blocks";

#[derive(Default)]
pub(crate) struct Atlases(Vec<Atlas>);

struct Atlas {
    id: String,
    sources: Vec<SpriteSource>,
}

enum SpriteSource {
    Directory {
        source: String,
        prefix: String,
    },
    Single {
        name: ResourceLocationBuf,
        texture: String,
    },
    Paletted(HashMap<ResourceLocationBuf, Permutation>),
    Filter(Box<Pattern>),
}

struct Permutation {
    texture: String,
    mapping: PaletteMapping,
}

pub(crate) enum Origin<'a> {
    Texture(String),
    Permuted {
        texture: &'a str,
        mapping: &'a PaletteMapping,
    },
}

pub(crate) enum Listing<'a> {
    Listed {
        atlas: SpriteAtlas,
        origin: Origin<'a>,
    },
    Removed,
    Unlisted,
}

impl Atlases {
    pub(crate) fn load(
        pack: &ResourceSet,
        notices: &mut Vec<AtlasNotice>,
    ) -> Result<Self, SpriteError> {
        let files = pack.files();
        let mut atlases = Vec::new();
        for (id, stack) in files.stacks("atlases", "json") {
            let mut sources = Vec::new();
            for file in stack {
                let pack_id = files.pack_id(file);
                let definition: Definition = match serde_json::from_slice(&file.bytes) {
                    Ok(definition) => definition,
                    Err(error) => {
                        notices.push(AtlasNotice::IgnoredFile {
                            atlas: id.clone(),
                            pack: pack_id.to_owned(),
                            reason: error.to_string(),
                        });
                        continue;
                    }
                };
                for source in definition.sources {
                    match SpriteSource::load(source, pack) {
                        Ok(source) => sources.push(source),
                        Err(error) if file.is_base() => return Err(error),
                        Err(error) => notices.push(AtlasNotice::IgnoredSource {
                            atlas: id.clone(),
                            pack: pack_id.to_owned(),
                            error,
                        }),
                    }
                }
            }
            atlases.push(Atlas { id, sources });
        }
        atlases.sort_by_key(|atlas| match atlas.id.as_str() {
            ITEM_ATLAS => 0,
            BLOCK_ATLAS => 1,
            _ => 2,
        });
        Ok(Self(atlases))
    }

    pub(crate) fn find(
        &self,
        pack: &ResourceSet,
        name: ResourceLocation<'_>,
    ) -> Result<Listing<'_>, SpriteError> {
        let mut found = Listing::Unlisted;
        for atlas in &self.0 {
            match atlas.find(pack, name)? {
                listed @ Listing::Listed { .. } => return Ok(listed),
                Listing::Removed => found = Listing::Removed,
                Listing::Unlisted => {}
            }
        }
        Ok(found)
    }
}

impl Atlas {
    fn find(
        &self,
        pack: &ResourceSet,
        name: ResourceLocation<'_>,
    ) -> Result<Listing<'_>, SpriteError> {
        let mut removed = false;
        for source in self.sources.iter().rev() {
            if let SpriteSource::Filter(pattern) = source {
                removed = removed || pattern.matches(name.namespace(), name.path())?;
            } else if let Some(origin) = source.origin(pack, name) {
                return Ok(if removed {
                    Listing::Removed
                } else {
                    Listing::Listed {
                        atlas: match self.id.as_str() {
                            ITEM_ATLAS => SpriteAtlas::Item,
                            _ => SpriteAtlas::Block,
                        },
                        origin,
                    }
                });
            }
        }
        Ok(Listing::Unlisted)
    }
}

impl SpriteSource {
    fn load(source: RawSource, pack: &ResourceSet) -> Result<Self, SpriteError> {
        Ok(match source {
            RawSource::Directory { source, prefix } => Self::Directory { source, prefix },
            RawSource::Single { resource, sprite } => Self::Single {
                texture: texture_path(&resource),
                name: sprite.unwrap_or(resource),
            },
            RawSource::Filter { pattern } => Self::Filter(Box::new(pattern)),
            RawSource::PalettedPermutations {
                textures,
                palette_key,
                permutations,
                separator,
            } => {
                let base = Palette::load(pack, &palette_key)?;
                let mut sprites = HashMap::new();
                for (suffix, palette) in permutations {
                    let mapping = PaletteMapping::create(&base, &Palette::load(pack, &palette)?)?;
                    for texture in &textures {
                        sprites.insert(
                            ResourceLocationBuf::read(&format!("{texture}{separator}{suffix}"))?,
                            Permutation {
                                texture: texture_path(texture),
                                mapping: mapping.clone(),
                            },
                        );
                    }
                }
                Self::Paletted(sprites)
            }
        })
    }

    fn origin(&self, pack: &ResourceSet, name: ResourceLocation<'_>) -> Option<Origin<'_>> {
        match self {
            Self::Directory { source, prefix } => {
                let rest = name.path().strip_prefix(prefix.as_str())?;
                let texture = format!("{}/textures/{source}/{rest}.png", name.namespace());
                pack.get(&texture)?;
                Some(Origin::Texture(texture))
            }
            Self::Single {
                name: added,
                texture,
            } => (*added == name && pack.get(texture).is_some())
                .then(|| Origin::Texture(texture.clone())),
            Self::Paletted(sprites) => {
                let Permutation { texture, mapping } = sprites.get(&name.to_buf())?;
                pack.get(texture)?;
                Some(Origin::Permuted { texture, mapping })
            }
            Self::Filter(_) => None,
        }
    }
}

fn texture_path(id: &ResourceLocationBuf) -> String {
    pack_path(id.as_location(), "textures", "png")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    sources: Vec<RawSource>,
}

#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum RawSource {
    #[serde(
        rename = "minecraft:paletted_permutations",
        alias = "paletted_permutations"
    )]
    PalettedPermutations {
        textures: Vec<ResourceLocationBuf>,
        palette_key: ResourceLocationBuf,
        permutations: BTreeMap<String, ResourceLocationBuf>,
        #[serde(default = "underscore")]
        separator: String,
    },
    #[serde(rename = "minecraft:directory", alias = "directory")]
    Directory { source: String, prefix: String },
    #[serde(rename = "minecraft:single", alias = "single")]
    Single {
        resource: ResourceLocationBuf,
        sprite: Option<ResourceLocationBuf>,
    },
    #[serde(rename = "minecraft:filter", alias = "filter")]
    Filter { pattern: Pattern },
}

fn underscore() -> String {
    "_".to_string()
}

struct Palette(Vec<u32>);

impl Palette {
    fn load(pack: &ResourceSet, id: &ResourceLocationBuf) -> Result<Self, SpriteError> {
        let path = pack_path(id.as_location(), "textures/palettes", "png");
        let image = RgbaImage::decode_png(pack.read(&path)?)
            .map_err(|error| SpriteError::Decode { path, error })?;
        Ok(Self(
            image.rgba.as_chunks::<4>().0.iter().map(argb).collect(),
        ))
    }
}

#[derive(Clone)]
pub(crate) struct PaletteMapping(HashMap<u32, u32>);

impl PaletteMapping {
    fn create(base: &Palette, target: &Palette) -> Result<Self, SpriteError> {
        if base.0.len() != target.0.len() {
            return Err(SpriteError::PaletteSize {
                base: base.0.len(),
                target: target.0.len(),
            });
        }
        Ok(Self(
            base.0
                .iter()
                .zip(&target.0)
                .filter(|(key, _)| **key >> 24 != 0)
                .map(|(key, value)| (key | 0xFF00_0000, *value))
                .collect(),
        ))
    }

    pub(crate) fn apply(&self, pixel: u32) -> u32 {
        let alpha = pixel >> 24;
        if alpha == 0 {
            return pixel;
        }
        let opaque = pixel | 0xFF00_0000;
        let target = *self.0.get(&opaque).unwrap_or(&opaque);
        let target_alpha = target >> 24;
        (alpha * target_alpha / 255) << 24 | (target & 0x00FF_FFFF)
    }
}

#[cfg(test)]
pub(crate) fn permutation_count(pack: &ResourceSet) -> usize {
    let atlases = Atlases::load(pack, &mut Vec::new()).unwrap().0;
    let sources = atlases.iter().flat_map(|atlas| &atlas.sources);
    sources
        .map(|source| match source {
            SpriteSource::Paletted(sprites) => sprites.len(),
            SpriteSource::Directory { .. }
            | SpriteSource::Single { .. }
            | SpriteSource::Filter(_) => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use mcrs_minecraft_resource_pack::{PackContents, PackError, PackFiles, StackedFiles};

    use super::*;

    const DEFINITION: &str = "minecraft/atlases/blocks.json";
    const DIRECTORY: &str = r#"{"type":"directory","source":"block","prefix":"block/"}"#;
    const PALETTED: &str = r#"{"type":"paletted_permutations","textures":["block/a"],"palette_key":"no","permutations":{"x":"no"}}"#;

    fn stacked(definitions: &[&str]) -> ResourceSet {
        let mut packs = definitions.iter().enumerate().map(|(index, sources)| {
            let mut files = vec![(format!("assets/{DEFINITION}"), sources.as_bytes().to_vec())];
            if index == 0 {
                files.extend(["a", "ab", "b"].map(|name| {
                    (
                        format!("assets/minecraft/textures/block/{name}.png"),
                        Vec::new(),
                    )
                }));
            }
            PackContents {
                id: format!("pack{index}"),
                files,
            }
        });
        let base = packs.next().unwrap().files;
        let StackedFiles { files, diagnostics } = PackFiles::from_packs(base, packs.collect());
        assert_eq!(diagnostics, []);
        ResourceSet::stacked(files)
    }

    fn definition(sources: &[&str]) -> String {
        format!(r#"{{"sources":[{}]}}"#, sources.join(","))
    }

    #[test]
    fn the_definitions_of_several_packs_join_from_the_lowest_pack() {
        let single = |resource: &str, sprite: &str| {
            format!(
                r#"{{"type":"single","resource":"block/{resource}","sprite":"block/{sprite}"}}"#
            )
        };
        let filter = |pattern: &str| format!(r#"{{"type":"filter","pattern":{{{pattern}}}}}"#);
        let base = definition(&[DIRECTORY]);
        let malformed = ["", "[]", r#"{"sources":[{"type":"no"}]}"#]
            .map(str::to_owned)
            .into_iter()
            .chain([
                definition(&[&single("a", "b"), r#"{"type":"no"}"#]),
                definition(&[&filter(""), &filter(r#""path":"(""#)]),
                format!("{},", definition(&[&single("a", "b")])),
            ])
            .map(|broken| {
                (
                    vec![base.clone(), broken, definition(&[])],
                    ["a", "ab", "b"],
                )
            });
        let cases = [
            (
                vec![base.clone(), definition(&[&single("b", "a")])],
                ["b", "ab", "b"],
            ),
            (
                vec![definition(&[&single("b", "a"), DIRECTORY])],
                ["a", "ab", "b"],
            ),
            (
                vec![base.clone(), definition(&[&single("no", "a")])],
                ["a", "ab", "b"],
            ),
            (
                vec![base.clone(), definition(&[&filter(r#""path":"k/a""#)])],
                ["removed", "removed", "b"],
            ),
            (
                vec![
                    base.clone(),
                    definition(&[&filter(r#""path":"a""#), &single("a", "a")]),
                ],
                ["a", "removed", "b"],
            ),
            (
                vec![definition(&[&filter(""), DIRECTORY])],
                ["a", "ab", "b"],
            ),
            (
                vec![
                    base.clone(),
                    definition(&[&filter(r#""namespace":"foo","path":"a""#)]),
                    definition(&[&filter(r#""path":"textures/block/a""#)]),
                ],
                ["a", "ab", "b"],
            ),
        ];
        let broken = malformed.map(|case| (case, 1));
        for ((definitions, expected), ignored) in
            cases.into_iter().map(|case| (case, 0)).chain(broken)
        {
            let texts: Vec<&str> = definitions.iter().map(String::as_str).collect();
            let pack = stacked(&texts);
            let mut notices = Vec::new();
            let atlases = Atlases::load(&pack, &mut notices).unwrap();
            assert_eq!(notices.len(), ignored, "{definitions:?}: {notices:?}");
            assert!(
                notices.iter().all(|notice| matches!(
                    notice,
                    AtlasNotice::IgnoredFile { atlas, pack, .. }
                        if atlas == BLOCK_ATLAS && pack == "pack1"
                )),
                "{definitions:?}: {notices:?}"
            );
            let found = ["block/a", "block/ab", "block/b"].map(|name| {
                match atlases
                    .find(&pack, ResourceLocation::read(name).unwrap())
                    .unwrap()
                {
                    Listing::Listed {
                        origin: Origin::Texture(texture),
                        ..
                    } => texture,
                    Listing::Listed { .. } => "permuted".to_owned(),
                    Listing::Removed => "removed".to_owned(),
                    Listing::Unlisted => "unlisted".to_owned(),
                }
            });
            let expected = expected.map(|name| match name {
                "removed" => name.to_owned(),
                name => format!("minecraft/textures/block/{name}.png"),
            });
            assert_eq!(found, expected, "{definitions:?}");
        }
    }

    #[test]
    fn a_source_without_its_palette_is_ignored_above_the_base_pack() {
        let error = SpriteError::Pack(PackError::Missing {
            path: "minecraft/textures/palettes/no.png".to_owned(),
        });
        let paletted = definition(&[PALETTED, DIRECTORY]);
        let mut notices = Vec::new();
        let atlases =
            Atlases::load(&stacked(&[&definition(&[]), &paletted]), &mut notices).unwrap();
        assert_eq!(atlases.0[0].sources.len(), 1);
        assert_eq!(
            notices,
            [AtlasNotice::IgnoredSource {
                atlas: BLOCK_ATLAS.to_owned(),
                pack: "pack1".to_owned(),
                error: error.clone(),
            }]
        );
        assert_eq!(
            Atlases::load(&stacked(&[&paletted]), &mut Vec::new()).err(),
            Some(error)
        );
    }

    #[test]
    fn a_palette_mapping_scales_alpha_and_leaves_unknown_colours_alone() {
        let mapping = PaletteMapping::create(
            &Palette(vec![0xFF11_2233, 0x0000_0000]),
            &Palette(vec![0x8044_5566, 0xFF00_0000]),
        )
        .unwrap();
        assert_eq!(mapping.apply(0xFF11_2233), 0x8044_5566);
        assert_eq!(mapping.apply(0x8011_2233), 0x4044_5566);
        assert_eq!(mapping.apply(0x00AA_BBCC), 0x00AA_BBCC);
        assert_eq!(mapping.apply(0xFFAA_BBCC), 0xFFAA_BBCC);
        assert!(PaletteMapping::create(&Palette(vec![1]), &Palette(vec![1, 2])).is_err());
    }
}
