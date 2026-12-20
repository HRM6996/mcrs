use std::sync::LazyLock;

use mcrs_minecraft_block::block_schema::PropertyValue;
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_block_behaviour::{BlockBehaviour, StepBlocks, StepSchedule};
use mcrs_minecraft_block_support::BlockConnections;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_random_tick::GameTick;
use mcrs_minecraft_registry_fixtures::{test_corpus, test_registries};
use mcrs_minecraft_scheduled_tick::{Kinds, TickUrgency};
use mcrs_minecraft_volume::Unavailable;
use mcrs_voxel::{BlockPos, BlockStateId};

const P: BlockPos = BlockPos::new(0, 64, 0);
const FIXTURE: &str = include_str!("../fixtures/vanilla/connections.txt");

static WORLD: LazyLock<(&'static BlockDefinitions, BlockConnections)> = LazyLock::new(|| {
    let defs: &'static BlockDefinitions = &test_corpus().0;
    (defs, BlockConnections::bake(defs, test_registries()))
});

fn state(text: &str) -> BlockStateId {
    let (name, props) = text.trim().split_once('[').unwrap_or((text.trim(), ""));
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let entry = WORLD
        .0
        .block(&format!("minecraft:{name}"))
        .unwrap_or_else(|| panic!("unknown block {name} in {text:?}"));
    props
        .trim_end_matches(']')
        .split(',')
        .filter(|pair| !pair.is_empty())
        .fold(entry.default_state_id, |cur, pair| {
            let (k, v) = pair.split_once('=').expect("k=v");
            entry
                .with_text(cur, k.trim(), v.trim())
                .unwrap_or_else(|| panic!("bad {pair:?} in {text:?}"))
        })
}

fn describe(id: BlockStateId) -> String {
    let Some(entry) = WORLD.0.owner(id) else {
        return format!("state({})", id.number());
    };
    let mut props: Vec<String> = entry
        .properties
        .0
        .iter()
        .filter_map(|prop| {
            let text = match entry.value_of(id, &prop.name)? {
                PropertyValue::Str(s) => s.to_string(),
                PropertyValue::Int(n) => n.to_string(),
                PropertyValue::Bool(b) => b.to_string(),
            };
            Some(format!("{}={text}", prop.name))
        })
        .collect();
    props.sort();
    let short = entry.identifier.to_string();
    let short = short.strip_prefix("minecraft:").unwrap_or(&short);
    if props.is_empty() {
        short.to_owned()
    } else {
        format!("{short}[{}]", props.join(","))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TestKinds;

impl Kinds for TestKinds {
    type Block = u16;
    type Fluid = u16;
}

struct Host(Vec<(BlockPos, BlockStateId)>);

impl Host {
    fn around(blocks: &[(Direction, BlockStateId)]) -> Self {
        Host(blocks.iter().map(|(d, id)| (P + d.normal(), *id)).collect())
    }

    fn at(blocks: Vec<(BlockPos, BlockStateId)>) -> Self {
        Host(blocks)
    }
}

impl StepBlocks for Host {
    fn state(&mut self, pos: BlockPos) -> Result<BlockStateId, Unavailable> {
        Ok(self
            .0
            .iter()
            .find(|(at, _)| *at == pos)
            .map_or(BlockStateId::AIR, |(_, id)| *id))
    }
}

impl StepSchedule<TestKinds> for Host {
    fn now(&self) -> GameTick {
        GameTick(0)
    }

    fn schedule_block_tick(&mut self, _: BlockPos, _: u16, _: i32, _: TickUrgency) {}

    fn schedule_fluid_tick(&mut self, _: BlockPos, _: u16, _: i32, _: TickUrgency) {}

    fn queue_block_event(&mut self, _: BlockPos, _: u16, _: i32, _: i32) {}
}

fn shape_update(
    subject: BlockStateId,
    at: BlockPos,
    from: Direction,
    neighbour: BlockStateId,
    mut host: Host,
) -> BlockStateId {
    BlockBehaviour::<TestKinds>::update_shape(
        &WORLD.1,
        &mut host,
        at,
        subject,
        from,
        at + from.normal(),
        neighbour,
    )
}

fn first_token(text: &str) -> &str {
    text.split([' ', '(']).next().unwrap_or(text).trim()
}

fn side_list(list: &str) -> Vec<Direction> {
    if list.trim() == "none" {
        Vec::new()
    } else {
        list.split(',')
            .filter_map(|name| Direction::from_name(name.trim()))
            .collect()
    }
}

fn update(
    subject: BlockStateId,
    from: Direction,
    neighbour: BlockStateId,
    around: &[(Direction, BlockStateId)],
) -> BlockStateId {
    shape_update(subject, P, from, neighbour, Host::around(around))
}

fn init(subject: BlockStateId, around: &[(Direction, BlockStateId)]) -> BlockStateId {
    let mut host = Host::around(around);
    WORLD.1.initial_state(subject, P, |pos| {
        host.state(pos).unwrap_or(BlockStateId::AIR)
    })
}

fn set_with(
    state: BlockStateId,
    given: &[Direction],
    around: &[(Direction, BlockStateId)],
) -> BlockStateId {
    Direction::HORIZONTAL
        .into_iter()
        .filter(|dir| !given.contains(dir))
        .fold(state, |cur, dir| {
            let neighbour = around
                .iter()
                .find(|(d, _)| *d == dir)
                .map_or(BlockStateId::AIR, |(_, id)| *id);
            update(cur, dir, neighbour, around)
        })
}

fn part<'a>(parts: &[&'a str], index: usize, line_id: usize) -> &'a str {
    parts
        .get(index)
        .copied()
        .unwrap_or_else(|| panic!("L{line_id}: missing part {index}"))
}

struct Seq {
    fence: BlockStateId,
    wall: BlockStateId,
    gate_fence: BlockStateId,
    trap_fence: BlockStateId,
    replace_fence: BlockStateId,
    wall_update: BlockStateId,
    wall_around: Vec<(Direction, BlockStateId)>,
}

fn check_subject_line(
    line_id: usize,
    subject_name: &str,
    head: &str,
    parts: &[&str],
    seq: &mut Seq,
) {
    use Direction::{East, Up, West};
    let (air, wall) = (BlockStateId::AIR, state("cobblestone_wall"));
    let middle = part(parts, 1, line_id);
    let expected = part(parts, 2, line_id);
    let base = state(subject_name);
    if let Some(candidate) = middle.strip_prefix("east: ") {
        if subject_name == "cobblestone_wall" && expected.contains(" ; gate ") {
            let (wall_exp, gate_exp) = expected.split_once(" ; ").expect("pair");
            let gate = init(state(first_token(candidate)), &[(West, wall)]);
            assert_eq!(
                describe(init(base, &[(East, gate)])),
                wall_exp.trim_start_matches("wall "),
                "L{line_id}"
            );
            assert_eq!(
                describe(gate),
                gate_exp.trim_start_matches("gate "),
                "L{line_id}"
            );
        } else {
            let cand = state(first_token(candidate));
            let placed = update(base, East, cand, &[(East, cand)]);
            let actual = if candidate.contains("-> removed") {
                update(placed, East, air, &[])
            } else {
                placed
            };
            assert_eq!(describe(actual), expected, "L{line_id}");
        }
    } else if let Some(rest) = middle.strip_prefix("sides(walls): ") {
        if let Some((sides, above_rest)) = rest.split_once(", above: ") {
            let above = state(first_token(above_rest));
            let mut around: Vec<_> = side_list(sides).into_iter().map(|d| (d, wall)).collect();
            let before = init(base, &around);
            let raw_after = if let Some(before_exp) = expected.strip_prefix("before ") {
                assert_eq!(describe(before), before_exp, "L{line_id} before");
                part(parts, 3, line_id)
            } else {
                expected
            };
            let after_exp = raw_after
                .trim_start_matches("after ")
                .trim_start_matches("below ")
                .split(" (above is ")
                .next()
                .expect("after");
            around.push((Up, above));
            assert_eq!(
                describe(update(before, Up, above, &around)),
                after_exp,
                "L{line_id} after"
            );
        } else {
            let around: Vec<_> = side_list(rest).into_iter().map(|d| (d, wall)).collect();
            assert_eq!(describe(init(base, &around)), expected, "L{line_id}");
        }
    } else {
        check_special_subject_line(line_id, head, middle, expected, base, seq);
    }
}

fn check_special_subject_line(
    line_id: usize,
    head: &str,
    middle: &str,
    expected: &str,
    base: BlockStateId,
    seq: &mut Seq,
) {
    use Direction::{Down, East, North, Up, West};
    let (air, stone, wall, fence) = (
        BlockStateId::AIR,
        state("stone"),
        state("cobblestone_wall"),
        state("oak_fence"),
    );
    if head == "fence oak_fence" {
        let actual = match middle {
            "above: stone" => update(base, Up, stone, &[(Up, stone)]),
            "below: stone" => update(base, Down, stone, &[(Down, stone)]),
            "below: stone, east: stone" => init(base, &[(Down, stone), (East, stone)]),
            "below: stone, east: stone, above: stone" => {
                init(base, &[(Down, stone), (East, stone), (Up, stone)])
            }
            "east stone, fence replaced by oak_fence[waterlogged=true]" => {
                init(state("oak_fence[waterlogged=true]"), &[(East, stone)])
            }
            "stone east, then /setblock P oak_fence[east=false]" => {
                set_with(state("oak_fence[east=false]"), &[East], &[(East, stone)])
            }
            "then stone north" => {
                let start = set_with(state("oak_fence[east=false]"), &[East], &[(East, stone)]);
                update(start, North, stone, &[(East, stone), (North, stone)])
            }
            "stone east, then /setblock P oak_fence (no props)" => init(fence, &[(East, stone)]),
            other => panic!("L{line_id}: {other}"),
        };
        assert_eq!(describe(actual), expected, "L{line_id}");
    } else if head == "wall cobblestone_wall" {
        seq.wall = match middle {
            "sides east,west walls, above stone" => {
                init(wall, &[(East, wall), (West, wall), (Up, stone)])
            }
            "then wall added north" => update(
                seq.wall,
                North,
                wall,
                &[(East, wall), (West, wall), (North, wall), (Up, stone)],
            ),
            "then stone above removed" => update(
                seq.wall,
                Up,
                air,
                &[(East, wall), (West, wall), (North, wall)],
            ),
            "then oak_slab bottom above" => {
                let slab = state("oak_slab[type=bottom]");
                update(
                    seq.wall,
                    Up,
                    slab,
                    &[(East, wall), (West, wall), (North, wall), (Up, slab)],
                )
            }
            "east wall, stone below" => init(wall, &[(East, wall), (Down, stone)]),
            other => panic!("L{line_id}: {other}"),
        };
        assert_eq!(describe(seq.wall), expected, "L{line_id}");
    } else {
        panic!("L{line_id}: {head} | {middle}");
    }
}

fn check_player_line(line_id: usize, head: &str, parts: &[&str], seq: &mut Seq) -> bool {
    use Direction::{East, North, Up, West};
    let (air, stone, wall) = (BlockStateId::AIR, state("stone"), state("cobblestone_wall"));
    if head == "wall update" {
        let (_, text) = part(parts, 1, line_id)
            .split_once(": ")
            .unwrap_or_else(|| panic!("L{line_id}: case"));
        let set = |around: &mut Vec<(Direction, BlockStateId)>, side, block| {
            around.retain(|(d, _)| *d != side);
            around.push((side, block));
        };
        let around = &mut seq.wall_around;
        match text {
            "walls east,west" | "walls east,west, stone above" => {
                *around = vec![(East, wall), (West, wall)];
                if text.ends_with("stone above") {
                    around.push((Up, stone));
                }
                seq.wall_update = init(wall, around);
            }
            "then stone above (strict)" => set(around, Up, stone),
            "then air above (strict)" => set(around, Up, air),
            "then cobblestone_wall north" | "then stone north" => {
                let block = if text == "then stone north" {
                    stone
                } else {
                    wall
                };
                set(around, North, block);
                seq.wall_update = update(seq.wall_update, North, block, around);
            }
            "then east wall removed" => {
                set(around, East, air);
                seq.wall_update = update(seq.wall_update, East, air, around);
            }
            other => panic!("L{line_id}: {other}"),
        }
        assert_eq!(
            describe(seq.wall_update),
            part(parts, 2, line_id),
            "L{line_id}"
        );
    } else if let Some(name) = head.strip_prefix("place ") {
        let candidate = part(parts, 1, line_id).trim_start_matches("east: ");
        let candidate = state(first_token(candidate));
        let placed = init(state(name), &[(East, candidate)]);
        assert_eq!(
            describe(placed),
            part(parts, 2, line_id),
            "L{line_id} placed"
        );
        let after = shape_update(
            candidate,
            P + East.normal(),
            West,
            placed,
            Host::at(vec![(P, placed)]),
        );
        assert_eq!(
            describe(after),
            part(parts, 3, line_id).trim_start_matches("east "),
            "L{line_id} neighbour"
        );
    } else if let Some(name) = head.strip_prefix("open ") {
        let candidate = state(first_token(
            part(parts, 1, line_id).trim_start_matches("east: "),
        ));
        assert_eq!(
            describe(init(state(name), &[(East, candidate)])),
            part(parts, 2, line_id),
            "L{line_id}"
        );
    } else {
        return false;
    }
    true
}

fn check_gate_line(line_id: usize, head: &str, parts: &[&str]) {
    use Direction::{East, North, South, West};
    let (air, wall) = (BlockStateId::AIR, state("cobblestone_wall"));
    if let Some(spec) = head.strip_prefix("gate oak_fence_gate") {
        let (side_name, rest) = part(parts, 1, line_id).split_once(": ").expect("side");
        let side = Direction::from_name(side_name).expect("dir");
        let n = state(first_token(rest));
        let after_set = update(
            state(&format!("oak_fence_gate{spec}")),
            side,
            n,
            &[(side, n)],
        );
        assert_eq!(describe(after_set), part(parts, 2, line_id), "L{line_id}");
        let after_rm = update(after_set, side, air, &[]);
        assert_eq!(
            describe(after_rm),
            part(parts, 3, line_id).trim_start_matches("removed -> "),
            "L{line_id} rm"
        );
    } else if head.starts_with("gate placed between walls ") {
        let we = head.ends_with("west+east");
        let (around, side) = if we {
            ([(West, wall), (East, wall)], East)
        } else {
            ([(North, wall), (South, wall)], South)
        };
        let (gate_exp, wall_exp) = part(parts, 2, line_id).split_once(" ; ").expect("pair");
        let gate = init(
            state(&format!("oak_fence_gate[{}]", part(parts, 1, line_id))),
            &around,
        );
        assert_eq!(describe(gate), gate_exp, "L{line_id} gate");
        assert_eq!(
            describe(init(wall, &[(side, gate)])),
            wall_exp
                .trim_start_matches("west wall ")
                .trim_start_matches("north wall "),
            "L{line_id} wall"
        );
    } else {
        let mut cur = state(&format!(
            "oak_fence_gate[{}]",
            head.trim_start_matches("gate ")
        ));
        for (idx, from, n, around, prefix) in [
            (1, West, wall, &[(West, wall)][..], "wall west -> "),
            (
                2,
                East,
                wall,
                &[(West, wall), (East, wall)][..],
                "+wall east -> ",
            ),
            (3, West, air, &[(East, wall)][..], "west removed -> "),
            (4, East, air, &[][..], "east removed -> "),
        ] {
            cur = update(cur, from, n, around);
            assert_eq!(
                describe(cur),
                part(parts, idx, line_id).trim_start_matches(prefix),
                "L{line_id} step {idx}"
            );
        }
    }
}

fn check_seq_line(line_id: usize, head: &str, parts: &[&str], seq: &mut Seq) {
    use Direction::{Down, East, North, South, Up, West};
    let (air, stone, wall) = (BlockStateId::AIR, state("stone"), state("cobblestone_wall"));
    let step = part(parts, 1, line_id);
    if head == "wall column" {
        let y0: &[(Direction, BlockStateId)] = match step {
            "before" | "wall east of top" => &[(Up, wall)],
            "wall east of bottom" => &[(Up, wall), (East, wall)],
            "walls east+west of bottom" => &[(Up, wall), (East, wall), (West, wall)],
            other => panic!("L{line_id}: {other}"),
        };
        let y2: &[(Direction, BlockStateId)] = if step == "wall east of top" {
            &[(Down, wall), (East, wall)]
        } else {
            &[(Down, wall)]
        };
        let actual = format!(
            "y0 {} y1 {} y2 {}",
            describe(init(wall, y0)),
            describe(init(wall, &[(Down, wall), (Up, wall)])),
            describe(init(wall, y2))
        );
        assert_eq!(actual, part(parts, 2, line_id), "L{line_id}");
    } else if head == "2.1 fence" {
        seq.fence = match step {
            "/setblock P oak_fence[north=true], north empty" => {
                set_with(state("oak_fence[north=true]"), &[North], &[])
            }
            "then stone south" | "(strict variant) then stone south" => {
                update(seq.fence, South, stone, &[(South, stone)])
            }
            "then stone south removed" => update(seq.fence, South, air, &[]),
            "/setblock P oak_fence[all true], no neighbours" => set_with(
                state("oak_fence[north=true,east=true,south=true,west=true]"),
                &Direction::HORIZONTAL,
                &[],
            ),
            "then stone above" => update(seq.fence, Up, stone, &[(South, stone), (Up, stone)]),
            other => panic!("L{line_id}: {other}"),
        };
        assert_eq!(describe(seq.fence), part(parts, 2, line_id), "L{line_id}");
    } else {
        check_fence_change_line(line_id, head, step, parts, seq);
    }
}

fn check_fence_change_line(line_id: usize, head: &str, step: &str, parts: &[&str], seq: &mut Seq) {
    use Direction::{East, West};
    let (air, stone, leaves) = (BlockStateId::AIR, state("stone"), state("oak_leaves"));
    if head == "2.2 fence" {
        let gate = state(if step == "gate opened" {
            "oak_fence_gate[facing=north,open=true]"
        } else {
            "oak_fence_gate[facing=north,open=false]"
        });
        seq.gate_fence = update(seq.gate_fence, East, gate, &[(East, gate)]);
        assert_eq!(
            describe(seq.gate_fence),
            part(parts, 2, line_id).split(" ; ").next().expect("fence"),
            "L{line_id}"
        );
    } else if head == "2.3 fence" {
        let facing = if step.contains("facing=east") {
            "east"
        } else {
            "west"
        };
        let open = if step.contains("opened") {
            "true"
        } else {
            "false"
        };
        let td = state(&format!("oak_trapdoor[facing={facing},open={open}]"));
        seq.trap_fence = update(seq.trap_fence, East, td, &[(East, td)]);
        assert_eq!(
            describe(seq.trap_fence),
            part(parts, 2, line_id),
            "L{line_id}"
        );
    } else if head == "2.5 fence" {
        let n = if step.contains("replaced by /setblock oak_leaves") {
            leaves
        } else {
            stone
        };
        seq.replace_fence = update(seq.replace_fence, East, n, &[(East, n)]);
        assert_eq!(
            describe(seq.replace_fence),
            part(parts, 2, line_id),
            "L{line_id}"
        );
    } else if head == "2.7 two fences" {
        let (label, expected) = step
            .strip_prefix("before: ")
            .map_or_else(|| (step, part(parts, 2, line_id)), |e| ("before", e));
        let (n, around): (BlockStateId, &[(Direction, BlockStateId)]) =
            if label == "stone placed between" {
                (stone, &[(East, stone), (West, stone)])
            } else {
                (air, &[])
            };
        let fence = state("oak_fence");
        let actual = format!(
            "west {} east {}",
            describe(update(fence, East, n, around)),
            describe(update(fence, West, n, around))
        );
        assert_eq!(actual, expected, "L{line_id}");
    } else {
        panic!("unhandled L{line_id}: {head}");
    }
}

#[test]
fn vanilla_connections_fixture_matches_specification() {
    let fence = state("oak_fence");
    let mut seq = Seq {
        fence,
        wall: state("cobblestone_wall"),
        gate_fence: fence,
        trap_fence: fence,
        replace_fence: fence,
        wall_update: state("cobblestone_wall"),
        wall_around: Vec::new(),
    };
    let mut checked = 0usize;
    for (line_no, raw) in FIXTURE.lines().enumerate() {
        let line = raw.trim();
        let line_id = line_no + 1;
        if line.is_empty()
            || line.starts_with('#')
            || line.contains("NOT EXECUTED")
            || line.starts_with("2.6 observer")
            || line.contains("strict, north empty")
            || line.contains("oak_fence strict")
        {
            if line.contains("strict, north empty") {
                seq.fence = state("oak_fence[north=true]");
            }
            continue;
        }
        let parts: Vec<&str> = line.split(" | ").collect();
        let head = part(&parts, 0, line_id);
        if check_player_line(line_id, head, &parts, &mut seq) {
            checked += 1;
            continue;
        }
        if let Some(subject_name) = (head != "wall column")
            .then(|| {
                head.strip_prefix("fence ")
                    .or_else(|| head.strip_prefix("pane "))
                    .or_else(|| head.strip_prefix("bars "))
                    .or_else(|| head.strip_prefix("wall "))
            })
            .flatten()
        {
            check_subject_line(line_id, subject_name, head, &parts, &mut seq);
        } else if head.starts_with("gate ") {
            check_gate_line(line_id, head, &parts);
        } else {
            check_seq_line(line_id, head, &parts, &mut seq);
        }
        checked += 1;
    }
    assert!(checked > 1500, "only checked {checked} fixture lines");
}
