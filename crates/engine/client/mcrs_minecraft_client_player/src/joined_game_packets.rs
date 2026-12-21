use bevy::math::DVec3;
use bevy::prelude::*;
use mcrs_minecraft_client_connection::{ConnectionEnd, close_connection_later};
use mcrs_minecraft_engine_damage::InitialHealth;
use mcrs_minecraft_engine_damage::spawn_health;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode, PreviousGameMode};
use mcrs_minecraft_protocol::Packet;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundLogin, ClientboundSetEntityData,
};
use mcrs_minecraft_registries::CurrentRegistries;

use crate::game_mode::PermissionLevel;
use crate::hardcore_mode::HardcoreMode;
use crate::health_packets::{NEW_PLAYER_FOOD, NEW_PLAYER_HEALTH};
use crate::local_motion::LocalMotion;
use crate::local_player::LastSentInput;
use crate::player_at::player_at;
use crate::player_load::{LoadProgress, PlayerLoad};
use crate::respawn_screen::RespawnScreen;
use mcrs_minecraft_client_session::{ControlledPlayer, InSession};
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
    app.add_observer(on_login).add_observer(on_set_entity_data);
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

fn on_login(
    event: On<Received<ClientboundLogin>>,
    players: Query<Entity, With<ControlledPlayer>>,
    mut commands: Commands,
) {
    let Some(login) = event.packet() else {
        return;
    };
    let respawn_screen = RespawnScreen::from_login(&login);
    let hardcore_mode = HardcoreMode::from_login(&login);
    if let Ok(player) = players.single() {
        commands
            .entity(player)
            .insert((respawn_screen, hardcore_mode));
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

    fn dimension_type(number: u16) -> Id<DimensionType> {
        Id::checked(number, 8).unwrap()
    }

    fn login(player_id: i32, dimension_type: Id<DimensionType>) -> ClientboundLogin {
        ClientboundLogin {
            player_id,
            hardcore: false,
            dimensions: vec![OVERWORLD.into()],
            max_players: VarInt(1),
            chunk_radius: VarInt(8),
            simulation_distance: VarInt(8),
            reduced_debug_info: false,
            show_death_screen: true,
            do_limited_crafting: false,
            player_spawn_info: PlayerSpawnInfo::new(
                dimension_type,
                OVERWORLD.into(),
                GameMode::Survival,
            ),
            online_mode: false,
            enforces_secure_chat: false,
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
        client.deliver(&login(7, dimension_type(0)));

        let mut players = client
            .app
            .world_mut()
            .query_filtered::<&PlayerLoad, With<ControlledPlayer>>();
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
