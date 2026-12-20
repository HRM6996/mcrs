use std::sync::LazyLock;

use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags};
use mcrs_minecraft_block_behaviour::{BlockBehaviour, BlockFacts, StepBlocks, StepSchedule};
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_block_support::{BlockConnections, BlockSupport, SupportAndConnections};
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_random_tick::{BlockUpdateFlags, GameTick, ShardId, SubTick};
use mcrs_minecraft_registry_fixtures::{corpus, test_registries};
use mcrs_minecraft_resource_id::Id;
use mcrs_minecraft_scheduled_tick::{Kinds, TickUrgency};
use mcrs_minecraft_simulation::{
    BlockShard, Env, KernelConfig, Message, MessageBody, Phase, PhaseInput, SectionProperties,
    SimulatedSections, StepAt, StepOutput, StepState, UpdateRequest, step,
};
use mcrs_minecraft_simulation_queue::{ChainOrder, SemanticOrder, TickQueue};
use mcrs_minecraft_volume::{Access, BlockVolume, BlockVolumeMut, Denied, Unavailable, Volume};
use mcrs_minecraft_volume_paletted::{PalettedSection, PalettedSectionMut, SparseVolume};
use mcrs_voxel::{BlockPos, BlockStateId, BoundingBox, SectionPos};

use super::{P, Props, block_and_props};

const FIXTURE: &str = include_str!("../fixtures/vanilla/connections.txt");

const CASCADE_LIMIT: u16 = 512;

const NON_STRICT: BlockUpdateFlags = BlockUpdateFlags::from_bits_retain(258);

const STRICT: BlockUpdateFlags = BlockUpdateFlags::from_bits_retain(818);

static RULES: LazyLock<(&'static BlockDefinitions, SupportAndConnections)> = LazyLock::new(|| {
    let defs: &'static BlockDefinitions = corpus();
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
    type Block = Id<Block>;
    type Fluid = Id<Fluid>;
}

struct Facts(&'static BlockDefinitions);

impl BlockFacts<TestKinds> for Facts {
    fn block_of(&self, state: BlockStateId) -> Id<Block> {
        self.0.block_index(state).unwrap_or(Block::Air.id())
    }

    fn fluid_of(&self, state: BlockStateId) -> Option<Id<Fluid>> {
        self.0
            .state(state)
            .fluid
            .map(|fluid| fluid.fluid)
            .filter(|fluid| *fluid != Fluid::Empty.id())
    }

    fn void_air(&self) -> BlockStateId {
        self.0.default_state_of(Block::VoidAir.id())
    }

    fn is_air(&self, state: BlockStateId) -> bool {
        self.0.state(state).flags.contains(BlockStateFlags::IS_AIR)
    }

    fn is_rail(&self, _: BlockStateId) -> bool {
        false
    }

    fn is_redstone_wire(&self, _: BlockStateId) -> bool {
        false
    }

    fn wire_connects(&self, _: BlockStateId, _: Direction) -> bool {
        false
    }

    fn is_comparator(&self, _: BlockStateId) -> bool {
        false
    }

    fn is_redstone_conductor(&self, _: BlockStateId) -> bool {
        false
    }

    fn has_analog_output(&self, _: BlockStateId) -> bool {
        false
    }

    fn legacy_block_of_fluid(&self, state: BlockStateId) -> BlockStateId {
        let block = match self.fluid_of(state) {
            Some(fluid) if fluid == Fluid::Water.id() => Block::Water,
            Some(fluid) if fluid == Fluid::Lava.id() => Block::Lava,
            _ => return BlockStateId::AIR,
        };
        self.0.default_state_of(block.id())
    }
}

struct Host(SparseVolume);

impl Host {
    fn new() -> Self {
        let mut volume = SparseVolume::new(BoundingBox {
            min: BlockPos::new(-64, 0, -64),
            max: BlockPos::new(63, 127, 63),
        });
        for x in -1..=1 {
            for y in 3..=5 {
                for z in -1..=1 {
                    volume.insert(SectionPos::new(x, y, z), BlockStateId::AIR);
                }
            }
        }
        Self(volume)
    }
}

impl Volume for Host {
    fn bounds(&self) -> BoundingBox {
        self.0.bounds()
    }

    fn access(&self, section: SectionPos) -> Access {
        self.0.access(section)
    }
}

impl BlockVolume for Host {
    type Section<'a> = PalettedSection<'a>;

    fn section(&self, at: SectionPos) -> Result<PalettedSection<'_>, Unavailable> {
        self.0.section(at)
    }
}

impl BlockVolumeMut for Host {
    type SectionMut<'a> = PalettedSectionMut<'a>;

    fn section_mut(&mut self, at: SectionPos) -> Result<PalettedSectionMut<'_>, Denied> {
        self.0.section_mut(at)
    }
}

impl SimulatedSections for Host {
    fn properties(&self, _: SectionPos) -> SectionProperties {
        SectionProperties::all()
    }
}

struct Reader<'a>(&'a Host);

impl StepBlocks for Reader<'_> {
    fn state(&mut self, pos: BlockPos) -> Result<BlockStateId, Unavailable> {
        self.0.0.block(pos)
    }
}

impl StepSchedule<TestKinds> for Reader<'_> {
    fn now(&self) -> GameTick {
        GameTick(0)
    }

    fn schedule_block_tick(&mut self, _: BlockPos, _: Id<Block>, _: i32, _: TickUrgency) {}

    fn schedule_fluid_tick(&mut self, _: BlockPos, _: Id<Fluid>, _: i32, _: TickUrgency) {}

    fn queue_block_event(&mut self, _: BlockPos, _: Id<Block>, _: i32, _: i32) {}
}

#[derive(Debug)]
enum Op<'a> {
    Set(BlockPos, &'a str, Props<'a>),
    Strict(BlockPos, &'a str),
    Remove(BlockPos),
    Place(BlockPos, &'a str),
    Open,
    Wait(u32),
}

#[derive(Debug)]
enum Check<'a> {
    Is(BlockPos, &'a str, Props<'a>),
    IsNot(BlockPos, &'a str),
}

struct World {
    host: Host,
    shard: BlockShard<TestKinds>,
    block_ticks: TickQueue<Id<Block>>,
    fluid_ticks: TickQueue<Id<Fluid>>,
    facts: Facts,
    config: KernelConfig,
    now: i64,
    counter: u32,
}

impl Default for World {
    fn default() -> Self {
        Self {
            host: Host::new(),
            shard: BlockShard::new(),
            block_ticks: TickQueue::new(),
            fluid_ticks: TickQueue::new(),
            facts: Facts(RULES.0),
            config: KernelConfig::default(),
            now: 1,
            counter: 0,
        }
    }
}

impl World {
    fn get(&self, pos: BlockPos) -> BlockStateId {
        self.host.0.block(pos).unwrap_or(BlockStateId::AIR)
    }

    fn message(&mut self, body: MessageBody<TestKinds>) -> Message<TestKinds> {
        self.counter = self.counter.saturating_add(1);
        Message {
            stamp: SubTick::runtime(GameTick(self.now), self.counter),
            body,
        }
    }

    fn step(&mut self, phase: Phase, inbound: &[Message<TestKinds>]) {
        let env = Env {
            partition: ShardId(0),
            facts: &self.facts,
            behaviour: &RULES.1,
            policy: &SemanticOrder,
            config: &self.config,
        };
        let mut out = StepOutput::default();
        let stepped = step(
            StepState {
                shard: &mut self.shard,
                block_ticks: &mut self.block_ticks,
                fluid_ticks: &mut self.fluid_ticks,
            },
            StepAt {
                now: GameTick(self.now),
                phase,
            },
            &mut self.host,
            &env,
            PhaseInput { inbound },
            &mut out,
        );
        assert!(stepped.is_ok(), "the volume owns each section: {stepped:?}");
    }

    fn adapt(&self, pos: BlockPos, state: BlockStateId) -> BlockStateId {
        let adapted = ChainOrder::VANILLA
            .shapes
            .into_iter()
            .fold(state, |current, from| {
                let neighbour = pos + from.normal();
                BlockBehaviour::<TestKinds>::update_shape(
                    &RULES.1,
                    &mut Reader(&self.host),
                    pos,
                    current,
                    from,
                    neighbour,
                    self.get(neighbour),
                )
            });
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
        let adapted = with_given(self.adapt(pos, with_given(state)));
        let set = self.message(MessageBody::Set {
            pos,
            state: adapted,
            flags: NON_STRICT,
            limit: CASCADE_LIMIT,
        });
        let follow_up = self.message(MessageBody::Update(UpdateRequest::Around {
            source: pos,
            block: BlockFacts::<TestKinds>::block_of(&self.facts, adapted),
            skip: None,
        }));
        self.step(Phase::Ingress, &[set, follow_up]);
    }

    fn strict(&mut self, pos: BlockPos, state: BlockStateId) {
        let set = self.message(MessageBody::Set {
            pos,
            state,
            flags: STRICT,
            limit: CASCADE_LIMIT,
        });
        self.step(Phase::Ingress, &[set]);
    }

    fn place(&mut self, pos: BlockPos, block: &str) {
        let default = block_state(block);
        let facing_north = RULES
            .0
            .owner(default)
            .and_then(|entry| entry.with_text(default, "facing", "north"))
            .unwrap_or(default);
        let place = self.message(MessageBody::Place {
            pos,
            state: facing_north,
            flags: BlockUpdateFlags::ALL,
            limit: CASCADE_LIMIT,
        });
        self.step(Phase::Ingress, &[place]);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.now = self.now.saturating_add(1);
            for phase in [Phase::BlockTicks, Phase::FluidTicks, Phase::BlockEvents] {
                self.step(phase, &[]);
            }
        }
    }

    fn run(&mut self, op: &Op) {
        match op {
            Op::Set(pos, block, props) => self.set(*pos, block_state(block), props),
            Op::Strict(pos, text) => self.strict(*pos, super::state(RULES.0, text)),
            Op::Remove(pos) => self.set(*pos, BlockStateId::AIR, &[]),
            Op::Place(pos, block) => self.place(*pos, block),
            Op::Open => {}
            Op::Wait(ticks) => self.wait(*ticks),
        }
    }

    fn holds(&self, check: &Check) -> bool {
        match check {
            Check::Is(pos, block, props) => {
                let state = self.get(*pos);
                RULES.0.owner(state).is_some_and(|entry| {
                    entry.identifier.path() == *block
                        && props.iter().all(|(name, value)| {
                            entry
                                .value_of(state, name)
                                .is_some_and(|actual| actual.renders_to(value))
                        })
                })
            }
            Check::IsNot(pos, block) => RULES
                .0
                .owner(self.get(*pos))
                .is_none_or(|entry| entry.identifier.path() != *block),
        }
    }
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
        pos + direction.normal() * count
    })
}

fn parse_op(text: &str) -> Op<'_> {
    let mut words = text.splitn(3, ' ');
    let verb = words.next().unwrap_or_default();
    let at = words.next().unwrap_or_default();
    let rest = words.next().unwrap_or_default();
    match verb {
        "init" => Op::Set(offset(at), rest, Vec::new()),
        "set" => {
            let (block, props) = block_and_props(rest);
            Op::Set(offset(at), block, props)
        }
        "strict" => Op::Strict(offset(at), rest),
        "remove" => Op::Remove(offset(at)),
        "place" => Op::Place(offset(at), rest),
        "open" => Op::Open,
        "wait" => Op::Wait(
            at.parse()
                .unwrap_or_else(|_| panic!("bad tick count in {text}")),
        ),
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
