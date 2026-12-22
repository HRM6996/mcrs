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
    UnreadableProvider {
        file: String,
        pack: String,
        error: FontError,
    },
    UnknownProvider {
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
            Self::UnreadableProvider { file, pack, error } => {
                write!(formatter, "{file} of the pack {pack} is ignored: {error}")
            }
            Self::UnknownProvider { file, pack } => write!(
                formatter,
                "{file} of the pack {pack}: a provider of a kind this client does not read is skipped"
            ),
        }
    }
}
