use crate::color::NamedColor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatCode {
    Color(NamedColor),
    Obfuscated,
    Bold,
    Strikethrough,
    Underlined,
    Italic,
    Reset,
}

impl FormatCode {
    pub fn from_char(code: char) -> Option<Self> {
        if let Some(color) = NamedColor::from_hex_digit(code) {
            return Some(Self::Color(color));
        }
        match code.to_ascii_lowercase() {
            'k' => Some(Self::Obfuscated),
            'l' => Some(Self::Bold),
            'm' => Some(Self::Strikethrough),
            'n' => Some(Self::Underlined),
            'o' => Some(Self::Italic),
            'r' => Some(Self::Reset),
            _ => None,
        }
    }
}
