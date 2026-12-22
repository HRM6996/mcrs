pub const MISSING_SPRITE: &str = "minecraft:missingno";

pub(crate) const ARRAY_LAYERS: usize = 2048;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SpriteAtlas {
    Block,
    Item,
}
