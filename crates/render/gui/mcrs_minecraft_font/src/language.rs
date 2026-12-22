use core::error::Error;
use core::fmt;

use crate::font::Span;
use mcrs_minecraft_lang::{EN_US, FormatError, Language, Piece, template_pieces};
use mcrs_minecraft_resource_pack::{PackError, PackFiles};
use mcrs_minecraft_text::{Text, TextTypes};
use mcrs_minecraft_text_flatten::TextHost;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[derive(Debug, Default)]
pub struct ClientLanguage(Language);

impl ClientLanguage {
    pub fn load(pack: &PackFiles) -> Result<Self, LanguageError> {
        Language::from_json(pack.read(EN_US).map_err(LanguageError::Pack)?)
            .map(Self)
            .map_err(|error| LanguageError::Json {
                file: EN_US.to_owned(),
                reason: error.to_string(),
            })
    }

    pub fn contains(&self, key: &str) -> bool {
        self.0.contains(key)
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.0.get(key)
    }

    pub fn plain_text<I: TextTypes>(&self, text: &Text<I>) -> String {
        mcrs_minecraft_text_flatten::plain_text(self, text)
    }

    pub fn translate(&self, key: &str, color: u32, args: &[Vec<Span>]) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut literal = String::new();
        let template = self.get(key);
        let pieces = match template_pieces(template, args.len()) {
            Ok(pieces) => pieces,
            Err(FormatError) => return vec![Span::new(template.to_owned(), color)],
        };
        for piece in pieces {
            match piece {
                Piece::Literal(text) => literal.push_str(text),
                Piece::Argument(index) => {
                    if !literal.is_empty() {
                        spans.push(Span::new(std::mem::take(&mut literal), color));
                    }
                    if let Some(arg) = args.get(index) {
                        spans.extend(arg.iter().cloned());
                    }
                }
            }
        }
        if !literal.is_empty() {
            spans.push(Span::new(literal, color));
        }
        spans
    }
}

enum KeyLabel {
    Translation(&'static str),
    Literal(&'static str),
}

const DEFAULT_KEY_BINDINGS: &[(&str, KeyLabel)] = &[
    ("key.advancements", KeyLabel::Literal("L")),
    ("key.attack", KeyLabel::Translation("key.mouse.left")),
    ("key.back", KeyLabel::Literal("S")),
    ("key.chat", KeyLabel::Literal("T")),
    ("key.command", KeyLabel::Translation("key.keyboard.slash")),
    ("key.debug.clearChat", KeyLabel::Literal("D")),
    ("key.debug.copyLocation", KeyLabel::Literal("C")),
    ("key.debug.copyRecreateCommand", KeyLabel::Literal("I")),
    ("key.debug.crash", KeyLabel::Literal("C")),
    (
        "key.debug.debugOptions",
        KeyLabel::Translation("key.keyboard.f6"),
    ),
    ("key.debug.dumpDynamicTextures", KeyLabel::Literal("S")),
    ("key.debug.dumpVersion", KeyLabel::Literal("V")),
    ("key.debug.focusPause", KeyLabel::Literal("P")),
    ("key.debug.fpsCharts", KeyLabel::Literal("2")),
    ("key.debug.improvedTransparency", KeyLabel::Literal("X")),
    ("key.debug.lightmapTexture", KeyLabel::Literal("4")),
    (
        "key.debug.modifier",
        KeyLabel::Translation("key.keyboard.f3"),
    ),
    ("key.debug.networkCharts", KeyLabel::Literal("3")),
    (
        "key.debug.overlay",
        KeyLabel::Translation("key.keyboard.f3"),
    ),
    ("key.debug.profiling", KeyLabel::Literal("L")),
    ("key.debug.profilingChart", KeyLabel::Literal("1")),
    ("key.debug.reloadChunk", KeyLabel::Literal("A")),
    ("key.debug.reloadResourcePacks", KeyLabel::Literal("T")),
    ("key.debug.showAdvancedTooltips", KeyLabel::Literal("H")),
    ("key.debug.showChunkBorders", KeyLabel::Literal("G")),
    ("key.debug.showHitboxes", KeyLabel::Literal("B")),
    ("key.debug.spectate", KeyLabel::Literal("N")),
    (
        "key.debug.switchGameMode",
        KeyLabel::Translation("key.keyboard.f4"),
    ),
    ("key.drop", KeyLabel::Literal("Q")),
    ("key.forward", KeyLabel::Literal("W")),
    ("key.friends", KeyLabel::Literal("O")),
    ("key.fullscreen", KeyLabel::Translation("key.keyboard.f11")),
    ("key.hotbar.1", KeyLabel::Literal("1")),
    ("key.hotbar.2", KeyLabel::Literal("2")),
    ("key.hotbar.3", KeyLabel::Literal("3")),
    ("key.hotbar.4", KeyLabel::Literal("4")),
    ("key.hotbar.5", KeyLabel::Literal("5")),
    ("key.hotbar.6", KeyLabel::Literal("6")),
    ("key.hotbar.7", KeyLabel::Literal("7")),
    ("key.hotbar.8", KeyLabel::Literal("8")),
    ("key.hotbar.9", KeyLabel::Literal("9")),
    ("key.inventory", KeyLabel::Literal("E")),
    ("key.jump", KeyLabel::Translation("key.keyboard.space")),
    ("key.left", KeyLabel::Literal("A")),
    ("key.loadToolbarActivator", KeyLabel::Literal("X")),
    ("key.otherPlayers", KeyLabel::Literal("P")),
    ("key.pickItem", KeyLabel::Translation("key.mouse.middle")),
    ("key.playerlist", KeyLabel::Translation("key.keyboard.tab")),
    ("key.quickActions", KeyLabel::Literal("G")),
    ("key.repeatRecipeOrTrade", KeyLabel::Literal("R")),
    ("key.right", KeyLabel::Literal("D")),
    ("key.saveToolbarActivator", KeyLabel::Literal("C")),
    ("key.screenshot", KeyLabel::Translation("key.keyboard.f2")),
    (
        "key.smoothCamera",
        KeyLabel::Translation("key.keyboard.unknown"),
    ),
    (
        "key.sneak",
        KeyLabel::Translation("key.keyboard.left.shift"),
    ),
    (
        "key.spectatorHotbar",
        KeyLabel::Translation("key.mouse.middle"),
    ),
    (
        "key.spectatorOutlines",
        KeyLabel::Translation("key.keyboard.unknown"),
    ),
    (
        "key.sprint",
        KeyLabel::Translation("key.keyboard.left.control"),
    ),
    ("key.swapOffhand", KeyLabel::Literal("F")),
    ("key.toggleGui", KeyLabel::Translation("key.keyboard.f1")),
    (
        "key.togglePerspective",
        KeyLabel::Translation("key.keyboard.f5"),
    ),
    (
        "key.toggleSpectatorShaderEffects",
        KeyLabel::Translation("key.keyboard.f4"),
    ),
    ("key.use", KeyLabel::Translation("key.mouse.right")),
];

impl TextHost for ClientLanguage {
    fn translation<'a>(&'a self, key: &'a str) -> Option<&'a str> {
        self.0.translation(key)
    }

    fn keybind_label<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        let index = DEFAULT_KEY_BINDINGS
            .binary_search_by_key(&name, |&(mapping, _)| mapping)
            .ok()?;
        match DEFAULT_KEY_BINDINGS.get(index)?.1 {
            KeyLabel::Translation(key) => Some(self.0.get(key)),
            KeyLabel::Literal(label) => Some(label),
        }
    }

    fn translates_keybind_name(&self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LanguageError {
    Pack(PackError),
    Json { file: String, reason: String },
}

impl fmt::Display for LanguageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pack(error) => write!(formatter, "{error}"),
            Self::Json { file, reason } => write!(formatter, "{file}: {reason}"),
        }
    }
}

impl Error for LanguageError {}

#[cfg(test)]
impl ClientLanguage {
    pub(crate) fn from_json(bytes: &[u8]) -> Self {
        Self(Language::from_json(bytes).unwrap())
    }

    pub(crate) fn corpus() -> &'static ClientLanguage {
        use mcrs_minecraft_resource_set::resource_set::ResourceSet;

        static LANGUAGE: std::sync::LazyLock<ClientLanguage> = std::sync::LazyLock::new(|| {
            ClientLanguage::load(ResourceSet::corpus().unwrap().files()).unwrap()
        });
        &LANGUAGE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u32 = 0xFFFF_FFFF;
    const AQUA: u32 = 0xFF55_FFFF;

    mod jar {
        use super::*;

        #[test]
        fn a_placeholder_takes_the_argument_spans() {
            let key = vec![Span::new("F4", AQUA)];
            assert_eq!(
                ClientLanguage::corpus().translate("debug.gamemodes.select_next", WHITE, &[key]),
                [Span::new("F4", AQUA), Span::new(" Next", WHITE)]
            );
        }

        #[test]
        fn txt_dsp_008_keybind_text_resolves_bound_and_unbound_keys() {
            let language = ClientLanguage::corpus();
            let cases = [
                (r#"{"keybind":"key.jump"}"#, "Space"),
                (r#"{"keybind":"key.sneak"}"#, "Left Shift"),
                (r#"{"keybind":"key.attack"}"#, "Left Button"),
                (r#"{"keybind":"key.spectatorOutlines"}"#, "Not Bound"),
                (r#"{"keybind":"key.smoothCamera"}"#, "Not Bound"),
                (r#"{"keybind":"key.forward"}"#, "W"),
                (r#"{"keybind":"key.hotbar.1"}"#, "1"),
                (r#"{"keybind":"key.command"}"#, "/"),
                (r#"{"keybind":"key.keyboard.a"}"#, "key.keyboard.a"),
                (r#"{"keybind":"key.nonexistent"}"#, "key.nonexistent"),
                (r#"{"keybind":"gui.yes"}"#, "Yes"),
                (r#"{"keybind":""}"#, ""),
                (r#"{"keybind":"KEY.JUMP"}"#, "KEY.JUMP"),
                (r#"{"keybind":"%s"}"#, "%s"),
            ];
            for (json, expected) in cases {
                let text: Text = serde_json::from_str(json).expect("valid text JSON");
                assert_eq!(language.plain_text(&text), expected, "{json}");
            }
            let styled: mcrs_minecraft_item::Text<mcrs_minecraft_registries::Named> =
                serde_json::from_str(r#"{"keybind":"key.jump","color":"red","extra":["!"]}"#)
                    .expect("valid text JSON");
            let spans = crate::text::text_spans(&styled, language, WHITE);
            assert_eq!(
                spans,
                [Span::new("Space", 0xFFFF_5555), Span::new("!", 0xFFFF_5555),]
            );
        }
    }

    #[test]
    fn default_key_bindings_are_sorted_and_unique() {
        assert!(DEFAULT_KEY_BINDINGS.windows(2).all(|pair| {
            let (Some(left), Some(right)) = (pair.first(), pair.get(1)) else {
                return false;
            };
            left.0 < right.0
        }));
        let empty = ClientLanguage::from_json(br"{}");
        assert_eq!(empty.keybind_label("key.jump"), Some("key.keyboard.space"));
        assert_eq!(empty.keybind_label("key.forward"), Some("W"));
        assert_eq!(empty.keybind_label("key.missing"), None);
    }

    #[test]
    fn positional_and_escaped_placeholders() {
        let language = ClientLanguage(
            Language::from_json(br#"{"k":"%2$s then %1$s at 100%%"}"#).expect("valid JSON"),
        );
        assert_eq!(
            language.translate(
                "k",
                WHITE,
                &[vec![Span::new("a", AQUA)], vec![Span::new("b", AQUA)]]
            ),
            [
                Span::new("b", AQUA),
                Span::new(" then ", WHITE),
                Span::new("a", AQUA),
                Span::new(" at 100%", WHITE),
            ]
        );
        assert_eq!(language.get("missing.key"), "missing.key");
    }
}
