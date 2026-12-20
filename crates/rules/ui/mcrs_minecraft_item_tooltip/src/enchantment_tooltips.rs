use alloc::string::ToString;
use alloc::vec::Vec;

use mcrs_minecraft_enchantment::file::EnchantmentFile;
use mcrs_minecraft_enchantment_key::registry_keys::Enchantment;
use mcrs_minecraft_item::ItemHoverMap;
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_resource::{ResourceLocationBuf, TagKey, rl};
use mcrs_minecraft_resource_id::{Id, Resolve, ResolveError};
use mcrs_minecraft_text::{Color, IntoText, Text};

const CURSE_TAG: TagKey<'static, Enchantment> = TagKey::new(rl!("minecraft:curse"));
const TOOLTIP_ORDER_TAG: TagKey<'static, Enchantment> = TagKey::new(rl!("minecraft:tooltip_order"));

pub(crate) static NO_ENCHANTMENTS: EnchantmentTooltips = EnchantmentTooltips {
    entries: Vec::new(),
    tooltip_order: Vec::new(),
};

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct EnchantmentTooltips {
    entries: Vec<EnchantmentEntry>,
    tooltip_order: Vec<Id<Enchantment>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EnchantmentEntry {
    pub(crate) description: Text,
    pub(crate) max_level: u8,
}

impl EnchantmentTooltips {
    pub fn new(
        registries: &Registries,
        mut unresolved: impl FnMut(&ResourceLocationBuf, ResolveError),
    ) -> Self {
        let tags = registries.tags::<Enchantment>();
        let tags = tags.as_ref();
        let curse = tags.and_then(|tags| Some((tags, tags.id(CURSE_TAG)?)));
        let tooltip_order = tags
            .and_then(|tags| {
                tags.id(TOOLTIP_ORDER_TAG)
                    .map(|tag| tags.members(tag).collect())
            })
            .unwrap_or_default();
        let entries = registries
            .registry::<EnchantmentFile>()
            .map(|registry| {
                registry
                    .iter()
                    .map(|(id, name, file)| {
                        let description = file
                            .description
                            .name(registries)
                            .and_then(|text| text.map(&ItemHoverMap))
                            .unwrap_or_else(|error| {
                                unresolved(name, error);
                                Text::text(name.to_string())
                            });
                        let color = match curse {
                            Some((tags, curse)) if tags.contains(curse, id) => Color::RED,
                            _ => Color::GRAY,
                        };
                        EnchantmentEntry {
                            description: description.default_color(color),
                            max_level: u8::try_from(file.max_level).unwrap_or(u8::MAX),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            entries,
            tooltip_order,
        }
    }

    pub(crate) fn entry(&self, enchantment: Id<Enchantment>) -> Option<&EnchantmentEntry> {
        self.entries.get(enchantment.index())
    }

    pub(crate) fn tooltip_order(&self) -> &[Id<Enchantment>] {
        &self.tooltip_order
    }
}
