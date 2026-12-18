use bevy_app::{App, FixedPreUpdate, FixedUpdate, Update};
use bevy_ecs::message::Messages;
use glam::DVec3;
use mcrs_minecraft_command_engine::CommandPlugin;
use mcrs_minecraft_dimension_key::dimension_keys::OVERWORLD;
use mcrs_minecraft_dimension_key::registry_keys::{Dimension as DimensionKey, DimensionType};
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload};
use mcrs_minecraft_engine_dimension::{
    Dimension, DimensionLabel, DimensionPlugins, GameRules, HasWeather, RunningDimension,
    RunningDimensions,
};
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_engine_session::{Owner, PlayerSession};
use mcrs_minecraft_engine_shared::{GameProfile, PlayerOpLevel};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;
use mcrs_minecraft_pose::Pose;
use mcrs_minecraft_protocol::{Bounded, Decode, Encode, Packet, VarInt};
use mcrs_minecraft_protocol_clientbound::GameEventKind;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundAddEntity;
use mcrs_minecraft_protocol_serverbound::serverbound::ServerboundChatCommand;
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_registry_fixtures::{registry_id, test_registries};
use mcrs_minecraft_resource::ResourceKeyBuf;
use mcrs_minecraft_vanilla_command_set::VanillaCommands;
use mcrs_minecraft_vanilla_weather::{
    LightningSpawned, VanillaWeatherPlugin, WeatherCycle, WeatherPhase,
};
use uuid::Uuid;

fn build_dimension_app() -> Option<App> {
    let mut host = App::new();
    host.add_plugins((
        CommandPlugin::<VanillaCommands>::new(),
        VanillaWeatherPlugin,
    ));
    host.finish();
    host.cleanup();

    let dim_plugins = host.world_mut().remove_resource::<DimensionPlugins>()?;
    let overworld: ResourceKeyBuf<DimensionKey> = OVERWORLD.into();
    let overworld_type =
        registry_id::<DimensionType>("minecraft:dimension_type", "minecraft:overworld");

    let mut dim = App::new();
    dim.add_message::<OutboundPlayerPacket>();
    dim.init_resource::<GameRules>();
    dim.insert_resource(CurrentRegistries::new(test_registries().clone()));
    let dim_entity = dim.world_mut().spawn((Dimension, HasWeather)).id();
    dim.insert_resource(DimensionLabel(dim_entity));
    let mut running = RunningDimensions::default();
    running.insert(RunningDimension {
        label: dim_entity,
        key: overworld.clone(),
        dimension_type: overworld_type,
    });
    dim.insert_resource(running);
    dim_plugins.build(&overworld, dim.main_mut());
    dim.finish();
    dim.cleanup();
    Some(dim)
}

fn spawn_operator(dim: &mut App) -> bevy_ecs::entity::Entity {
    dim.world_mut()
        .spawn((
            Player,
            Owner(PlayerSession(1)),
            GameProfile {
                id: Uuid::from_u128(1),
                username: "Op".to_owned(),
                properties: Vec::new(),
            },
            PlayerGameMode(GameMode::Creative),
            Pose::Standing,
            PlayerOpLevel(PlayerOpLevel::GAMEMASTERS),
            Transform {
                translation: DVec3::new(10.0, 64.0, -20.0),
                ..Default::default()
            },
        ))
        .id()
}

fn run_command(dim: &mut App, player: bevy_ecs::entity::Entity, line: &str) -> bool {
    let packet = ServerboundChatCommand {
        command: Bounded(line),
    };
    let mut bytes = Vec::new();
    if packet.encode(&mut bytes).is_err() {
        return false;
    }
    dim.world_mut()
        .trigger(Received::<ServerboundChatCommand<'static>>::new(
            player,
            bytes.into(),
        ));
    dim.world_mut().flush();
    dim.world_mut().run_schedule(FixedPreUpdate);
    true
}

fn drain_packets(dim: &mut App) -> Vec<OutboundPlayerPacket> {
    dim.world_mut()
        .resource_mut::<Messages<OutboundPlayerPacket>>()
        .drain()
        .collect()
}

fn game_events_of(packets: &[OutboundPlayerPacket]) -> Vec<GameEventKind> {
    packets
        .iter()
        .filter_map(|p| match &p.data {
            PacketPayload::GameEvent(ev) => Some(ev.game_event),
            _ => None,
        })
        .collect()
}

fn decode_add_entities(packets: &[OutboundPlayerPacket]) -> Vec<ClientboundAddEntity> {
    let mut out = Vec::new();
    for packet in packets {
        if let PacketPayload::Replication(frames) = &packet.data {
            for frame in frames {
                let mut reader = frame.as_ref();
                if let Ok(id) = VarInt::decode(&mut reader)
                    && id.0 == ClientboundAddEntity::ID
                    && let Ok(add) = ClientboundAddEntity::decode(&mut reader)
                {
                    out.push(add);
                }
            }
        }
    }
    out
}

#[test]
fn server_weather_command_emits_game_events_and_lightning_bolt() {
    let mut dim = build_dimension_app().expect("DimensionPlugins installed");
    let mut cycle = dim.world_mut().resource_mut::<WeatherCycle>();
    cycle.lightning_interval_ticks = 2;
    cycle.lightning_cooldown_ticks = 2;

    let player = spawn_operator(&mut dim);
    assert!(run_command(&mut dim, player, "weather thunder 400"));
    assert_eq!(
        dim.world().resource::<WeatherCycle>().phase,
        WeatherPhase::Thunder
    );
    assert!(dim.world().resource::<WeatherCycle>().raining);
    assert!(dim.world().resource::<WeatherCycle>().thundering);

    drain_packets(&mut dim);
    for _ in 0..5 {
        dim.world_mut().run_schedule(FixedUpdate);
    }

    let packets = drain_packets(&mut dim);
    let game_events = game_events_of(&packets);
    assert!(
        game_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::BeginRaining)),
        "expected BeginRaining in {game_events:?}"
    );
    assert!(
        game_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::RainLevelChange(v) if *v > 0.0)),
        "expected RainLevelChange > 0 in {game_events:?}"
    );
    assert!(
        game_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::ThunderLevelChange(v) if *v > 0.0)),
        "expected ThunderLevelChange > 0 in {game_events:?}"
    );

    let bolts = decode_add_entities(&packets);
    assert!(
        bolts
            .iter()
            .any(|add| add.kind == EntityType::LightningBolt),
        "expected LightningBolt AddEntity packet in {bolts:?}"
    );
    let spawned: Vec<LightningSpawned> = dim
        .world_mut()
        .resource_mut::<Messages<LightningSpawned>>()
        .drain()
        .collect();
    assert!(!spawned.is_empty(), "expected LightningSpawned message");

    dim.world_mut()
        .spawn((Player, Owner(PlayerSession(2)), Transform::default()));
    dim.world_mut().run_schedule(Update);
    let join_events = game_events_of(&drain_packets(&mut dim));
    assert!(
        join_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::BeginRaining))
    );
    assert!(
        join_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::RainLevelChange(v) if *v > 0.0))
    );
    assert!(
        join_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::ThunderLevelChange(v) if *v > 0.0))
    );

    dim.world_mut()
        .resource_mut::<GameRules>()
        .set(GameRule::AdvanceWeather, 0);
    assert!(run_command(&mut dim, player, "weather clear 200"));
    assert_eq!(
        dim.world().resource::<WeatherCycle>().phase,
        WeatherPhase::Clear
    );

    drain_packets(&mut dim);
    for _ in 0..10 {
        dim.world_mut().run_schedule(FixedUpdate);
    }
    let clear_events = game_events_of(&drain_packets(&mut dim));
    assert!(
        clear_events
            .iter()
            .any(|ev| matches!(ev, GameEventKind::EndRaining)),
        "expected EndRaining after /weather clear, got {clear_events:?}"
    );
    assert_eq!(dim.world().resource::<WeatherCycle>().rain_level, 0.0);
}
