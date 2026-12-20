use alloc::vec::Vec;
use bevy_app::App;
use bevy_app::Plugin;
use bevy_ecs::resource::Resource;
use mcrs_minecraft_enchantment::Enchantments;
use mcrs_minecraft_enchantment::file::EnchantmentFile;
use mcrs_minecraft_enchantment_key::enchantment_effect_component_type_keys::EnchantmentEffectComponentType;
use mcrs_minecraft_engine_registry_derived::RegistriesDerivedPlugin;
use mcrs_minecraft_nbt::nbt_tag::NbtTag;
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_resource::ResourceLocation;

#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct EnchantmentEffects {
    by_enchantment: Vec<Vec<EnchantmentEffectComponentType>>,
}

impl EnchantmentEffects {
    const NONE: Self = Self {
        by_enchantment: Vec::new(),
    };

    fn of(registries: &Registries) -> Self {
        let Some(registry) = registries.registry::<EnchantmentFile>() else {
            return Self::NONE;
        };
        Self {
            by_enchantment: registry.values().iter().map(effects_of).collect(),
        }
    }

    #[must_use]
    pub fn any_has(
        &self,
        enchantments: &Enchantments<'_>,
        effect: EnchantmentEffectComponentType,
    ) -> bool {
        enchantments.iter().any(|entry| {
            self.by_enchantment
                .get(entry.enchantment.index())
                .is_some_and(|effects| effects.contains(&effect))
        })
    }
}

fn effects_of(file: &EnchantmentFile) -> Vec<EnchantmentEffectComponentType> {
    let Some(effects) = file.effects.as_ref().and_then(NbtTag::extract_compound) else {
        return Vec::new();
    };
    effects
        .child_tags
        .iter()
        .filter_map(|(key, _)| {
            ResourceLocation::read(key)
                .ok()
                .and_then(EnchantmentEffectComponentType::get)
        })
        .collect()
}

impl Default for EnchantmentEffects {
    fn default() -> Self {
        Self::NONE
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnchantmentEffectsPlugin;

impl Plugin for EnchantmentEffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RegistriesDerivedPlugin::new(EnchantmentEffects::of));
    }
}
