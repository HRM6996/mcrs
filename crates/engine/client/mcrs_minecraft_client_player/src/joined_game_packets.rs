use bevy::math::DVec3;
use bevy::prelude::*;
use mcrs_minecraft_client_connection::{ConnectionEnd, close_connection_later};
use mcrs_minecraft_engine_damage::InitialHealth;
use mcrs_minecraft_engine_damage::spawn_health;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode, PreviousGameMode};
use mcrs_minecraft_protocol::Packet;
use mcrs_minecraft_protocol_clientbound::KeptPlayerData;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundLogin, ClientboundRespawn, ClientboundSetEntityData,
};
use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
use mcrs_minecraft_registries::{CurrentRegistries, Namer, Registries};

use crate::game_mode::PermissionLevel;
use crate::hardcore_mode::HardcoreMode;
use crate::health_packets::{NEW_PLAYER_FOOD, NEW_PLAYER_HEALTH};
use crate::local_motion::LocalMotion;
use crate::local_player::LastSentInput;
use crate::player_at::player_at;
use crate::player_load::{LoadProgress, PlayerLoad};
use crate::respawn_screen::RespawnScreen;
use mcrs_minecraft_client_session::{
    CurrentDimension, InSession, JoinedGame, LocalPlayerSpawned, Player,
};
use mcrs_minecraft_engine_mob_attributes::spawn_attributes;
use mcrs_minecraft_entity_attribute::AttributeInstances;
use mcrs_minecraft_entity_visual::SyncedData;
use mcrs_minecraft_inventory_file::PlayerItems;
use mcrs_minecraft_item_registries::registry_names::RegistryNames;
use mcrs_minecraft_item_shape::NoNames;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_player_holders::restore_holders;

pub(crate) fn add_observers(app: &mut App) {
    app.world_mut().register_system_cached(restore_holders);
    app.add_observer(on_joined).add_observer(on_set_entity_data);
}

fn refuse_packet(
    mut commands: Commands<'_, '_>,
    connection: Entity,
    packet: &'static str,
    error: anyhow::Error,
) {
    close_connection_later(
        commands.reborrow(),
        connection,
        ConnectionEnd::PacketError {
            packet,
            cause: format!("{error:#}"),
        },
    );
}

fn on_joined(
    event: On<Insert<JoinSettings>>,
    settings: Query<&JoinSettings>,
    players: Query<Entity, With<LocalPlayer>>,
    mut commands: Commands,
) {
    let Ok(settings) = settings.get(event.entity) else {
        return;
    };
    let respawn_screen = RespawnScreen::from_login(&login);
    let hardcore_mode = HardcoreMode::from_login(&login);
    let session = registries.as_deref().map(|registries| &**registries);
    match in_session(session, &login.player_spawn_info) {
        Ok(()) => {
            commands.entity(event.entity).insert((
                JoinedGame {
                    player_id: login.player_id,
                    dimensions: login.dimensions,
                },
                CurrentDimension::of(&login.player_spawn_info),
            ));
            if let Ok(player) = players.single() {
                commands.entity(player).insert((
                    respawn_screen,
                    hardcore_mode,
                    PlayerGameMode(login.player_spawn_info.game_mode),
                    PreviousGameMode(login.player_spawn_info.prev_game_mode.0),
                ));
                commands.trigger(LocalPlayerSpawned {
                    entity: player,
                    kept: KeptPlayerData::Nothing,
                });
            } else if players.is_empty() {
                let mode = login.player_spawn_info.game_mode;
                let mut player = commands.spawn((
                    player_at(DVec3::ZERO, 0.0, 0.0),
                    Abilities::new(mode),
                    LocalMotion::spawned(mode, DVec3::ZERO),
                    SyncedData::default(),
                    LastSentInput::default(),
                    PermissionLevel::default(),
                    respawn_screen,
                    hardcore_mode,
                    NEW_PLAYER_FOOD,
                    InSession(event.entity),
                    PlayerLoad::Loading(LoadProgress::default()),
                ));
                spawn_health(player.reborrow(), InitialHealth::new(NEW_PLAYER_HEALTH));
                player.insert((
                    PlayerGameMode(mode),
                    PreviousGameMode(login.player_spawn_info.prev_game_mode.0),
                ));
                if let Some(bases) = mcrs_minecraft_entity::attribute_bases(EntityType::Player) {
                    spawn_attributes(player.reborrow(), AttributeInstances::new(bases));
                }
                let player = player.id();
                commands.run_system_cached_with(restore_holders, (player, PlayerItems::default()));
                commands.trigger(LocalPlayerSpawned {
                    entity: player,
                    kept: KeptPlayerData::Nothing,
                });
            }
        }
        Err(error) => refuse_packet(
            commands.reborrow(),
            event.entity,
            ClientboundLogin::NAME,
            error,
        ),
    }
}

fn on_respawn(
    event: On<Received<ClientboundRespawn>>,
    registries: Option<Res<CurrentRegistries>>,
    players: Query<Entity, With<Player>>,
    mut commands: Commands,
) {
    let Some(respawn) = event.packet() else {
        return;
    };
    let session = registries.as_deref().map(|registries| &**registries);
    match in_session(session, &respawn.player_spawn_info) {
        Ok(()) => {
            commands
                .entity(event.entity)
                .insert(CurrentDimension::of(&respawn.player_spawn_info));
            if let Ok(player) = players.single() {
                commands.entity(player).insert((
                    PlayerGameMode(respawn.player_spawn_info.game_mode),
                    PreviousGameMode(respawn.player_spawn_info.prev_game_mode.0),
                ));
                commands.trigger(LocalPlayerSpawned {
                    entity: player,
                    kept: respawn.data_to_keep,
                });
            }
        }
        Err(error) => refuse_packet(
            commands.reborrow(),
            event.entity,
            ClientboundRespawn::NAME,
            error,
        ),
    }
}

fn on_set_entity_data(
    event: On<Received<ClientboundSetEntityData<'static>>>,
    registries: Option<Res<CurrentRegistries>>,
    table: Option<Res<ItemTable>>,
    mut commands: Commands,
) {
    let Some(data) = event.packet() else {
        return;
    };
    let checked = match (registries.as_deref(), table.as_deref()) {
        (Some(registries), Some(table)) => anyhow::Context::context(
            data.metadata
                .check(registries, &RegistryNames::new(registries, table)),
            "an id is not an entry of the session registries",
        ),
        (Some(registries), None) => anyhow::Context::context(
            data.metadata.check(registries, &NoNames),
            "an id is not an entry of the session registries",
        ),
        (None, _) => Err(anyhow::anyhow!(
            "an id is not an entry of the session registries"
        )),
    };
    if let Err(error) = checked {
        refuse_packet(
            commands.reborrow(),
            event.entity,
            ClientboundSetEntityData::NAME,
            error,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_datapack::ReadError;
    use mcrs_minecraft_dimension_key::dimension_keys::OVERWORLD;
    use mcrs_minecraft_dimension_key::registry_keys::DIMENSION_TYPE;
    use mcrs_minecraft_dimension_key::registry_keys::DimensionType;
    use mcrs_minecraft_entity_data_key::registry_keys::CAT_VARIANT;
    use mcrs_minecraft_entity_data_key::registry_keys::CatVariant;
    use mcrs_minecraft_game_mode::GameMode;
    use mcrs_minecraft_protocol::ConnectionState;
    use mcrs_minecraft_protocol::{Encode, VarInt};
    use mcrs_minecraft_protocol_field::entity::{MetaDataValue, Metadata, MetadataEntry};
    use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
    use mcrs_minecraft_registries::{Declaration, RegistriesBuilder};
    use mcrs_minecraft_registry_receive::{Received, receive};
    use mcrs_minecraft_resource::ResourceLocationBuf;
    use mcrs_minecraft_resource_id::Id;

    fn name(text: &str) -> ResourceLocationBuf {
        ResourceLocationBuf::read(text).unwrap()
    }

    fn session(cats: usize) -> CurrentRegistries {
        let types = [
            "minecraft:overworld",
            "minecraft:the_nether",
            "minecraft:the_end",
            "minecraft:beta",
        ]
        .map(name)
        .to_vec();
        let cats = (0..cats)
            .map(|n| name(&format!("minecraft:cat{n}")))
            .collect();
        let declarations = vec![
            Declaration::fixed(DIMENSION_TYPE.location().into(), types),
            Declaration::fixed(CAT_VARIANT.location().into(), cats),
        ];
        let (registries, _) = receive(
            RegistriesBuilder::new(declarations).unwrap(),
            &Received::default(),
            None::<fn(&str) -> Result<Vec<u8>, ReadError>>,
        )
        .unwrap();
        CurrentRegistries::new(registries)
    }

    fn settings() -> JoinSettings {
        JoinSettings {
            hardcore: false,
            show_death_screen: true,
            spawn: PlayerSpawnInfo::new(
                Id::<DimensionType>::checked(0, 8).unwrap(),
                OVERWORLD.into(),
                GameMode::Survival,
            ),
            online_mode: false,
            enforces_secure_chat: false,
        }
    }

    fn respawn(
        dimension: ResourceKeyBuf<Dimension>,
        dimension_type: Id<DimensionType>,
    ) -> ClientboundRespawn {
        ClientboundRespawn {
            player_spawn_info: PlayerSpawnInfo::new(dimension_type, dimension, GameMode::Survival),
            data_to_keep: KeptPlayerData::Nothing,
        }
    }

    struct Client {
        app: App,
        connection: Entity,
    }

    impl Client {
        fn playing(registries: Option<CurrentRegistries>) -> Self {
            let mut app = App::new();
            add_observers(&mut app);
            if let Some(registries) = registries {
                app.insert_resource(registries);
            }
            let connection = app.world_mut().spawn(ConnectionState::Game).id();
            Client { app, connection }
        }

        fn deliver<P: Packet + Encode>(&mut self, packet: &P) {
            mcrs_minecraft_client_session_fixtures::receive(&mut self.app, self.connection, packet)
                .unwrap();
        }

        fn dropped(&self) -> bool {
            self.app.world().get_entity(self.connection).is_err()
        }
    }

    #[test]
    fn the_player_that_the_first_login_spawns_waits_for_the_level() {
        let mut client = Client::playing(Some(session(0)));
        client
            .app
            .world_mut()
            .entity_mut(client.connection)
            .insert(settings());

        let mut players = client
            .app
            .world_mut()
            .query_filtered::<&PlayerLoad, With<LocalPlayer>>();
        assert_eq!(
            players.single(client.app.world()).ok(),
            Some(&PlayerLoad::Loading(LoadProgress::default())),
            "the client reports the player loaded only once the level around it is there"
        );
    }

    #[test]
    fn a_cat_variant_outside_the_session_registry_drops_the_connection() {
        let entity_data = |variant: u16| ClientboundSetEntityData {
            entity_id: VarInt(5),
            metadata: Metadata(vec![MetadataEntry {
                index: 20,
                value: MetaDataValue::CatVariant(Id::<CatVariant>::checked(variant, 3).unwrap()),
            }]),
        };

        let mut client = Client::playing(Some(session(2)));

        client.deliver(&entity_data(1));
        assert!(!client.dropped(), "the last cat variant of the session");

        client.deliver(&entity_data(2));
        assert!(client.dropped(), "one past the session's cat variants");
    }
}
