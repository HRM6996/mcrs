use crate::apply_attribute_edit::apply_attribute_edit;
use crate::attribute_changed::AttributeChanged;
use crate::attributes::Attributes;
use bevy_app::App;
use bevy_app::Plugin;
use mcrs_minecraft_attribute_key::AttributeBases;
use mcrs_minecraft_engine_entity::Player;
use mcrs_minecraft_entity_attribute::AttributeInstances;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;

#[derive(Clone, Copy, Debug, Default)]
pub struct MobAttributesPlugin;

impl Plugin for MobAttributesPlugin {
    fn build(&self, app: &mut App) {
        if let Err(error) =
            app.try_register_required_components_with::<Player, Attributes>(player_attributes)
        {
            tracing::error!("a player does not require its attributes: {error}");
        }
        if !app.is_plugin_added::<AttributeEditPlugin>() {
            app.add_plugins(AttributeEditPlugin);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AttributeEditPlugin;

impl Plugin for AttributeEditPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<AttributeChanged>();
        app.add_observer(apply_attribute_edit);
    }
}

fn player_attributes() -> Attributes {
    Attributes::new(AttributeInstances::new(PLAYER_BASES))
}

pub(crate) const PLAYER_BASES: AttributeBases =
    match mcrs_minecraft_entity::attribute_bases(EntityType::Player) {
        Some(bases) => bases,
        None => AttributeBases::new(&[], &[]),
    };

const _: () = assert!(
    mcrs_minecraft_entity::attribute_bases(EntityType::Player).is_some(),
    "a player is a living entity and has bases"
);
