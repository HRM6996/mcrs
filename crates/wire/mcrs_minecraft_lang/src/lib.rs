mod deprecated_language;
mod language;
mod template;

pub use deprecated_language::DeprecatedKeys;
pub use language::{EN_US, Language};
pub use template::{FormatError, Piece, template_pieces};
