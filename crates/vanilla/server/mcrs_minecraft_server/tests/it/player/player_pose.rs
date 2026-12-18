use mcrs_minecraft_damage::{AirSupply, Vitals};
use mcrs_minecraft_engine_player_state::{PlayerSprinting, PlayerSwimming, player_network_id};
use mcrs_minecraft_engine_shared::DefaultGameMode;
use mcrs_minecraft_game_mode::GameMode;
use mcrs_minecraft_pose::Pose;
use mcrs_minecraft_protocol::uuid::Uuid;
use mcrs_minecraft_protocol::{Decode, Packet};
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetEntityData;
use mcrs_minecraft_protocol_field::entity::{MetaDataValue, MetadataEntry};
use mcrs_minecraft_protocol_field::entity_data_index::{
    AIR_SUPPLY, POSE, SHARED_FLAG_SWIM, SHARED_FLAGS,
};
use mcrs_minecraft_protocol_serverbound::serverbound::{PlayerInputFlags, ServerboundPlayerInput};
use mcrs_minecraft_server::{
    VanillaEntityAttributesPlugin, VanillaEntityPhysicsPlugin, VanillaPlayerPosePlugin,
};

use crate::command::commands::load_stone_column;
use crate::host_app::{self, PlayServer, replicated, sent_to};

#[test]
fn pose_net_003_a_shift_input_reaches_each_tracker_as_crouching_and_the_shift_flag() {
    let mut app = host_app::make_host_app();
    app.add_plugins((VanillaEntityPhysicsPlugin, VanillaPlayerPosePlugin));
    let mut server = PlayServer::start(app, &[], 0);
    load_stone_column(&mut server);
    let dim = server.dim;
    let shifter = server.admit(dim, Uuid::from_u128(1), "Shifter");
    let watcher = server.admit(dim, Uuid::from_u128(2), "Watcher");
    server.ticks_all(3);
    server.load(shifter);
    let shifter_id = player_network_id(server.session_of(shifter).unwrap());
    let watcher_session = server.session_of(watcher).unwrap();

    server.queue(
        shifter,
        &ServerboundPlayerInput {
            input: PlayerInputFlags::new().with_shift(true),
        },
    );
    let packets = sent_to(watcher_session, server.ticks_all(2));

    let records = replicated(&packets);
    let entries: Vec<MetadataEntry<'_>> = records
        .iter()
        .filter(|(id, _)| *id == ClientboundSetEntityData::ID)
        .map(|(_, bytes)| ClientboundSetEntityData::decode(&mut bytes.as_slice()).unwrap())
        .filter(|data| data.entity_id.0 == shifter_id)
        .flat_map(|data| data.metadata.0)
        .collect();
    assert_eq!(
        entries,
        [
            MetadataEntry {
                index: 0,
                value: MetaDataValue::Byte(0x02),
            },
            MetadataEntry {
                index: 6,
                value: MetaDataValue::Pose(Pose::Crouching),
            },
        ]
    );
}

#[test]
fn phy_box_006_a_crawling_player_with_free_space_above_stands_up_without_a_new_input() {
    let mut app = host_app::make_host_app();
    app.add_plugins((VanillaEntityPhysicsPlugin, VanillaPlayerPosePlugin));
    let mut server = PlayServer::start(app, &[], 0);
    load_stone_column(&mut server);
    let dim = server.dim;
    let anchor = server.admit(dim, Uuid::from_u128(1), "Crawler");
    server.ticks_all(3);
    let player = server.player(anchor);
    *server.world().get_mut::<Pose>(player).unwrap() = Pose::Swimming;

    server.ticks_all(1);

    assert_eq!(server.world().get::<Pose>(player), Some(&Pose::Standing));
}

fn load_water_column(server: &mut PlayServer) {
    use bevy_ecs::entity::Entity;
    use bevy_ecs::query::With;
    use mcrs_minecraft_chunk::ChunkBlocks;
    use mcrs_minecraft_engine_dimension::{Dimension, DimensionTypeConfig};
    use mcrs_minecraft_engine_section::{
        ColumnIndex, ColumnSections, ColumnSlot, SectionIndex, SectionStage, SectionStates, Ticking,
    };
    use mcrs_minecraft_heightmap::{
        MotionHeightmap, NoLeavesHeightmap, SolidHeightmap, SurfaceHeightmap,
    };
    use mcrs_voxel::{ColumnPos, SectionPos};
    let (definitions, _) = crate::support::standalone_corpus();
    let stone = definitions.default_state("minecraft:stone").unwrap();
    let water = definitions.default_state("minecraft:water").unwrap();
    let world = server.world();
    let (dimension, config) = world
        .query_filtered::<(Entity, &DimensionTypeConfig), With<Dimension>>()
        .single(world)
        .map(|(entity, config)| (entity, *config))
        .unwrap();
    let min_section = config.min_y >> 4;
    let mut sections = ColumnSections::new(min_section, config.section_count as usize);
    for chunk_y in min_section..min_section + config.section_count as i32 {
        let state = if chunk_y < 4 {
            stone
        } else if chunk_y == 4 {
            water
        } else {
            mcrs_voxel::BlockStateId::AIR
        };
        let section = world.spawn(SectionStage::Loaded).id();
        let pos = SectionPos::new(0, chunk_y, 0);
        let mut index = world.get_mut::<SectionIndex>(dimension).unwrap();
        index.insert(pos, section);
        index.land(
            pos,
            section,
            ChunkBlocks::new(SectionStates::homogeneous(state)),
            None,
            Ticking::Static,
        );
        sections.set_loaded(chunk_y, section);
    }
    let mut surface = mcrs_minecraft_chunk::ColumnHeights::new(
        core::num::NonZeroU32::new(config.height).unwrap(),
        config.min_y,
    );
    for x in 0..16 {
        for z in 0..16 {
            surface.set(x, z, 64);
        }
    }
    let column = world
        .spawn((
            sections,
            SurfaceHeightmap(surface.clone()),
            SolidHeightmap(surface.clone()),
            MotionHeightmap(surface.clone()),
            NoLeavesHeightmap(surface),
        ))
        .id();
    world
        .get_mut::<ColumnIndex>(dimension)
        .unwrap()
        .insert(ColumnPos::new(0, 0), ColumnSlot { entity: column });
}

#[test]
fn underwater_swimming_and_drowning_replicate_and_damage() {
    let mut app = host_app::make_host_app();
    app.insert_resource(DefaultGameMode(GameMode::Survival));
    app.add_plugins((
        VanillaEntityPhysicsPlugin,
        VanillaPlayerPosePlugin,
        VanillaEntityAttributesPlugin,
    ));
    let mut server = PlayServer::start(app, &[], 0);
    load_water_column(&mut server);
    let dim = server.dim;
    let swimmer = server.admit(dim, Uuid::from_u128(10), "Swimmer");
    let watcher = server.admit(dim, Uuid::from_u128(11), "Watcher");
    server.ticks_all(3);
    server.load(swimmer);
    let swimmer_entity = server.player(swimmer);
    let swimmer_id = player_network_id(server.session_of(swimmer).unwrap());
    let watcher_session = server.session_of(watcher).unwrap();

    let air_after_submerge = server
        .world()
        .get::<AirSupply>(swimmer_entity)
        .unwrap()
        .current;
    assert!(
        air_after_submerge < 300,
        "air supply must deplete while eyes are underwater, got {air_after_submerge}"
    );

    *server
        .world()
        .get_mut::<PlayerSprinting>(swimmer_entity)
        .unwrap() = PlayerSprinting(true);
    let packets = sent_to(watcher_session, server.ticks_all(2));
    assert_eq!(
        server.world().get::<PlayerSwimming>(swimmer_entity),
        Some(&PlayerSwimming(true))
    );
    assert_eq!(
        server.world().get::<Pose>(swimmer_entity),
        Some(&Pose::Swimming)
    );
    let records = replicated(&packets);
    let entries: Vec<MetadataEntry<'_>> = records
        .iter()
        .filter(|(id, _)| *id == ClientboundSetEntityData::ID)
        .map(|(_, bytes)| ClientboundSetEntityData::decode(&mut bytes.as_slice()).unwrap())
        .filter(|data| data.entity_id.0 == swimmer_id)
        .flat_map(|data| data.metadata.0)
        .collect();
    assert!(
        entries.iter().any(|entry| {
            entry.index == SHARED_FLAGS
                && matches!(entry.value, MetaDataValue::Byte(bits) if (bits.cast_unsigned() & SHARED_FLAG_SWIM) != 0)
        }),
        "trackers must receive SHARED_FLAG_SWIM, got {entries:?}"
    );
    assert!(
        entries.iter().any(|entry| {
            entry.index == POSE && matches!(entry.value, MetaDataValue::Pose(Pose::Swimming))
        }),
        "trackers must receive Pose::Swimming, got {entries:?}"
    );
    assert!(
        entries.iter().any(|entry| entry.index == AIR_SUPPLY),
        "trackers must receive AIR_SUPPLY updates, got {entries:?}"
    );

    let health_before = server.world().get::<Vitals>(swimmer_entity).unwrap().health;
    server
        .world()
        .get_mut::<AirSupply>(swimmer_entity)
        .unwrap()
        .current = -19;
    server.ticks_all(1);
    let air_after_drown = server
        .world()
        .get::<AirSupply>(swimmer_entity)
        .unwrap()
        .current;
    let health_after = server.world().get::<Vitals>(swimmer_entity).unwrap().health;
    assert_eq!(air_after_drown, 0, "air must reset to 0 after drowning hit");
    assert!(
        (health_after - (health_before - 2.0)).abs() < 1.0e-5,
        "drowning must deal 2.0 damage: before={health_before}, after={health_after}"
    );
}
