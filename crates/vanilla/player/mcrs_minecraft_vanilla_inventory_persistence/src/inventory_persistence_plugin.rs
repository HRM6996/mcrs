use bevy_app::{App, Plugin};
use mcrs_minecraft_engine_dimension::AddDimensionPlugins;
use mcrs_minecraft_engine_shared::{PersistScope, PersistedAppExt};
use mcrs_minecraft_inventory_file::FILE_KEYS;

use crate::inventory_departure_plugin::InventoryDeparturePlugin;
use crate::item_file_codec::register_ender_items;
use crate::player_file_codec::{apply_player_file, capture_player_file};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventoryPersistencePlugin;

impl Plugin for InventoryPersistencePlugin {
    fn build(&self, app: &mut App) {
        register_ender_items(app);
        app.register_persisted_codec(
            &FILE_KEYS,
            PersistScope::Persisted,
            capture_player_file,
            apply_player_file,
        )
        .add_dimension_plugin(InventoryDeparturePlugin);
    }
}
