use core::error::Error;
use core::fmt;

use mcrs_minecraft_resource::InvalidResourceLocation;
use mcrs_minecraft_resource_pack::PackError;

use crate::unihex_error::UnihexError;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FontError {
    Pack(PackError),
    Grid {
        texture: String,
    },
    Unihex {
        archive: String,
        error: UnihexError,
    },
    SelfReference {
        id: String,
    },
    Definition {
        font: String,
        pack: String,
        error: Box<FontError>,
    },
    InvalidId(InvalidResourceLocation),
}

impl fmt::Display for FontError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pack(error) => write!(formatter, "{error}"),
            Self::Grid { texture } => {
                write!(formatter, "{texture}: the texture is smaller than its grid")
            }
            Self::Unihex { archive, error } => write!(formatter, "{archive}: {error}"),
            Self::SelfReference { id } => write!(formatter, "the font {id} references itself"),
            Self::Definition { font, pack, error } => write!(
                formatter,
                "the definition of the font {font} in the pack {pack}: {error}"
            ),
            Self::InvalidId(error) => {
                write!(
                    formatter,
                    "{:?} is not an id: {}",
                    error.input, error.reason
                )
            }
        }
    }
}

impl Error for FontError {}

impl From<PackError> for FontError {
    fn from(error: PackError) -> Self {
        Self::Pack(error)
    }
}
