use bevy_ecs::message::Messages;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_engine_block_update::BlockSetRequest;
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_registries::{install_item_table, replace_registries};
use mcrs_minecraft_engine_section::SectionIndex;
use mcrs_minecraft_engine_slots::Slots;
use mcrs_minecraft_item_key::item_keys::Item;
use mcrs_minecraft_item_stack::Kind;
use mcrs_minecraft_random_tick::BlockUpdateFlags;
use mcrs_minecraft_registry_fixtures::{test_item_table, test_registries_with};
use mcrs_minecraft_registry_load::RegistryAdditions;
use mcrs_minecraft_server::{
    VanillaBlockPlacePlugin, VanillaBlocksPlugin, VanillaEntityPhysicsPlugin,
    VanillaItemEntityPlugin,
};
use mcrs_voxel::{BlockStateId, LocalPos, SectionPos};

use super::block_place::{on_the_ground, placer_in, use_on};
use super::block_support::{KEEP_SHAPE, P, World};
use crate::host_app::{self, PlayServer};
use crate::support::ticks;

#[test]
fn block_connections_update_fences_panes_walls_and_gates_on_neighbour_changes() {
    let mut world = World::new();
    let stone = world.state("minecraft:stone", &[]);
    let leaves = world.state("minecraft:oak_leaves", &[]);
    let fence = world.state("minecraft:oak_fence", &[]);
    let fence_east = world.state("minecraft:oak_fence", &[("east", "true")]);
    let pane = world.state("minecraft:glass_pane", &[]);
    let pane_east = world.state("minecraft:glass_pane", &[("east", "true")]);
    let bars = world.state("minecraft:iron_bars", &[]);
    let east = P + Direction::East.normal();
    let west = P + Direction::West.normal();
    let up = P + Direction::Up.normal();

    world.set(P, fence, BlockUpdateFlags::ALL);
    world.set(east, stone, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), fence_east);

    world.set(east, BlockStateId::AIR, KEEP_SHAPE);
    assert_eq!(world.block_at(P), fence_east);

    world.set(east, stone, BlockUpdateFlags::ALL);
    world.set(east, leaves, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), fence);

    world.set(P, pane, BlockUpdateFlags::ALL);
    world.set(east, bars, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), pane_east);

    world.set(east, BlockStateId::AIR, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), pane);

    let wall = world.state("minecraft:cobblestone_wall", &[]);
    let wall_low = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "low"), ("west", "low"), ("up", "false")],
    );
    let wall_tall = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "tall"), ("west", "tall"), ("up", "false")],
    );
    world.set(P, wall, BlockUpdateFlags::ALL);
    world.set(west, wall, BlockUpdateFlags::ALL);
    world.set(east, wall, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_low);

    world.set(up, stone, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_tall);

    world.set(up, BlockStateId::AIR, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_low);

    let gate = world.state("minecraft:oak_fence_gate", &[("facing", "north")]);
    let gate_in_wall = world.state(
        "minecraft:oak_fence_gate",
        &[("facing", "north"), ("in_wall", "true")],
    );
    world.set(P, gate, BlockUpdateFlags::ALL);
    world.set(east, wall, BlockUpdateFlags::ALL);
    world.set(west, BlockStateId::AIR, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), gate_in_wall);

    world.set(east, BlockStateId::AIR, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), gate);
}

#[test]
fn block_place_sets_initial_fence_connection_state() {
    let mut app = host_app::make_host_app();
    install_item_table(app.world_mut(), test_item_table()).unwrap();
    app.add_plugins((
        VanillaBlocksPlugin::default(),
        VanillaEntityPhysicsPlugin,
        VanillaItemEntityPlugin,
        VanillaBlockPlacePlugin,
    ));
    let (mut server, placer, ground) = placer_in(app, on_the_ground);
    let world = server.world();
    let dimension = world.get::<InDimension>(placer.player).unwrap().0;
    let blocks = world.resource::<Blocks>();
    let stone = blocks.default_state("minecraft:stone").unwrap();
    let entry = blocks.block("minecraft:oak_fence").unwrap();
    let fence_east = entry
        .with_text(entry.default_state_id, "east", "true")
        .unwrap();
    let stack = world.get::<Slots>(placer.player).unwrap().get(0).unwrap();
    world
        .entity_mut(stack)
        .insert(Kind(Item::OakFence.id().number()));
    let target = ground + Direction::Up.normal();
    let east = target + Direction::East.normal();
    server
        .world()
        .resource_mut::<Messages<BlockSetRequest>>()
        .write(BlockSetRequest {
            dimension,
            pos: east,
            new_state: stone,
            flags: KEEP_SHAPE,
            recursion_left: 1,
        });
    ticks(&mut server, 2);
    server.queue(placer.anchor, &use_on(east, Direction::West, 1));
    ticks(&mut server, 2);
    let actual = server
        .world()
        .get::<SectionIndex>(dimension)
        .unwrap()
        .blocks(SectionPos::from(target))
        .unwrap()
        .get(LocalPos::from(target));
    assert_eq!(actual, fence_east);
}

#[test]
fn wall_above_honey_block_and_e8_stacked_wall_with_post() {
    let mut world = World::new();
    let wall = world.state("minecraft:cobblestone_wall", &[]);
    let honey = world.state("minecraft:honey_block", &[]);
    let torch = world.state("minecraft:torch", &[]);
    let wall_low = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "low"), ("west", "low"), ("up", "false")],
    );
    let wall_tall = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "tall"), ("west", "tall"), ("up", "false")],
    );
    let wall_tall_post = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "tall"), ("west", "tall"), ("up", "true")],
    );
    let east = P + Direction::East.normal();
    let west = P + Direction::West.normal();
    let up = P + Direction::Up.normal();

    world.set(P, wall, BlockUpdateFlags::ALL);
    world.set(west, wall, BlockUpdateFlags::ALL);
    world.set(east, wall, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_low);

    world.set(up, honey, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_tall);

    world.set(up, wall, BlockUpdateFlags::ALL);
    world.set(up + Direction::West.normal(), wall, BlockUpdateFlags::ALL);
    world.set(up + Direction::East.normal(), wall, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(P), wall_tall);

    let upper_post = world.state(
        "minecraft:cobblestone_wall",
        &[("east", "low"), ("west", "low"), ("up", "true")],
    );
    world.set(up + Direction::Up.normal(), torch, BlockUpdateFlags::ALL);
    assert_eq!(world.block_at(up), upper_post);
    assert_eq!(world.block_at(P), wall_tall_post);
}

fn nether_fences_are_wooden(additions: &mut RegistryAdditions) {
    additions.files.insert(
        "nether_fences",
        "data/minecraft/tags/block/wooden_fences.json",
        r#"{"values":["minecraft:nether_brick_fence"]}"#,
    );
    additions.embedded_packs.push("nether_fences".to_owned());
}

#[test]
fn con_data_002_a_registry_reload_rebuilds_both_connection_tables() {
    let mut app = host_app::make_host_app();
    install_item_table(app.world_mut(), test_item_table()).unwrap();
    app.add_plugins((
        VanillaBlocksPlugin::default(),
        VanillaEntityPhysicsPlugin,
        VanillaItemEntityPlugin,
        VanillaBlockPlacePlugin,
    ));
    let (mut server, placer, ground) = placer_in(app, on_the_ground);
    let world = server.world();
    let dimension = world.get::<InDimension>(placer.player).unwrap().0;
    let blocks = world.resource::<Blocks>();
    let nether_fence = blocks
        .default_state("minecraft:nether_brick_fence")
        .unwrap();
    let fence = blocks.default_state("minecraft:oak_fence").unwrap();
    let entry = blocks.block("minecraft:oak_fence").unwrap();
    let fence_east = entry
        .with_text(entry.default_state_id, "east", "true")
        .unwrap();
    let stack = world.get::<Slots>(placer.player).unwrap().get(0).unwrap();
    world
        .entity_mut(stack)
        .insert(Kind(Item::OakFence.id().number()));
    let target = ground + Direction::Up.normal();
    let east = target + Direction::East.normal();
    let write = |server: &mut PlayServer, pos, new_state| {
        server
            .world()
            .resource_mut::<Messages<BlockSetRequest>>()
            .write(BlockSetRequest {
                dimension,
                pos,
                new_state,
                flags: KEEP_SHAPE,
                recursion_left: 1,
            });
        ticks(server, 2);
    };
    let at_target = |server: &mut PlayServer| {
        server
            .world()
            .get::<SectionIndex>(dimension)
            .unwrap()
            .blocks(SectionPos::from(target))
            .unwrap()
            .get(LocalPos::from(target))
    };

    write(&mut server, east, nether_fence);
    server.queue(placer.anchor, &use_on(east, Direction::West, 1));
    ticks(&mut server, 2);
    assert_eq!(at_target(&mut server), fence);

    write(&mut server, target, BlockStateId::AIR);
    let reg = test_registries_with(nether_fences_are_wooden);
    replace_registries(server.world(), reg);
    ticks(&mut server, 2);
    server.queue(placer.anchor, &use_on(east, Direction::West, 2));
    ticks(&mut server, 2);
    assert_eq!(at_target(&mut server), fence_east);
}

#[test]
fn plc_tck_002_a_fence_placed_beside_snow_whose_support_breaks_in_the_same_tick_has_no_connection()
{
    let mut app = host_app::make_host_app();
    install_item_table(app.world_mut(), test_item_table()).unwrap();
    app.add_plugins((
        VanillaBlocksPlugin::default(),
        VanillaEntityPhysicsPlugin,
        VanillaItemEntityPlugin,
        VanillaBlockPlacePlugin,
    ));
    let (mut server, placer, ground) = placer_in(app, on_the_ground);
    let world = server.world();
    let dimension = world.get::<InDimension>(placer.player).unwrap().0;
    let blocks = world.resource::<Blocks>();
    let stone = blocks.default_state("minecraft:stone").unwrap();
    let fence = blocks.default_state("minecraft:oak_fence").unwrap();
    let snow_entry = blocks.block("minecraft:snow").unwrap();
    let snow = snow_entry
        .with_text(snow_entry.default_state_id, "layers", "8")
        .unwrap();
    let stack = world.get::<Slots>(placer.player).unwrap().get(0).unwrap();
    world
        .entity_mut(stack)
        .insert(Kind(Item::OakFence.id().number()));
    let target = ground + Direction::Up.normal();
    let support = ground + Direction::East.normal();
    let write = |server: &mut PlayServer, pos, new_state, flags| {
        server
            .world()
            .resource_mut::<Messages<BlockSetRequest>>()
            .write(BlockSetRequest {
                dimension,
                pos,
                new_state,
                flags,
                recursion_left: 1,
            });
    };
    write(&mut server, support, stone, KEEP_SHAPE);
    write(
        &mut server,
        support + Direction::Up.normal(),
        snow,
        KEEP_SHAPE,
    );
    ticks(&mut server, 2);

    write(
        &mut server,
        support,
        BlockStateId::AIR,
        BlockUpdateFlags::ALL,
    );
    server.queue(placer.anchor, &use_on(ground, Direction::Up, 1));
    ticks(&mut server, 1);

    let at = |server: &mut PlayServer, pos| {
        server
            .world()
            .get::<SectionIndex>(dimension)
            .unwrap()
            .blocks(SectionPos::from(pos))
            .unwrap()
            .get(LocalPos::from(pos))
    };
    assert_eq!(
        at(&mut server, support + Direction::Up.normal()),
        BlockStateId::AIR
    );
    assert_eq!(at(&mut server, target), fence);
}

#[test]
fn block_place_rejects_fence_next_to_an_unloaded_horizontal_neighbour() {
    let mut app = host_app::make_host_app();
    install_item_table(app.world_mut(), test_item_table()).unwrap();
    app.add_plugins((
        VanillaBlocksPlugin::default(),
        VanillaEntityPhysicsPlugin,
        VanillaItemEntityPlugin,
        VanillaBlockPlacePlugin,
    ));
    let (mut server, placer, ground) =
        placer_in(app, |cfg| mcrs_voxel::BlockPos::new(15, cfg.min_y + 1, 8));
    let world = server.world();
    let dimension = world.get::<InDimension>(placer.player).unwrap().0;
    let stack = world.get::<Slots>(placer.player).unwrap().get(0).unwrap();
    world
        .entity_mut(stack)
        .insert(Kind(Item::OakFence.id().number()));
    let target = ground + Direction::Up.normal();
    let east = target + Direction::East.normal();
    for loaded_dir in [Direction::North, Direction::South, Direction::West] {
        assert!(
            server
                .world()
                .get::<SectionIndex>(dimension)
                .unwrap()
                .blocks(SectionPos::from(target + loaded_dir.normal()))
                .is_some(),
            "{loaded_dir:?} neighbour section must be loaded"
        );
    }
    assert!(
        server
            .world()
            .get::<SectionIndex>(dimension)
            .unwrap()
            .blocks(SectionPos::from(east))
            .is_none(),
        "east neighbour section must be unloaded"
    );
    server.queue(placer.anchor, &use_on(ground, Direction::Up, 1));
    ticks(&mut server, 2);
    let actual = server
        .world()
        .get::<SectionIndex>(dimension)
        .unwrap()
        .blocks(SectionPos::from(target))
        .unwrap()
        .get(LocalPos::from(target));
    assert_eq!(actual, BlockStateId::AIR);

    let loaded_ground = mcrs_voxel::BlockPos::new(14, ground.y, 8);
    let loaded_target = loaded_ground + Direction::Up.normal();
    let loaded_east = loaded_target + Direction::East.normal();
    let blocks = server.world().resource::<Blocks>();
    let stone = blocks.default_state("minecraft:stone").unwrap();
    let fence = blocks.default_state("minecraft:oak_fence").unwrap();
    server
        .world()
        .resource_mut::<Messages<BlockSetRequest>>()
        .write(BlockSetRequest {
            dimension,
            pos: loaded_ground,
            new_state: stone,
            flags: KEEP_SHAPE,
            recursion_left: 1,
        });
    ticks(&mut server, 2);
    assert!(
        server
            .world()
            .get::<SectionIndex>(dimension)
            .unwrap()
            .blocks(SectionPos::from(loaded_east))
            .is_some(),
        "east neighbour section must be loaded for the positive control"
    );
    server.queue(placer.anchor, &use_on(loaded_ground, Direction::Up, 2));
    ticks(&mut server, 2);
    let placed = server
        .world()
        .get::<SectionIndex>(dimension)
        .unwrap()
        .blocks(SectionPos::from(loaded_target))
        .unwrap()
        .get(LocalPos::from(loaded_target));
    assert_eq!(placed, fence);
}
