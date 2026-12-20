use bevy::prelude::*;
use mcrs_minecraft_item_tooltip::EnchantmentTooltips;
use mcrs_minecraft_registries::{CurrentRegistries, Registries};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemTooltipPlugin;

impl Plugin for ItemTooltipPlugin {
    fn build(&self, app: &mut App) {
        let tooltips = app
            .world()
            .get_resource::<CurrentRegistries>()
            .map(|registries| enchantment_tooltips(registries))
            .unwrap_or_default();
        app.insert_resource(tooltips)
            .add_observer(derive_enchantment_tooltips)
            .add_observer(forget_enchantment_tooltips);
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

fn derive_enchantment_tooltips(
    _: On<Insert<CurrentRegistries>>,
    registries: Res<CurrentRegistries>,
    mut tooltips: ResMut<EnchantmentTooltips>,
) {
    tooltips.set_if_neq(enchantment_tooltips(&registries));
}

fn forget_enchantment_tooltips(
    _: On<Remove<CurrentRegistries>>,
    mut tooltips: ResMut<EnchantmentTooltips>,
) {
    tooltips.set_if_neq(EnchantmentTooltips::default());
}
