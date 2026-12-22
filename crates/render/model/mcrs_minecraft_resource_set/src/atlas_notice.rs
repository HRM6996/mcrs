use std::fmt;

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
        }
    }
}
