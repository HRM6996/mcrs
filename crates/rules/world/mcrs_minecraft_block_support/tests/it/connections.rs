use std::sync::LazyLock;

use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_block_behaviour::{BlockBehaviour, StepBlocks, StepSchedule};
use mcrs_minecraft_block_support::{BlockConnections, BlockSupport, SupportAndConnections};
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_random_tick::GameTick;
use mcrs_minecraft_registry_fixtures::{test_corpus, test_registries};
use mcrs_minecraft_scheduled_tick::{Kinds, TickUrgency};
use mcrs_minecraft_volume::Unavailable;
use mcrs_voxel::{BlockPos, BlockStateId};

use super::P;

const FIXTURE: &str = include_str!("../fixtures/vanilla/connections.txt");

const SHAPE_ORDER: [Direction; 6] = [
    Direction::West,
    Direction::East,
    Direction::North,
    Direction::South,
    Direction::Down,
    Direction::Up,
];

const CASCADE_DEPTH: u8 = 64;

static RULES: LazyLock<(&'static BlockDefinitions, SupportAndConnections)> = LazyLock::new(|| {
    let defs: &'static BlockDefinitions = &test_corpus().0;
    let registries = test_registries();
    (
        defs,
        SupportAndConnections {
            support: BlockSupport::bake(defs, registries).0,
            connections: BlockConnections::bake(defs, registries),
        },
    )
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TestKinds;

impl Kinds for TestKinds {
    type Block = u16;
    type Fluid = u16;
}

type Props<'a> = Vec<(&'a str, &'a str)>;

#[derive(Debug)]
enum Op<'a> {
    Init(BlockPos, &'a str),
    Set(BlockPos, &'a str, Props<'a>),
    Strict(BlockPos, &'a str),
    Remove(BlockPos),
    Place(BlockPos, &'a str),
    Open,
    Wait,
}

#[derive(Debug)]
enum Check<'a> {
    Is(BlockPos, &'a str, Props<'a>),
    IsNot(BlockPos, &'a str),
}

#[derive(Default)]
struct World {
    blocks: Vec<(BlockPos, BlockStateId)>,
}

impl StepBlocks for World {
    fn state(&mut self, pos: BlockPos) -> Result<BlockStateId, Unavailable> {
        Ok(self.get(pos))
    }
}

impl StepSchedule<TestKinds> for World {
    fn now(&self) -> GameTick {
        GameTick(0)
    }

    fn schedule_block_tick(&mut self, _: BlockPos, _: u16, _: i32, _: TickUrgency) {}

    fn schedule_fluid_tick(&mut self, _: BlockPos, _: u16, _: i32, _: TickUrgency) {}

    fn queue_block_event(&mut self, _: BlockPos, _: u16, _: i32, _: i32) {}
}

impl World {
    fn get(&self, pos: BlockPos) -> BlockStateId {
        self.blocks
            .iter()
            .find(|(at, _)| *at == pos)
            .map_or(BlockStateId::AIR, |(_, id)| *id)
    }

    fn put(&mut self, pos: BlockPos, state: BlockStateId) {
        self.blocks.retain(|(at, _)| *at != pos);
        if state != BlockStateId::AIR {
            self.blocks.push((pos, state));
        }
    }

    fn shape_update(&mut self, at: BlockPos, state: BlockStateId, from: Direction) -> BlockStateId {
        let neighbour = at + from.normal();
        let neighbour_state = self.get(neighbour);
        BlockBehaviour::<TestKinds>::update_shape(
            &RULES.1,
            self,
            at,
            state,
            from,
            neighbour,
            neighbour_state,
        )
    }

    fn cascade(&mut self, pos: BlockPos, depth: u8) {
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        for from in SHAPE_ORDER {
            let target = pos + from.normal();
            let current = self.get(target);
            let next = self.shape_update(target, current, from.opposite());
            if next != current {
                self.put(target, next);
                self.cascade(target, depth);
            }
        }
    }

    fn write(&mut self, pos: BlockPos, state: BlockStateId) {
        self.put(pos, state);
        self.cascade(pos, CASCADE_DEPTH);
    }

    fn adapt(&mut self, pos: BlockPos, state: BlockStateId) -> BlockStateId {
        let adapted = SHAPE_ORDER
            .into_iter()
            .fold(state, |current, from| self.shape_update(pos, current, from));
        if adapted == BlockStateId::AIR {
            state
        } else {
            adapted
        }
    }

    fn set(&mut self, pos: BlockPos, state: BlockStateId, given: &[(&str, &str)]) {
        let with_given = |start| {
            given.iter().fold(start, |current, (name, value)| {
                RULES
                    .0
                    .owner(current)
                    .and_then(|entry| entry.with_text(current, name, value))
                    .unwrap_or_else(|| panic!("no property {name}={value} on {current:?}"))
            })
        };
        let adapted = self.adapt(pos, with_given(state));
        self.write(pos, with_given(adapted));
    }

    fn place(&mut self, pos: BlockPos, block: &str) {
        let default = block_state(block);
        let facing_north = RULES
            .0
            .owner(default)
            .and_then(|entry| entry.with_text(default, "facing", "north"))
            .unwrap_or(default);
        let mut read = |at| Some(self.get(at));
        let Some(state) =
            BlockBehaviour::<TestKinds>::placement_state(&RULES.1, facing_north, pos, &mut read)
        else {
            return;
        };
        if BlockBehaviour::<TestKinds>::can_place(&RULES.1, state, pos, &mut read) {
            self.write(pos, state);
        }
    }

    fn run(&mut self, op: &Op) {
        match op {
            Op::Init(pos, block) => self.set(*pos, block_state(block), &[]),
            Op::Set(pos, block, props) => self.set(*pos, block_state(block), props),
            Op::Strict(pos, text) => self.put(*pos, super::state(RULES.0, text)),
            Op::Remove(pos) => self.set(*pos, BlockStateId::AIR, &[]),
            Op::Place(pos, block) => self.place(*pos, block),
            Op::Open | Op::Wait => {}
        }
    }

    fn holds(&self, check: &Check) -> bool {
        match check {
            Check::Is(pos, block, props) => {
                let state = self.get(*pos);
                RULES.0.owner(state).is_some_and(|entry| {
                    is_block(entry.identifier.to_string(), block)
                        && props.iter().all(|(name, value)| {
                            entry
                                .value_of(state, name)
                                .is_some_and(|actual| actual.to_text() == *value)
                        })
                })
            }
            Check::IsNot(pos, block) => RULES
                .0
                .owner(self.get(*pos))
                .is_none_or(|entry| !is_block(entry.identifier.to_string(), block)),
        }
    }
}

fn is_block(identifier: String, name: &str) -> bool {
    identifier.strip_prefix("minecraft:").unwrap_or(&identifier) == name
}

fn block_state(name: &str) -> BlockStateId {
    super::state(RULES.0, name)
}

fn offset(text: &str) -> BlockPos {
    if text == "P" {
        return P;
    }
    text.split('+').fold(P, |pos, term| {
        let (letter, count) = term
            .split_at_checked(1)
            .unwrap_or_else(|| panic!("empty term in offset {text}"));
        let direction = match letter {
            "E" => Direction::East,
            "W" => Direction::West,
            "S" => Direction::South,
            "N" => Direction::North,
            "U" => Direction::Up,
            "D" => Direction::Down,
            other => panic!("unknown direction {other} in offset {text}"),
        };
        let count: i32 = if count.is_empty() {
            1
        } else {
            count
                .parse()
                .unwrap_or_else(|_| panic!("bad count in offset {text}"))
        };
        (0..count).fold(pos, |at, _| at + direction.normal())
    })
}

fn block_and_props(text: &str) -> (&str, Props<'_>) {
    let Some((block, props)) = text.split_once('[') else {
        return (text, Vec::new());
    };
    let props = props
        .trim_end_matches(']')
        .split(',')
        .map(|pair| {
            pair.split_once('=')
                .unwrap_or_else(|| panic!("bad property {pair} in {text}"))
        })
        .collect();
    (block, props)
}

fn parse_op(text: &str) -> Op<'_> {
    let mut words = text.splitn(3, ' ');
    let verb = words.next().unwrap_or_default();
    let at = words.next().unwrap_or_default();
    let rest = words.next().unwrap_or_default();
    match verb {
        "init" => Op::Init(offset(at), rest),
        "set" => {
            let (block, props) = block_and_props(rest);
            Op::Set(offset(at), block, props)
        }
        "strict" => Op::Strict(offset(at), rest),
        "remove" => Op::Remove(offset(at)),
        "place" => Op::Place(offset(at), rest),
        "open" => Op::Open,
        "wait" => Op::Wait,
        other => panic!("unknown op {other} in {text}"),
    }
}

fn parse_checks(text: &str) -> Vec<Check<'_>> {
    if text == "-" {
        return Vec::new();
    }
    text.split("; ")
        .map(|item| {
            if let Some((at, block)) = item.split_once("!=") {
                Check::IsNot(offset(at), block)
            } else {
                let (at, rest) = item
                    .split_once('=')
                    .unwrap_or_else(|| panic!("bad expectation {item}"));
                let (block, props) = block_and_props(rest);
                Check::Is(offset(at), block, props)
            }
        })
        .collect()
}

#[test]
fn vanilla_connections_fixture_matches_specification() {
    let (mut steps, mut items, mut voids) = (0, 0, 0);
    let mut cases: Vec<&str> = Vec::new();
    let mut labels: Vec<&str> = Vec::new();
    let mut world = World::default();
    let mut failures = Vec::new();
    for (index, line) in FIXTURE.lines().enumerate() {
        if line.starts_with("#INVALID") || line.starts_with("#UNSTABLE") {
            voids += 1;
            let label = line
                .split(" | ")
                .next()
                .and_then(|head| head.rsplit_once(") "))
                .map(|(_, label)| label)
                .filter(|label| !label.contains(' '));
            labels.extend(label);
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut columns = line.splitn(3, " | ");
        let (Some(case), Some(op), Some(expect)) = (columns.next(), columns.next(), columns.next())
        else {
            panic!("line {}: not a row: {line}", index + 1);
        };
        if cases.last() != Some(&case) {
            cases.push(case);
            labels.push(case);
            world = World::default();
        }
        world.run(&parse_op(op));
        let checks = parse_checks(expect);
        steps += 1;
        items += checks.len();
        for check in checks.iter().filter(|check| !world.holds(check)) {
            failures.push(format!("line {}: {case} | {op}: {check:?}", index + 1));
        }
    }
    labels.sort_unstable();
    labels.dedup();
    assert_eq!((steps, items, labels.len(), voids), (3067, 2037, 961, 182));
    assert!(
        failures.is_empty(),
        "{} rows diverge:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
