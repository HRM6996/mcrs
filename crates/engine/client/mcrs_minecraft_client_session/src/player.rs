use bevy::prelude::*;
use mcrs_minecraft_protocol_clientbound::KeptPlayerData;

#[derive(Component)]
#[require(mcrs_minecraft_engine_entity::Player)]
pub struct LocalPlayer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerSpawn {
    Login,
    Respawn(KeptPlayerData),
}

impl PlayerSpawn {
    #[must_use]
    pub fn kept(self) -> KeptPlayerData {
        match self {
            Self::Login => KeptPlayerData::new(),
            Self::Respawn(kept) => kept,
        }
    }
}

#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct LocalPlayerSpawned {
    pub entity: Entity,
    pub spawn: PlayerSpawn,
}

pub fn look_direction(yaw: f32, pitch: f32) -> Vec3 {
    let (pitch, yaw) = (pitch.to_radians(), -yaw.to_radians());
    Vec3::new(
        yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}
