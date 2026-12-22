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
    IgnoredSource {
        atlas: String,
        pack: String,
        error: SpriteError,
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
            AtlasNotice::IgnoredSource { atlas, pack, error } => write!(
                f,
                "a source of the atlas {atlas} of the pack {pack} is ignored: {error}"
            ),
        }
    }
}
