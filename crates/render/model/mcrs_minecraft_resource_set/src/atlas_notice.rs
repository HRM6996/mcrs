use std::fmt;

use mcrs_minecraft_datapack::PatternError;

use crate::sprite_atlas::MISSING_SPRITE;
use crate::sprite_error::SpriteError;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AtlasNotice {
    IgnoredFile {
        atlas: String,
        pack: String,
        reason: String,
    },
    BrokenPalette {
        atlas: String,
        pack: String,
        error: SpriteError,
    },
    AbsentTexture {
        atlas: String,
        pack: String,
        path: String,
    },
    ReservedName {
        atlas: String,
        pack: String,
    },
    FilterNotEvaluated {
        atlas: String,
        pack: String,
        error: PatternError,
    },
    AbsentFrames {
        sprite: String,
        frames: Vec<u32>,
    },
}

impl fmt::Display for AtlasNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AtlasNotice::IgnoredFile {
                atlas,
                pack,
                reason,
            } => write!(
                f,
                "the atlas {atlas} of the pack {pack} is ignored: {reason}"
            ),
            AtlasNotice::BrokenPalette { atlas, pack, error } => write!(
                f,
                "a palette of the atlas {atlas} of the pack {pack} gives the missing texture: {error}"
            ),
            AtlasNotice::AbsentTexture { atlas, pack, path } => write!(
                f,
                "a source of the atlas {atlas} of the pack {pack} names {path}, which no pack holds"
            ),
            AtlasNotice::ReservedName { atlas, pack } => write!(
                f,
                "a source of the atlas {atlas} of the pack {pack} adds {MISSING_SPRITE}, which stays the missing texture"
            ),
            AtlasNotice::FilterNotEvaluated { atlas, pack, error } => write!(
                f,
                "a filter of the atlas {atlas} of the pack {pack} keeps the sprites that it cannot test: {error}"
            ),
            AtlasNotice::AbsentFrames { sprite, frames } => write!(
                f,
                "the animation of {sprite} skips the frames {frames:?}, which its image does not have"
            ),
        }
    }
}
