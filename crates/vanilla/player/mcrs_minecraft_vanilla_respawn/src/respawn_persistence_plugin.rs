use bevy_app::{App, Plugin};
use mcrs_minecraft_engine_shared::{PersistScope, PersistedAppExt};

use crate::pending_spawn_search::{
    PENDING_SPAWN_SEARCH_KEYS, apply_pending_spawn_search, capture_pending_spawn_search,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RespawnPersistencePlugin;

impl Plugin for RespawnPersistencePlugin {
    fn build(&self, app: &mut App) {
        app.register_persisted_codec(
            PENDING_SPAWN_SEARCH_KEYS,
            PersistScope::TravelOnly,
            capture_pending_spawn_search,
            apply_pending_spawn_search,
        );
    }
}
