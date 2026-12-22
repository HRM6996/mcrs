use bevy::prelude::*;

use crate::{clock_sync, server_ticking, weather_sync};

pub struct WorldTimePlugin;

impl Plugin for WorldTimePlugin {
    fn build(&self, app: &mut App) {
        server_ticking::add_systems(app);
        clock_sync::add_systems(app);
        weather_sync::add_systems(app);
    }
}
