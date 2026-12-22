mod deprecated_keys;
mod language;
mod template;

pub use deprecated_keys::DeprecatedKeys;
pub use language::{EN_US, Language};
pub use template::{FormatError, Piece, template_pieces};
