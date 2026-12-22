use bevy_app::{App, Plugin};
use mcrs_minecraft_engine_dimension::AddDimensionPlugins;
use mcrs_minecraft_engine_shared::{PersistScope, PersistedAppExt};

use crate::pending_spawn_search::{
    PENDING_SPAWN_SEARCH_KEYS, apply_pending_spawn_search, capture_pending_spawn_search,
};
use crate::respawn_plugin::RespawnPlugin;

pub struct VanillaRespawnPlugin;

impl Plugin for VanillaRespawnPlugin {
    fn build(&self, app: &mut App) {
        if let Err(err) = app.register_persisted_codec(
            PENDING_SPAWN_SEARCH_KEYS,
            PersistScope::TravelOnly,
            capture_pending_spawn_search,
            apply_pending_spawn_search,
        ) {
            tracing::error!("spawn search codec not registered: {err}");
        }
        app.add_dimension_plugin(RespawnPlugin);
    }
}
