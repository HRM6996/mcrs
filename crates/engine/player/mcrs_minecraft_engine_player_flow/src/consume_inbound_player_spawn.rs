use crate::MinecraftEntity;
use crate::client_view_distance::clamp_view_distance;
use crate::enter_level_packets::enter_level_packets;
use crate::minecraft_entity::EntityBundle;
use crate::op_level::AnnouncedOpLevel;
use crate::persistence;
use crate::persistence::PersistedSnapshotExt;
use bevy_ecs::bundle::Bundle;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{MessageReader, MessageWriter};
use bevy_ecs::prelude::{Commands, Query, Res, SystemSet, With};
use bevy_ecs::world::World;
use bevy_math::DVec3;
use mcrs_minecraft_dimension_key::registry_keys::Dimension as DimensionKey;
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload, PlayerInfoEntry, to};
use mcrs_minecraft_engine_column_lifecycle::SimulationDistance;
use mcrs_minecraft_engine_dimension::{Dimension, DimensionTypeId, GameRules, InDimension};
use mcrs_minecraft_engine_entity::{Player, Rotation, Transform};
use mcrs_minecraft_engine_player_state::Arrival;
use mcrs_minecraft_engine_player_state::{
    LevelState, ListedGameMode, PlayerFileState, TeleportSync, player_network_id,
};
use mcrs_minecraft_engine_session::{Owner, PlayerViewDistance, SentChunkView};
use mcrs_minecraft_engine_shared::{
    DefaultGameMode, DefaultOpLevel, GameProfile, InboundPlayerSpawn, OpLevelAnnounced, OpList,
    OutboundPlayerAttached, PersistedSnapshot, PlayerEnteredWorld, PlayerFlying, PlayerOpLevel,
    SavedSpawn, SpawnOverride,
};
use mcrs_minecraft_entity_key::EntityUuid;
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
use mcrs_minecraft_protocol::VarInt;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundLogin, ClientboundPlayerAbilities,
};
use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
use mcrs_minecraft_resource::ResourceKeyBuf;
use tracing::{debug, info};

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct AnnounceJoin;

#[derive(Bundle, Default)]
struct PlayerBundle {
    teleport_state: TeleportSync,
    view_distance: PlayerViewDistance,
    game_mode: PlayerGameMode,
    flying: PlayerFlying,
    op_level: PlayerOpLevel,
    listed_game_mode: ListedGameMode,
    announced_op_level: AnnouncedOpLevel,
    file_state: PlayerFileState,
    marker: Player,
}

const VIEW_DISTANCE_FALLBACK: u8 = 2;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InboundPlayerSpawnSet;

#[expect(
    clippy::too_many_lines,
    reason = "one join writes the entity, its snapshot and its packets in the order the client reads them"
)]
pub(crate) fn consume_inbound_player_spawn(
    mut reader: MessageReader<InboundPlayerSpawn>,
    mut attached: MessageWriter<OutboundPlayerAttached>,
    mut packet_writer: MessageWriter<OutboundPlayerPacket>,
    dims: Query<(Entity, &ResourceKeyBuf<DimensionKey>, &DimensionTypeId), With<Dimension>>,
    mut commands: Commands,
    simulation_distance: Res<SimulationDistance>,
    default_game_mode: Res<DefaultGameMode>,
    spawn_override: Option<Res<SpawnOverride>>,
    ops: Res<OpList>,
    default_op_level: Res<DefaultOpLevel>,
    mut announced_levels: MessageWriter<OpLevelAnnounced>,
    mut entered: MessageWriter<PlayerEnteredWorld>,
    level: LevelState,
    game_rules: Option<Res<GameRules>>,
    saved_spawn: Option<Res<SavedSpawn>>,
) {
    for spawn in reader.read() {
        let Some((dim, dim_key, dimension_type)) = dims.iter().next() else {
            continue;
        };
        let Some(profile) = spawn.snapshot.profile() else {
            tracing::error!(session = ?spawn.session, "the join snapshot has no profile; the player is not spawned");
            continue;
        };
        let transform = join_transform(&spawn.snapshot, saved_spawn.as_deref());
        let client_info = spawn.snapshot.client_info();
        let view_distance = spawn.snapshot.view_distance().map_or_else(
            || PlayerViewDistance {
                distance: clamp_view_distance(
                    client_info
                        .as_ref()
                        .map_or(VIEW_DISTANCE_FALLBACK, |info| info.view_distance),
                ),
                ..Default::default()
            },
            |view| PlayerViewDistance {
                distance: clamp_view_distance(view.distance),
                ..view
            },
        );
        let op_level = ops.level_of(&profile.id, *default_op_level);
        let arrival = Arrival::absolute(transform);
        let mut teleport_state = TeleportSync::default();
        let login_teleport_id = teleport_state.sent(arrival.transform, level.game_time());
        let new_entity = spawn_player_entity(
            commands.reborrow(),
            spawn,
            dim,
            arrival.transform,
            view_distance,
            op_level,
            default_game_mode.0,
            profile.clone(),
        );
        commands.entity(new_entity).insert(teleport_state);
        if let Some(info) = client_info {
            commands.entity(new_entity).insert(info);
        }
        let joined = spawn.snapshot.clone();
        commands.queue(move |world: &mut World| {
            persistence::apply_join_snapshot(world, new_entity, &joined);
        });
        let session = spawn.session;
        let wire_id = player_network_id(session);
        let spawn_pos = arrival.transform.translation;

        info!(
            "{} logged in with entity id {wire_id} in {dim_key} at ({:.2}, {:.2}, {:.2})",
            profile.username, spawn_pos.x, spawn_pos.y, spawn_pos.z
        );
        debug!(
            player = wire_id,
            ?session,
            "emit_play_login: emitting play ClientboundLogin for newly-materialized in-dim entity"
        );

        packet_writer.write(to(
            session,
            login_packet(
                spawn,
                wire_id,
                PlayerSpawnInfo::new(dimension_type.0, dim_key.clone(), default_game_mode.0),
                view_distance.distance,
                simulation_distance.horizontal,
                game_rules
                    .as_deref()
                    .is_none_or(|rules| !rules.is_on(GameRule::ImmediateRespawn)),
            ),
        ));
        packet_writer.write(to(
            session,
            PacketPayload::PlayerInfoUpdate {
                entry: PlayerInfoEntry {
                    player_uuid: profile.id,
                    username: profile.username.clone(),
                    game_mode: default_game_mode.0,
                    listed: true,
                },
            },
        ));
        let flying = spawn_override.is_some() || persistence::flying(&spawn.snapshot).0;
        enter_level_packets(
            session,
            op_level,
            arrival.position_packet(login_teleport_id),
            join_flight(
                commands.reborrow(),
                new_entity,
                &spawn.snapshot,
                &default_game_mode,
                flying,
            ),
            level.level_info(),
            |packet| {
                packet_writer.write(packet);
            },
        );
        announced_levels.write(OpLevelAnnounced {
            player: new_entity,
            session,
            level: op_level,
        });
        entered.write(PlayerEnteredWorld { player: new_entity });
        attached.write(OutboundPlayerAttached { session });
    }
}

fn join_transform(snapshot: &PersistedSnapshot, saved_spawn: Option<&SavedSpawn>) -> Transform {
    if let Some(transform) = snapshot.transform() {
        return transform;
    }
    let [x, y, z] = saved_spawn.map_or([0; 3], |spawn| spawn.0.pos);
    let [yaw, pitch] = snapshot.rotation().ok().flatten().unwrap_or_default();
    Transform {
        translation: DVec3::new(f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5),
        rotation: Rotation::new(yaw, pitch),
    }
}

fn join_flight(
    mut commands: Commands,
    player: Entity,
    snapshot: &PersistedSnapshot,
    default_mode: &DefaultGameMode,
    flying: bool,
) -> ClientboundPlayerAbilities {
    let mode = persistence::saved_game_mode(snapshot).unwrap_or(default_mode.0);
    let abilities = ClientboundPlayerAbilities::new(mode, flying);
    commands
        .entity(player)
        .insert(PlayerFlying(abilities.flying));
    abilities
}

fn login_packet(
    spawn: &InboundPlayerSpawn,
    wire_id: i32,
    player_spawn_info: PlayerSpawnInfo,
    view_distance: u8,
    simulation_distance: u8,
    show_death_screen: bool,
) -> PacketPayload {
    PacketPayload::PlayerLogin(ClientboundLogin {
        player_id: wire_id,
        hardcore: false,
        dimensions: spawn.dimensions.to_vec(),
        max_players: VarInt(100),
        chunk_radius: VarInt(i32::from(view_distance)),
        simulation_distance: VarInt(i32::from(simulation_distance)),
        reduced_debug_info: false,
        show_death_screen,
        do_limited_crafting: false,
        player_spawn_info,
        online_mode: false,
        enforces_secure_chat: false,
    })
}

fn spawn_player_entity(
    mut commands: Commands<'_, '_>,
    spawn: &InboundPlayerSpawn,
    dim: Entity,
    transform: Transform,
    view_distance: PlayerViewDistance,
    op_level: PlayerOpLevel,
    game_mode: GameMode,
    profile: GameProfile,
) -> Entity {
    commands
        .spawn((
            EntityBundle {
                minecraft_entity: MinecraftEntity,
                dimension: InDimension(dim),
                transform,
                uuid: EntityUuid(profile.id),
            },
            PlayerBundle {
                game_mode: PlayerGameMode(game_mode),
                op_level,
                listed_game_mode: ListedGameMode(game_mode),
                announced_op_level: AnnouncedOpLevel(op_level),
                view_distance,
                ..Default::default()
            },
            SentChunkView::default(),
            AnnounceJoin,
            Owner(spawn.session),
            profile,
        ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::App;
    use bevy_ecs::message::Messages;
    use mcrs_minecraft_dimension_key::dimension_keys::OVERWORLD;
    use mcrs_minecraft_engine_bus::GameTime;
    use mcrs_minecraft_engine_dimension::WorldSave;
    use mcrs_minecraft_engine_session::PlayerSession;
    use mcrs_minecraft_engine_shared::{CaptureCause, PersistedRegistry};
    use mcrs_minecraft_nbt::nbt_tag::NbtTag;
    use mcrs_minecraft_player_file_fixtures::{temp_world_dir, test_profile};
    use mcrs_minecraft_resource_id::Id;
    use mcrs_minecraft_save::{player_dat_path, read_player_dat, write_player_dat};

    struct Case {
        name: &'static str,
        default_mode: GameMode,
        saved_mode: GameMode,
        saved_flying: bool,
        spawn_override: Option<DVec3>,
        expected_flying: bool,
    }

    fn join_app(
        dir: &std::path::Path,
        default_mode: GameMode,
        spawn_override: Option<DVec3>,
    ) -> App {
        let mut app = App::new();
        app.add_plugins(crate::PlayerFlowPlugin)
            .add_message::<InboundPlayerSpawn>()
            .add_message::<OutboundPlayerPacket>()
            .add_message::<OutboundPlayerAttached>()
            .insert_resource(WorldSave(dir.to_owned()))
            .insert_resource(SimulationDistance::default())
            .insert_resource(DefaultGameMode(default_mode))
            .insert_resource(OpList::default())
            .insert_resource(DefaultOpLevel::default())
            .insert_resource(GameTime::default());
        if let Some(pos) = spawn_override {
            app.insert_resource(SpawnOverride(pos));
        }
        app.world_mut().spawn((
            Dimension,
            OVERWORLD.to_buf(),
            DimensionTypeId(Id::checked(0, 1).unwrap()),
        ));
        app
    }

    fn save_snapshot(
        dir: &std::path::Path,
        profile: &GameProfile,
        registry: &PersistedRegistry,
        saved_mode: GameMode,
        saved_flying: bool,
    ) -> PersistedSnapshot {
        let mut saving = App::new();
        saving
            .add_plugins(persistence::PlayerPersistencePlugin)
            .insert_resource(WorldSave(dir.to_owned()));
        let player = saving
            .world_mut()
            .spawn((
                profile.clone(),
                Transform::default(),
                PlayerGameMode(GameMode::Creative),
                PlayerFlying(saved_flying),
            ))
            .id();
        persistence::write_player(saving.world_mut(), player, CaptureCause::Autosave);
        if saved_mode != GameMode::Creative {
            let mut dat = read_player_dat(dir, profile.id).unwrap().unwrap();
            dat.root.put("playerGameType", NbtTag::Int(saved_mode.id()));
            write_player_dat(dir, profile.id, &dat).unwrap();
        }
        let dat = read_player_dat(dir, profile.id).unwrap().unwrap();
        let path = player_dat_path(dir, profile.id);
        let mut snapshot = PersistedSnapshot::from_dat(&dat, registry, &path).unwrap();
        snapshot.insert_profile(profile);
        snapshot
    }

    fn run_case(case: &Case) {
        let dir = temp_world_dir().unwrap();
        let profile = test_profile();
        let mut app = join_app(&dir, case.default_mode, case.spawn_override);
        let snapshot = save_snapshot(
            &dir,
            &profile,
            app.world().resource::<PersistedRegistry>(),
            case.saved_mode,
            case.saved_flying,
        );
        app.world_mut().write_message(InboundPlayerSpawn {
            session: PlayerSession(1),
            snapshot,
            dimensions: std::sync::Arc::from([OVERWORLD.to_buf()]),
        });
        app.update();

        let packet_flying = app
            .world()
            .resource::<Messages<OutboundPlayerPacket>>()
            .iter_current_update_messages()
            .find_map(|packet| match packet.data {
                PacketPayload::PlayerAbilities(abilities) => Some(abilities.flying),
                _ => None,
            });
        assert_eq!(packet_flying, Some(case.expected_flying), "{}", case.name);
        let entity_flying = app
            .world_mut()
            .query_filtered::<&PlayerFlying, With<Player>>()
            .single(app.world())
            .unwrap();
        assert_eq!(entity_flying.0, case.expected_flying, "{}", case.name);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cmd_gm_007_join_restores_saved_flight_clamped_by_game_mode() {
        let cases = [
            Case {
                name: "creative saved flying stays flying",
                default_mode: GameMode::Creative,
                saved_mode: GameMode::Creative,
                saved_flying: true,
                spawn_override: None,
                expected_flying: true,
            },
            Case {
                name: "creative saved flying overrides survival default",
                default_mode: GameMode::Survival,
                saved_mode: GameMode::Creative,
                saved_flying: true,
                spawn_override: None,
                expected_flying: true,
            },
            Case {
                name: "creative saved grounded stays grounded",
                default_mode: GameMode::Creative,
                saved_mode: GameMode::Creative,
                saved_flying: false,
                spawn_override: None,
                expected_flying: false,
            },
            Case {
                name: "creative spawn override enables flight",
                default_mode: GameMode::Creative,
                saved_mode: GameMode::Creative,
                saved_flying: false,
                spawn_override: Some(DVec3::new(0.0, 80.0, 0.0)),
                expected_flying: true,
            },
            Case {
                name: "survival clamps saved flying to false",
                default_mode: GameMode::Survival,
                saved_mode: GameMode::Survival,
                saved_flying: true,
                spawn_override: None,
                expected_flying: false,
            },
            Case {
                name: "adventure clamps saved flying to false",
                default_mode: GameMode::Adventure,
                saved_mode: GameMode::Adventure,
                saved_flying: true,
                spawn_override: None,
                expected_flying: false,
            },
            Case {
                name: "spectator forces flying true",
                default_mode: GameMode::Spectator,
                saved_mode: GameMode::Spectator,
                saved_flying: false,
                spawn_override: None,
                expected_flying: true,
            },
        ];
        for case in &cases {
            run_case(case);
        }
    }
}
