use bevy::prelude::*;
use mcrs_minecraft_engine_registry_derived::RegistriesDerivedPlugin;
use mcrs_minecraft_item_tooltip::EnchantmentTooltips;
use mcrs_minecraft_registries::Registries;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemTooltipPlugin;

impl Plugin for ItemTooltipPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RegistriesDerivedPlugin::new(enchantment_tooltips));
    }
}

fn enchantment_tooltips(registries: &Registries) -> EnchantmentTooltips {
    EnchantmentTooltips::new(registries, |enchantment, error| {
        warn!(
            %error,
            %enchantment,
            "enchantment description failed to resolve; using its id"
        );
    })
}
