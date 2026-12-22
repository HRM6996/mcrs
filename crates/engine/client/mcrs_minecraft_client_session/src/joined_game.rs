use bevy::prelude::*;
use mcrs_minecraft_client_connection::{ConnectionEnd, close_connection_later};
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_dimension_key::registry_keys::{Dimension, DimensionType};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol::Packet;
use mcrs_minecraft_protocol_clientbound::clientbound::{ClientboundLogin, ClientboundRespawn};
use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
use mcrs_minecraft_registries::{CurrentRegistries, Namer};
use mcrs_minecraft_resource::ResourceKeyBuf;
use mcrs_minecraft_resource_id::Id;

#[derive(Component, Clone, Debug)]
pub struct JoinedGame {
    pub player_id: i32,
    pub dimensions: Vec<ResourceKeyBuf<Dimension>>,
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct CurrentDimension {
    pub key: ResourceKeyBuf<Dimension>,
    pub dimension_type: Id<DimensionType>,
    pub is_flat: bool,
}

#[derive(Component, Clone, Debug)]
pub struct JoinSettings {
    pub hardcore: bool,
    pub show_death_screen: bool,
    pub spawn: PlayerSpawnInfo,
}

impl CurrentDimension {
    pub(crate) fn of(spawn: &PlayerSpawnInfo) -> Self {
        CurrentDimension {
            key: spawn.dimension.clone(),
            dimension_type: spawn.dimension_type_id,
            is_flat: spawn.is_flat,
        }
    }
}

pub struct JoinedGamePlugin;

impl Plugin for JoinedGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_login).add_observer(on_respawn);
    }
}

fn in_session(
    registries: Option<&CurrentRegistries>,
    spawn: &PlayerSpawnInfo,
) -> anyhow::Result<()> {
    let id = spawn.dimension_type_id;
    anyhow::ensure!(
        registries.is_some_and(|registries| Namer::name(&**registries, id).is_some()),
        "dimension type {} is not an entry of the session registries",
        id.number()
    );
    Ok(())
}

fn refuse(mut commands: Commands, connection: Entity, packet: &'static str, error: &anyhow::Error) {
    close_connection_later(
        commands.reborrow(),
        connection,
        ConnectionEnd::PacketError {
            packet,
            cause: format!("{error:#}"),
        },
    );
}

fn on_login(
    event: On<Received<ClientboundLogin>>,
    registries: Option<Res<CurrentRegistries>>,
    mut commands: Commands,
) {
    let Some(login) = event.packet() else {
        return;
    };
    match in_session(registries.as_deref(), &login.player_spawn_info) {
        Ok(()) => {
            commands.entity(event.entity).insert((
                JoinedGame {
                    player_id: login.player_id,
                    dimensions: login.dimensions,
                },
                CurrentDimension::of(&login.player_spawn_info),
                WeatherLevel::default(),
                JoinSettings {
                    hardcore: login.hardcore,
                    show_death_screen: login.show_death_screen,
                    spawn: login.player_spawn_info,
                },
            ));
        }
        Err(error) => refuse(commands, event.entity, ClientboundLogin::NAME, &error),
    }
}

fn on_respawn(
    event: On<Received<ClientboundRespawn>>,
    registries: Option<Res<CurrentRegistries>>,
    current: Query<&CurrentDimension>,
    mut commands: Commands,
) {
    let Some(respawn) = event.packet() else {
        return;
    };
    match in_session(registries.as_deref(), &respawn.player_spawn_info) {
        Ok(()) => {
            let target = CurrentDimension::of(&respawn.player_spawn_info);
            if current
                .get(event.entity)
                .is_ok_and(|current| current.key == target.key)
            {
                return;
            }
            commands
                .entity(event.entity)
                .insert((target, WeatherLevel::default()));
        }
        Err(error) => refuse(commands, event.entity, ClientboundRespawn::NAME, &error),
    }
}
