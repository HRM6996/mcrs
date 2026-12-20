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
    pub(crate) in_tooltip_order: bool,
}

impl EnchantmentTooltips {
    pub fn new(
        registries: &Registries,
        mut unresolved: impl FnMut(&ResourceLocationBuf, ResolveError),
    ) -> Self {
        let tags = registries.tags::<Enchantment>();
        let tags = tags.as_ref();
        let curse = tags.and_then(|tags| Some((tags, tags.id(CURSE_TAG)?)));
        let is_curse = |id| curse.is_some_and(|(tags, curse)| tags.contains(curse, id));
        let tooltip_order: Vec<Id<Enchantment>> = tags
            .and_then(|tags| Some(tags.members(tags.id(TOOLTIP_ORDER_TAG)?).collect()))
            .unwrap_or_default();
        let Some(registry) = registries.registry::<EnchantmentFile>() else {
            return Self {
                entries: Vec::new(),
                tooltip_order,
            };
        };
        let entries = registry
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
                EnchantmentEntry {
                    description: description.default_color(if is_curse(id) {
                        Color::RED
                    } else {
                        Color::GRAY
                    }),
                    max_level: u8::try_from(file.max_level).unwrap_or(u8::MAX),
                    in_tooltip_order: tooltip_order.contains(&id),
                }
            })
            .collect();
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
