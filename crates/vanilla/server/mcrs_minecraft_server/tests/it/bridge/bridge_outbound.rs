use crate::mock_connection;

use bevy_ecs::entity::Entity;
use mcrs_minecraft_engine_bridge::{OutboundQueue, QueuedPacket, bridge_outbound};
use mcrs_minecraft_engine_bus::PacketTarget;
use mcrs_minecraft_protocol::ConnectionState;
use smallvec::SmallVec;

use mcrs_minecraft_engine_session::PlayerSession;
use mock_connection::{
    build_bridge_world, drain_queue, marker_seq, register_player, register_session, run_system,
    spawn_connection, write_packet, write_packet_broadcast,
};

#[test]
fn a_packet_target_reaches_exactly_its_players() {
    #[derive(Debug)]
    enum Target {
        First,
        FirstDim,
        All,
        FirstLastAndAbsent,
    }

    for (target, expected) in [
        (Target::First, [1, 0, 0]),
        (Target::FirstDim, [1, 1, 0]),
        (Target::All, [1, 1, 1]),
        (Target::FirstLastAndAbsent, [1, 0, 1]),
    ] {
        let mut world = build_bridge_world();
        let dim_a = Entity::from_raw_u32(100).expect("nonzero");
        let dim_b = Entity::from_raw_u32(101).expect("nonzero");
        let sockets: Vec<Entity> = (0..3).map(|_| spawn_connection(&mut world)).collect();
        let players: Vec<(Entity, PlayerSession)> = sockets
            .iter()
            .zip([dim_a, dim_a, dim_b])
            .map(|(&socket, dim)| register_player(&mut world, socket, dim))
            .collect();

        let (packet_target, session) = match target {
            Target::First => (PacketTarget::SinglePlayer(players[0].1), players[0].1),
            Target::FirstDim => (PacketTarget::AllInDim(dim_a), PlayerSession(0)),
            Target::All => (PacketTarget::AllPlayers, PlayerSession(0)),
            Target::FirstLastAndAbsent => {
                let absent = PlayerSession(999);
                let set: SmallVec<[PlayerSession; 8]> =
                    SmallVec::from_slice(&[players[0].1, players[2].1, absent]);
                (PacketTarget::PlayerSet(set), PlayerSession(0))
            }
        };
        write_packet(&mut world, packet_target, session, 0, 1);
        run_system(&mut world, bridge_outbound);

        let delivered: Vec<usize> = sockets
            .iter()
            .map(|&socket| world.get::<OutboundQueue>(socket).unwrap().total_len())
            .collect();
        assert_eq!(delivered, expected, "{target:?}");
    }
}

#[test]
fn packet_target_missing_queue_counted() {
    let mut world = build_bridge_world();

    let dim = Entity::from_raw_u32(400).expect("nonzero");

    let socket_no_queue = world.spawn_empty().id();
    let (_, session) = register_player(&mut world, socket_no_queue, dim);

    let before = world
        .resource::<mcrs_minecraft_engine_connection::BridgeTelemetry>()
        .outbound_no_queue_total;

    write_packet(
        &mut world,
        PacketTarget::SinglePlayer(session),
        session,
        0,
        0,
    );

    run_system(&mut world, bridge_outbound);

    let after = world
        .resource::<mcrs_minecraft_engine_connection::BridgeTelemetry>()
        .outbound_no_queue_total;

    assert_eq!(
        after - before,
        1,
        "missing OutboundQueue should increment outbound_no_queue_total"
    );
}

#[test]
fn the_queue_drains_in_the_order_of_the_writes() {
    let mut world = build_bridge_world();

    let dim = Entity::from_raw_u32(500).expect("nonzero");
    let socket = spawn_connection(&mut world);
    let (_, session) = register_player(&mut world, socket, dim);

    for seq in [3, 2, 1] {
        write_packet(
            &mut world,
            PacketTarget::SinglePlayer(session),
            session,
            0,
            seq,
        );
    }

    run_system(&mut world, bridge_outbound);

    let seqs: Vec<u32> = drain_queue(&mut world, socket)
        .iter()
        .map(|p| match p {
            QueuedPacket::Payload(payload) => marker_seq(payload).unwrap(),
            _ => panic!("expected a payload"),
        })
        .collect();

    assert_eq!(seqs, vec![3, 2, 1]);
}

#[test]
fn a_shared_packet_changes_the_prediction_as_for_one_player() {
    use mcrs_minecraft_core::BlockStateNumber;
    use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload};
    use mcrs_minecraft_protocol::VarInt;
    use mcrs_minecraft_protocol_clientbound::clientbound::{
        ClientboundBlockEvent, ClientboundBlockUpdate,
    };
    use mcrs_voxel::BlockPos;

    let pos = BlockPos::new(1, 64, 0);
    for (data, changes_prediction) in [
        (
            PacketPayload::BlockUpdate(ClientboundBlockUpdate {
                block_pos: pos,
                block_state_id: BlockStateNumber(1),
            }),
            true,
        ),
        (
            PacketPayload::BlockEvent(ClientboundBlockEvent {
                pos,
                action: 0,
                param: 0,
                block: VarInt(1),
            }),
            false,
        ),
    ] {
        let mut world = build_bridge_world();
        let dim = Entity::from_raw_u32(500).expect("nonzero");
        let sockets = [spawn_connection(&mut world), spawn_connection(&mut world)];
        let lone = spawn_connection(&mut world);
        let lone_dim = Entity::from_raw_u32(501).expect("nonzero");
        for socket in sockets {
            register_player(&mut world, socket, dim);
        }
        let (_, lone_session) = register_player(&mut world, lone, lone_dim);
        for (target, session) in [
            (PacketTarget::AllInDim(dim), PlayerSession(0)),
            (PacketTarget::SinglePlayer(lone_session), lone_session),
        ] {
            world.write_message(OutboundPlayerPacket {
                target,
                data: data.clone(),
                session,
                epoch: 0,
            });
        }

        run_system(&mut world, bridge_outbound);

        let predicted: Vec<bool> = [sockets[0], sockets[1], lone]
            .into_iter()
            .flat_map(|socket| drain_queue(&mut world, socket))
            .map(|queued| queued.changes_prediction())
            .collect();
        assert_eq!(predicted, [changes_prediction; 3], "{data:?}");
    }
}

#[test]
fn broadcast_delivered_to_post_transfer_session() {
    let mut world = build_bridge_world();

    let dim = Entity::from_raw_u32(9998).expect("nonzero");
    let session = PlayerSession(1);
    let socket = spawn_connection(&mut world);
    register_session(&mut world, session, socket, 2);

    write_packet_broadcast(&mut world, PacketTarget::AllInDim(dim), 1);
    write_packet_broadcast(&mut world, PacketTarget::AllPlayers, 2);
    run_system(&mut world, bridge_outbound);
    assert_eq!(
        world.get::<OutboundQueue>(socket).unwrap().total_len(),
        2,
        "AllInDim + AllPlayers broadcasts must both reach a session at epoch 2 (broadcasts are not epoch-filtered)"
    );
}

#[test]
fn a_broadcast_skips_a_connection_outside_play() {
    let mut world = build_bridge_world();
    let dim = Entity::from_raw_u32(9997).expect("nonzero");
    let playing = spawn_connection(&mut world);
    let configuring = spawn_connection(&mut world);
    world
        .entity_mut(configuring)
        .insert(ConnectionState::Configuration);
    register_player(&mut world, playing, dim);
    register_player(&mut world, configuring, dim);

    write_packet_broadcast(&mut world, PacketTarget::AllPlayers, 1);
    run_system(&mut world, bridge_outbound);

    let delivered = [playing, configuring]
        .map(|socket| world.get::<OutboundQueue>(socket).unwrap().total_len());
    assert_eq!(delivered, [1, 0]);
}

#[test]
fn a_broadcast_skips_unattached_connections_while_single_player_reaches_joining() {
    use mcrs_minecraft_engine_bridge::{HostAnchorRef, SessionBundle};
    use mcrs_minecraft_engine_session::{Place, SessionPlacement};

    let mut world = build_bridge_world();
    let dim = Entity::from_raw_u32(9996).expect("nonzero");
    let places = [Place::Unplaced, Place::Joining(dim), Place::InDim(dim)];
    let sessions = [PlayerSession(1), PlayerSession(2), PlayerSession(3)];
    let sockets: Vec<Entity> = places
        .into_iter()
        .zip(sessions)
        .map(|(place, session)| {
            let socket = spawn_connection(&mut world);
            let anchor = world
                .spawn(SessionBundle::placed(
                    session,
                    SessionPlacement::new(place, 0),
                ))
                .id();
            world.entity_mut(socket).insert(HostAnchorRef(anchor));
            socket
        })
        .collect();

    for target in [
        PacketTarget::AllPlayers,
        PacketTarget::AllInDim(dim),
        PacketTarget::PlayerSet(SmallVec::from_slice(&sessions)),
    ] {
        write_packet_broadcast(&mut world, target, 1);
    }
    run_system(&mut world, bridge_outbound);

    let after_broadcasts: Vec<usize> = sockets
        .iter()
        .map(|&socket| world.get::<OutboundQueue>(socket).unwrap().total_len())
        .collect();
    assert_eq!(after_broadcasts, [0, 0, 3]);

    write_packet(
        &mut world,
        PacketTarget::SinglePlayer(sessions[1]),
        sessions[1],
        0,
        2,
    );
    run_system(&mut world, bridge_outbound);

    let after_direct: Vec<usize> = sockets
        .iter()
        .map(|&socket| world.get::<OutboundQueue>(socket).unwrap().total_len())
        .collect();
    assert_eq!(after_direct, [0, 1, 3]);
}

#[test]
fn a_joining_connection_receives_login_and_skips_pre_attach_broadcasts() {
    use bevy_app::App;
    use mcrs_minecraft_dimension_key::dimension_keys::OVERWORLD;
    use mcrs_minecraft_engine_bridge::{BridgePlugin, HostAnchorRef, OutboundFlush, SessionBundle};
    use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, PacketPayload};
    use mcrs_minecraft_engine_session::{Place, SessionPlacement};
    use mcrs_minecraft_engine_shared::OutboundPlayerAttached;
    use mcrs_minecraft_game_mode::GameMode;
    use mcrs_minecraft_protocol::VarInt;
    use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundLogin;
    use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
    use mcrs_minecraft_resource_id::Id;

    let mut app = App::new();
    app.add_plugins(BridgePlugin);

    let dim = app.world_mut().spawn_empty().id();
    let attached_session = PlayerSession(1);
    let joining_session = PlayerSession(2);

    let attached_anchor = app
        .world_mut()
        .spawn(SessionBundle::placed(
            attached_session,
            SessionPlacement::new(Place::InDim(dim), 0),
        ))
        .id();
    let attached_socket = app
        .world_mut()
        .spawn((
            OutboundQueue::default(),
            ConnectionState::Game,
            HostAnchorRef(attached_anchor),
        ))
        .id();

    let joining_anchor = app
        .world_mut()
        .spawn(SessionBundle::placed(
            joining_session,
            SessionPlacement::new(Place::Joining(dim), 0),
        ))
        .id();
    let joining_socket = app
        .world_mut()
        .spawn((
            OutboundQueue::default(),
            ConnectionState::Game,
            HostAnchorRef(joining_anchor),
        ))
        .id();

    write_packet_broadcast(app.world_mut(), PacketTarget::AllPlayers, 7);
    app.world_mut().write_message(OutboundPlayerPacket {
        target: PacketTarget::SinglePlayer(joining_session),
        data: PacketPayload::PlayerLogin(ClientboundLogin {
            player_id: 1,
            hardcore: false,
            dimensions: vec![OVERWORLD.into()],
            max_players: VarInt(20),
            chunk_radius: VarInt(8),
            simulation_distance: VarInt(8),
            reduced_debug_info: false,
            show_death_screen: true,
            do_limited_crafting: false,
            player_spawn_info: PlayerSpawnInfo::new(
                Id::checked(0, 1).unwrap(),
                OVERWORLD.into(),
                GameMode::Survival,
            ),
            online_mode: false,
            enforces_secure_chat: false,
        }),
        session: joining_session,
        epoch: 0,
    });
    app.world_mut().write_message(OutboundPlayerAttached {
        session: joining_session,
    });

    app.world_mut().run_schedule(OutboundFlush);

    assert_eq!(
        app.world()
            .get::<SessionPlacement>(joining_anchor)
            .unwrap()
            .place(),
        Place::InDim(dim)
    );

    let joining_packets = drain_queue(app.world_mut(), joining_socket);
    assert_eq!(joining_packets.len(), 1);
    assert!(matches!(
        &joining_packets[0],
        QueuedPacket::Payload(PacketPayload::PlayerLogin(_))
    ));

    let attached_packets = drain_queue(app.world_mut(), attached_socket);
    assert_eq!(attached_packets.len(), 1);
    assert!(matches!(
        &attached_packets[0],
        QueuedPacket::Payload(payload) if marker_seq(payload) == Some(7)
    ));
}
