use bevy_app::App;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::RunSystemOnce;
use mcrs_minecraft_container_click::Click;
use mcrs_minecraft_container_click::ClickKind;
use mcrs_minecraft_container_click::Clicked;
use mcrs_minecraft_engine_inventory_click::MenuClickPlugin;
use mcrs_minecraft_engine_inventory_click::MenuClicker;
use mcrs_minecraft_engine_inventory_click::MenuClicks;
use mcrs_minecraft_engine_inventory_menu::MenuButtons;
use mcrs_minecraft_engine_inventory_menu::MenuCommandsExt;
use mcrs_minecraft_engine_inventory_menu::MenuParts;
use mcrs_minecraft_engine_inventory_menu::MenuPlugin;
use mcrs_minecraft_engine_item::ItemCommandsExt;
use mcrs_minecraft_engine_item::ItemPlugin;
use mcrs_minecraft_engine_item::StackCommandsExt;
use mcrs_minecraft_engine_item_request::Request;
use mcrs_minecraft_engine_item_request::RequestId;
use mcrs_minecraft_engine_item_request::RequestSourceAppExt;
use mcrs_minecraft_engine_slots::SlotRef;
use mcrs_minecraft_engine_slots::Slots;
use mcrs_minecraft_inventory_click::ClickPlayer;
use mcrs_minecraft_inventory_menu::MenuLayout;
use mcrs_minecraft_inventory_player::Holder;
use mcrs_minecraft_inventory_transaction::Op;
use mcrs_minecraft_item_stack::Count;
use mcrs_minecraft_item_stack::ItemStack;
use mcrs_minecraft_item_stack::Kind;
use mcrs_minecraft_item_stack_fixtures::report_names;
use mcrs_minecraft_item_table::DefinitionFile;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_item_table::bake;

fn table(components: &[&str]) -> ItemTable {
    let sources: Vec<String> = (0u16..)
        .zip(components)
        .map(|(id, components)| {
            format!(
                r#"{{"format_version": "1.21.130", "minecraft:item": {{"description": {{"identifier": "minecraft:item_{id}", "protocol_id": {id}}}, "components": {components}}}}}"#
            )
        })
        .collect();
    let names = report_names().expect("the report names load");
    bake(
        sources.iter().map(|source| DefinitionFile {
            name: "test",
            bytes: source.as_bytes(),
        }),
        names,
    )
    .expect("the test items bake")
    .table
}

fn drag(button: u8, clicked: Clicked) -> Click {
    Click {
        kind: ClickKind::Drag,
        button,
        clicked,
    }
}

struct Fixture {
    app: App,
    viewer: Entity,
    clicker: MenuClicker,
}

fn open_inventory(carried: u8, held: &[(u16, u8)]) -> Fixture {
    let mut app = App::new();
    let table = table(&[r#"{"minecraft:max_stack_size": 64}"#]);
    app.insert_resource(table)
        .add_plugins((ItemPlugin, MenuPlugin, MenuClickPlugin));
    let source = app.allocate_request_source().unwrap();
    let world = app.world_mut();
    let viewer = world
        .spawn(Slots::new(usize::from(Holder::Inventory.slot_count())))
        .id();
    let craft_grid = world.spawn(Slots::new(4)).id();
    let craft_result = world.spawn(Slots::new(1)).id();
    let cursor = world.spawn(Slots::new(1)).id();
    let parts = MenuParts::new([viewer, craft_grid, craft_result]).unwrap();
    let mut commands = world.commands();
    let stack = |count| ItemStack::new(Kind(0), Count::new(count).unwrap());
    commands.spawn_stack(stack(carried)).put_at(cursor, 0);
    for &(index, count) in held {
        commands.spawn_stack(stack(count)).put_at(viewer, index);
    }
    commands
        .entity(viewer)
        .open_menu(MenuLayout::INVENTORY, parts, MenuButtons::default());
    world.flush();
    let clicker = MenuClicker {
        player: ClickPlayer::default(),
        cursor: SlotRef {
            holder: cursor,
            index: 0,
        },
        request: RequestId { source, serial: 1 },
    };
    Fixture {
        app,
        viewer,
        clicker,
    }
}

#[test]
fn two_drag_clicks_in_one_system_see_each_other() {
    let Fixture {
        mut app,
        viewer,
        clicker,
    } = open_inventory(8, &[]);

    let ends = app
        .world_mut()
        .run_system_once(move |mut clicks: MenuClicks| {
            let clicks = [
                drag(0, Clicked::Outside),
                drag(1, Clicked::Entry(36)),
                drag(1, Clicked::Entry(37)),
                drag(2, Clicked::Outside),
            ]
            .map(|click| clicks.plan(viewer, click, clicker).unwrap());
            clicks.map(|request| request.ops().count())
        })
        .unwrap();

    assert_eq!(ends, [0, 0, 0, 2]);
}

fn split_ops(request: &Request) -> Vec<(SlotRef, SlotRef, u8)> {
    request
        .ops()
        .map(|op| match op {
            Op::Split { from, to, count } => (from, to, count),
            other => panic!("unexpected op: {other:?}"),
        })
        .collect()
}

#[test]
fn pick_up_all_and_drag_use_only_the_given_entries() {
    let Fixture {
        mut app,
        viewer,
        clicker,
    } = open_inventory(6, &[(9, 63), (0, 5)]);

    let (pick_up_ops, drag_ops, single_ops) = app
        .world_mut()
        .run_system_once(move |mut clicks: MenuClicks| {
            let mut plan = |click| {
                clicks
                    .plan_with_pick_up_all_and_drag_in(viewer, click, clicker, 36..45)
                    .unwrap()
            };
            let pick_up = plan(Click {
                kind: ClickKind::PickUpAll,
                button: 0,
                clicked: Clicked::Entry(37),
            });
            let drag_requests = [
                drag(0, Clicked::Outside),
                drag(1, Clicked::Entry(10)),
                drag(1, Clicked::Entry(37)),
                drag(1, Clicked::Entry(38)),
                drag(2, Clicked::Outside),
            ]
            .map(&mut plan);
            for click in [drag(0, Clicked::Outside), drag(1, Clicked::Entry(10))] {
                clicks.plan(viewer, click, clicker).unwrap();
            }
            let single = clicks
                .plan_with_pick_up_all_and_drag_in(
                    viewer,
                    drag(2, Clicked::Outside),
                    clicker,
                    36..45,
                )
                .unwrap();
            (
                split_ops(&pick_up),
                split_ops(&drag_requests[4]),
                split_ops(&single),
            )
        })
        .unwrap();

    let slot = |index| SlotRef {
        holder: viewer,
        index,
    };
    let cursor = clicker.cursor;
    assert_eq!(pick_up_ops, [(slot(0), cursor, 5)]);
    assert_eq!(drag_ops, [(cursor, slot(1), 3), (cursor, slot(2), 3)]);
    assert_eq!(single_ops, []);
}
