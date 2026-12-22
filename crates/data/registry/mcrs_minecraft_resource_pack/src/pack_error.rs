use std::error::Error;
use std::fmt;

use crate::png_error::PngError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    Duplicate {
        path: String,
    },
    Missing {
        path: String,
    },
    Image {
        path: String,
        pack: String,
        error: PngError,
    },
    ImageTooLarge {
        path: String,
        pack: String,
        size: (u32, u32),
        limit: u32,
    },
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Duplicate { path } => {
                write!(
                    f,
                    "{path}: a pack layer supplies a file the client pack holds"
                )
            }
            PackError::Missing { path } => write!(f, "the resource pack has no {path}"),
            PackError::Image { path, pack, error } => {
                write!(f, "cannot decode {path} of the pack {pack}: {error}")
            }
            PackError::ImageTooLarge {
                path,
                pack,
                size: (width, height),
                limit,
            } => write!(
                f,
                "{path} of the pack {pack} is {width}x{height}, and the limit is {limit}"
            ),
        }
    }
}

impl Error for PackError {}
