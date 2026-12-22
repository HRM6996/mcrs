use core::fmt;

use crate::definition_error::DefinitionError;
use crate::font_error::FontError;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FontNotice {
    IgnoredFile {
        file: String,
        pack: String,
        reason: DefinitionError,
    },
    DefectiveDefinition {
        font: String,
        pack: String,
        error: FontError,
    },
    LostProvider {
        font: String,
        pack: String,
        data_pack: String,
        error: FontError,
    },
    HiddenReference {
        font: String,
        pack: String,
        error: FontError,
    },
    UnsupportedProvider {
        file: String,
        pack: String,
    },
}

impl fmt::Display for FontNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IgnoredFile { file, pack, reason } => {
                write!(formatter, "{file} of the pack {pack} is ignored: {reason}")
            }
            Self::DefectiveDefinition { font, pack, error } => write!(
                formatter,
                "the definition of the font {font} in the pack {pack} is ignored: {error}"
            ),
            Self::LostProvider {
                font,
                pack,
                data_pack,
                error,
            } => write!(
                formatter,
                "the definition of the font {font} in the pack {pack} loses a provider to the pack {data_pack}: {error}"
            ),
            Self::HiddenReference { font, pack, error } => write!(
                formatter,
                "the definition of the font {font} in the pack {pack} loses a reference that a filter hides: {error}"
            ),
            Self::UnsupportedProvider { file, pack } => write!(
                formatter,
                "{file} of the pack {pack}: a ttf provider is not supported and draws no glyph"
            ),
        }
    }
}
