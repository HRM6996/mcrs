use mcrs_minecraft_block::block_schema::PropertyValue;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockEntry, ShapeId};
use mcrs_minecraft_block::placement_filter::FaceTest;
use mcrs_minecraft_block_behaviour::{BlockBehaviour, StepBlocks, StepSchedule};
use mcrs_minecraft_block_key::{block_keys::Block, block_tag_keys as tags};
use mcrs_minecraft_core::{Axis, Direction, SideHeight, direction::DirectionSet};
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_resource::TagKey;
use mcrs_minecraft_scheduled_tick::Kinds;
use mcrs_voxel::{BlockPos, BlockStateId};

use crate::block_support::BlockSupport;
use crate::face_test::{self, Rect};

const LID_REGIONS: [Rect; 5] = [
    [7.0, 7.0, 9.0, 9.0],
    [7.0, 0.0, 9.0, 9.0],
    [7.0, 7.0, 16.0, 9.0],
    [7.0, 7.0, 9.0, 16.0],
    [0.0, 7.0, 9.0, 9.0],
];
const PANES: [Block; 17] = [
    Block::GlassPane,
    Block::WhiteStainedGlassPane,
    Block::OrangeStainedGlassPane,
    Block::MagentaStainedGlassPane,
    Block::LightBlueStainedGlassPane,
    Block::YellowStainedGlassPane,
    Block::LimeStainedGlassPane,
    Block::PinkStainedGlassPane,
    Block::GrayStainedGlassPane,
    Block::LightGrayStainedGlassPane,
    Block::CyanStainedGlassPane,
    Block::PurpleStainedGlassPane,
    Block::BlueStainedGlassPane,
    Block::BrownStainedGlassPane,
    Block::GreenStainedGlassPane,
    Block::RedStainedGlassPane,
    Block::BlackStainedGlassPane,
];
const EXCEPTED: [Block; 5] = [
    Block::Barrier,
    Block::CarvedPumpkin,
    Block::JackOLantern,
    Block::Melon,
    Block::Pumpkin,
];
const LID_SHIFT: u32 = 4;
const LID_POST: u32 = 1 << LID_SHIFT;
const POST_OVR: u32 = 1 << 9;
const WOOD_FENCE: u32 = 1 << 10;
const OTHER_FENCE: u32 = 1 << 11;
const PANE: u32 = 1 << 12;
const BARS: u32 = 1 << 13;
const WALL: u32 = 1 << 14;
const GATE_X: u32 = 1 << 15;
const GATE_Z: u32 = 1 << 16;
const EXCEPT: u32 = 1 << 17;
const FENCE: u32 = 1 << 18;
const GATE: u32 = 1 << 19;
const SIDE_OVR: u32 = 1 << 20;
const WALL_UP: u32 = 1 << 21;
const TAG_BITS: [(TagKey<'static, Block>, u32); 9] = [
    (tags::FENCES, FENCE),
    (tags::WOODEN_FENCES, WOOD_FENCE),
    (tags::FENCE_GATES, GATE),
    (tags::WALLS, WALL),
    (tags::BARS, BARS),
    (tags::WALL_POST_OVERRIDE, POST_OVR),
    (tags::WALL_SIDE_SHAPE_OVERRIDE, SIDE_OVR),
    (tags::SHULKER_BOXES, EXCEPT),
    (tags::LEAVES, EXCEPT),
];
const WALL_RADIX: u8 = 3;
const WALL_SIDES_TOTAL: u8 = 81;
const WALL_STATES: u8 = WALL_SIDES_TOTAL * 2;
const POW3: [u8; 4] = [1, 3, 9, 27];
const LINE_NS: u8 = 0b0101;
const LINE_EW: u8 = 0b1010;
const LINE_ALL: u8 = 0b1111;

#[derive(Clone, Copy, Debug, Default)]
struct Neighbour(u32);

impl Neighbour {
    fn has(self, bit: u32) -> bool {
        self.0 & bit != 0
    }

    fn face_full(self, side: Direction) -> bool {
        Direction::HORIZONTAL
            .iter()
            .position(|direction| *direction == side.opposite())
            .is_some_and(|i| self.has(1u32 << i))
    }

    fn lid_arm(self, side_idx: usize) -> bool {
        self.has(1u32 << (LID_SHIFT + 1 + side_idx as u32))
    }

    fn gate_across(self, side: Direction) -> bool {
        match side.axis() {
            Axis::X => self.has(GATE_Z),
            Axis::Z => self.has(GATE_X),
            Axis::Y => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum SubjectKind {
    WoodenFence,
    OtherFence,
    PaneOrBars,
    Wall,
    GateX,
    GateZ,
}

#[derive(Clone, Copy, Debug)]
struct Subject {
    kind: SubjectKind,
    value: u8,
    offset: u32,
}

#[derive(Clone, Debug)]
pub struct SupportAndConnections {
    pub support: BlockSupport,
    pub connections: BlockConnections,
}

impl<K: Kinds> BlockBehaviour<K> for SupportAndConnections {
    fn placement_state(
        &self,
        state: BlockStateId,
        at: BlockPos,
        read: impl FnMut(BlockPos) -> Option<BlockStateId>,
    ) -> Option<BlockStateId> {
        self.connections.initial_state(state, at, read)
    }

    fn can_place(
        &self,
        state: BlockStateId,
        at: BlockPos,
        read: impl FnMut(BlockPos) -> Option<BlockStateId>,
    ) -> bool {
        self.support.can_stay(state, at, read)
    }

    fn update_shape<W: StepBlocks + StepSchedule<K>>(
        &self,
        world: &mut W,
        at: BlockPos,
        state: BlockStateId,
        from: Direction,
        neighbour: BlockPos,
        neighbour_state: BlockStateId,
    ) -> BlockStateId {
        let next = self
            .support
            .update_shape(world, at, state, from, neighbour, neighbour_state);
        if next != state {
            next
        } else {
            self.connections
                .update_shape(world, at, state, from, neighbour, neighbour_state)
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlockConnections {
    neighbours: Box<[Neighbour]>,
    subjects: Box<[Option<Subject>]>,
    states: Vec<BlockStateId>,
}

impl<K: Kinds> BlockBehaviour<K> for BlockConnections {
    fn update_shape<W: StepBlocks + StepSchedule<K>>(
        &self,
        world: &mut W,
        at: BlockPos,
        state: BlockStateId,
        from: Direction,
        neighbour: BlockPos,
        neighbour_state: BlockStateId,
    ) -> BlockStateId {
        self.apply_update(state, at, from, neighbour, neighbour_state, |pos| {
            world.state(pos).ok()
        })
        .unwrap_or(state)
    }
}

impl BlockConnections {
    pub fn bake(definitions: &BlockDefinitions, registries: &Registries) -> Self {
        let block_bits = bake_block_bits(definitions, registries);
        let count = definitions.state_count();
        let mut neighbours = vec![Neighbour::default(); count].into_boxed_slice();
        let mut subjects = vec![None; count].into_boxed_slice();
        let mut shapes = ShapeMasks::default();
        let mut states = Vec::new();
        let mut offsets = vec![None; count];

        for entry in definitions.blocks() {
            let Some(id) = definitions.block_index(entry.default_state_id) else {
                continue;
            };
            let flags = normalize_block_flags(
                block_bits
                    .get(usize::from(id.number()))
                    .copied()
                    .unwrap_or(0),
            );
            for off in 0..entry.state_count {
                let Some(state) = entry.state_at(off) else {
                    continue;
                };
                let neighbour = bake_neighbour(definitions, entry, state, flags, &mut shapes);
                if let Some(slot) = neighbours.get_mut(state.index()) {
                    *slot = neighbour;
                }
                if let (Some(subject), Some(slot)) = (
                    bake_subject(entry, state, flags, neighbour, &mut states, &mut offsets),
                    subjects.get_mut(state.index()),
                ) {
                    *slot = Some(subject);
                }
            }
        }
        Self {
            neighbours,
            subjects,
            states,
        }
    }

    pub fn initial_state(
        &self,
        state: BlockStateId,
        at: BlockPos,
        read: impl FnMut(BlockPos) -> Option<BlockStateId>,
    ) -> Option<BlockStateId> {
        let Some(subject) = self.subject(state) else {
            return Some(state);
        };
        self.eval_state(subject, at, DirectionSet::default(), read)
    }

    fn apply_update(
        &self,
        state: BlockStateId,
        at: BlockPos,
        from: Direction,
        neighbour_pos: BlockPos,
        neighbour_state: BlockStateId,
        mut read: impl FnMut(BlockPos) -> Option<BlockStateId>,
    ) -> Option<BlockStateId> {
        let subject = self.subject(state)?;
        let mut kept = DirectionSet::all();
        match subject.kind {
            SubjectKind::Wall if from != Direction::Down => kept.remove(from),
            SubjectKind::GateX if from.axis() == Axis::Z => {}
            SubjectKind::GateZ if from.axis() == Axis::X => {}
            SubjectKind::WoodenFence | SubjectKind::OtherFence | SubjectKind::PaneOrBars
                if !from.is_vertical() =>
            {
                kept.remove(from);
            }
            _ => return Some(state),
        }
        self.eval_state(subject, at, kept, |pos| {
            (pos == neighbour_pos)
                .then_some(neighbour_state)
                .or_else(|| read(pos))
        })
    }

    fn eval_state(
        &self,
        subject: Subject,
        at: BlockPos,
        kept: DirectionSet,
        mut read: impl FnMut(BlockPos) -> Option<BlockStateId>,
    ) -> Option<BlockStateId> {
        match subject.kind {
            SubjectKind::WoodenFence | SubjectKind::OtherFence | SubjectKind::PaneOrBars => {
                let mut mask = subject.value;
                for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
                    if !kept.contains(dir) {
                        let bit = 1u8 << i;
                        let n = self.neighbour(read(at + dir.normal())?);
                        mask = if connects(subject.kind, n, dir) {
                            mask | bit
                        } else {
                            mask & !bit
                        };
                    }
                }
                self.lookup(subject, mask)
            }
            SubjectKind::Wall => {
                let above = self.neighbour(read(at + Direction::Up.normal())?);
                let mut code = subject.value;
                for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
                    if !kept.contains(dir) {
                        let n = self.neighbour(read(at + dir.normal())?);
                        let height = if connects(subject.kind, n, dir) {
                            SideHeight::Low
                        } else {
                            SideHeight::None
                        };
                        code = set_wall_side(code, i, height);
                    }
                }
                for i in 0..4 {
                    if wall_side(code, i) != SideHeight::None {
                        code = set_wall_side(code, i, wall_height(above, i));
                    }
                }
                code = set_wall_up(code, wall_up(code, above));
                self.lookup(subject, code)
            }
            SubjectKind::GateX | SubjectKind::GateZ => {
                let sides = if matches!(subject.kind, SubjectKind::GateZ) {
                    [Direction::West, Direction::East]
                } else {
                    [Direction::North, Direction::South]
                };
                let mut in_wall = false;
                let mut unknown = false;
                for dir in sides {
                    match read(at + dir.normal()) {
                        Some(found) => in_wall |= self.neighbour(found).has(WALL),
                        None => unknown = true,
                    }
                }
                if unknown {
                    return None;
                }
                self.lookup(subject, u8::from(in_wall))
            }
        }
    }

    fn subject(&self, state: BlockStateId) -> Option<Subject> {
        self.subjects.get(state.index()).copied().flatten()
    }

    fn neighbour(&self, state: BlockStateId) -> Neighbour {
        self.neighbours
            .get(state.index())
            .copied()
            .unwrap_or_default()
    }

    fn lookup(&self, subject: Subject, code: u8) -> Option<BlockStateId> {
        self.states
            .get((subject.offset as usize).checked_add(usize::from(code))?)
            .copied()
    }
}

fn bake_block_bits(definitions: &BlockDefinitions, registries: &Registries) -> Vec<u32> {
    let mut bits = vec![0u32; definitions.blocks().len()];
    if let Some(block_tags) = registries.tags::<Block>() {
        for (key, flag) in TAG_BITS {
            if let Some(id) = block_tags.id(key) {
                for block in block_tags.members(id) {
                    if let Some(slot) = bits.get_mut(usize::from(block.number())) {
                        *slot |= flag;
                    }
                }
            }
        }
    }
    for (blocks, flag) in [(&PANES[..], PANE), (&EXCEPTED[..], EXCEPT)] {
        for block in blocks {
            if let Some(slot) = bits.get_mut(usize::from(block.id().number())) {
                *slot |= flag;
            }
        }
    }
    bits
}

fn normalize_block_flags(mut flags: u32) -> u32 {
    if flags & FENCE != 0 && flags & WOOD_FENCE == 0 {
        flags |= OTHER_FENCE;
    } else if flags & FENCE == 0 {
        flags &= !WOOD_FENCE;
    }
    flags
}

#[derive(Default)]
struct ShapeMasks {
    faces: Vec<Option<u32>>,
    lids: Vec<Option<u32>>,
    area: Vec<Rect>,
}

impl ShapeMasks {
    fn faces(&mut self, definitions: &BlockDefinitions, shape: ShapeId) -> u32 {
        let index = shape.0 as usize;
        if let Some(Some(mask)) = self.faces.get(index) {
            return *mask;
        }
        let aabbs = definitions.shape(shape);
        let mask = Direction::HORIZONTAL
            .into_iter()
            .enumerate()
            .filter(|(_, dir)| face_test::passes(aabbs, *dir, FaceTest::Full))
            .fold(0u32, |mask, (i, _)| mask | (1u32 << i));
        remember(&mut self.faces, index, mask);
        mask
    }

    fn lid(&mut self, definitions: &BlockDefinitions, shape: ShapeId) -> u32 {
        let index = shape.0 as usize;
        if let Some(Some(mask)) = self.lids.get(index) {
            return *mask;
        }
        let mask = face_test::covered_mask(
            definitions.shape(shape),
            Direction::Down,
            &LID_REGIONS,
            &mut self.area,
        ) << LID_SHIFT;
        remember(&mut self.lids, index, mask);
        mask
    }
}

fn remember(slots: &mut Vec<Option<u32>>, index: usize, mask: u32) {
    if slots.len() <= index {
        slots.resize(index + 1, None);
    }
    if let Some(slot) = slots.get_mut(index) {
        *slot = Some(mask);
    }
}

fn bake_neighbour(
    definitions: &BlockDefinitions,
    entry: &BlockEntry,
    state: BlockStateId,
    flags: u32,
    shapes: &mut ShapeMasks,
) -> Neighbour {
    let mut bits = flags & (POST_OVR | WOOD_FENCE | OTHER_FENCE | PANE | BARS | WALL);
    if flags & (EXCEPT | FENCE | GATE) == 0 {
        bits |= shapes.faces(definitions, definitions.support_shape(state));
    }
    let data = definitions.state(state);
    let lid = if flags & SIDE_OVR != 0 {
        data.selection_shape
    } else {
        data.collision_shape
    };
    bits |= shapes.lid(definitions, lid);
    if flags & WALL != 0 && bool_prop(entry, state, "up").unwrap_or(false) {
        bits |= WALL_UP;
    }
    if flags & GATE != 0
        && let Some(PropertyValue::Str(name)) = entry.value_of(state, "facing")
        && let Some(direction) = Direction::from_name(name)
    {
        match direction.axis() {
            Axis::X => bits |= GATE_X,
            Axis::Z => bits |= GATE_Z,
            Axis::Y => {}
        }
    }
    Neighbour(bits)
}

fn bake_subject(
    entry: &BlockEntry,
    state: BlockStateId,
    flags: u32,
    neighbour: Neighbour,
    states: &mut Vec<BlockStateId>,
    offsets: &mut [Option<u32>],
) -> Option<Subject> {
    if flags & WOOD_FENCE != 0 {
        bake_side(entry, state, SubjectKind::WoodenFence, states, offsets)
    } else if flags & OTHER_FENCE != 0 {
        bake_side(entry, state, SubjectKind::OtherFence, states, offsets)
    } else if flags & (PANE | BARS) != 0 {
        bake_side(entry, state, SubjectKind::PaneOrBars, states, offsets)
    } else if flags & WALL != 0 {
        bake_wall(entry, state, states, offsets)
    } else if neighbour.has(GATE_X | GATE_Z) {
        let in_wall = bool_prop(entry, state, "in_wall")?;
        let base = entry.with_text(state, "in_wall", "false")?;
        let offset = intern_table(base, states, offsets, |out| {
            out.push(base);
            out.push(entry.with_text(base, "in_wall", "true")?);
            Some(())
        })?;
        let kind = if neighbour.has(GATE_X) {
            SubjectKind::GateX
        } else {
            SubjectKind::GateZ
        };
        Some(Subject {
            kind,
            value: u8::from(in_wall),
            offset,
        })
    } else {
        None
    }
}

fn connects(kind: SubjectKind, n: Neighbour, side: Direction) -> bool {
    let face = n.face_full(side);
    match kind {
        SubjectKind::WoodenFence => n.has(WOOD_FENCE) || n.gate_across(side) || face,
        SubjectKind::OtherFence => n.has(OTHER_FENCE) || n.gate_across(side) || face,
        SubjectKind::PaneOrBars => n.has(PANE) || n.has(BARS) || n.has(WALL) || face,
        SubjectKind::Wall => {
            n.has(WALL) || n.has(PANE) || n.has(BARS) || n.gate_across(side) || face
        }
        _ => false,
    }
}

fn wall_height(above: Neighbour, i: usize) -> SideHeight {
    if above.lid_arm(i) {
        SideHeight::Tall
    } else {
        SideHeight::Low
    }
}

fn wall_up(code: u8, above: Neighbour) -> bool {
    if above.has(WALL_UP) {
        return true;
    }
    let connected = (0..4).fold(0u8, |m, i| {
        if wall_side(code, i) != SideHeight::None {
            m | (1 << i)
        } else {
            m
        }
    });
    if !matches!(connected, LINE_NS | LINE_EW | LINE_ALL) {
        return true;
    }
    let opp_tall = (wall_side(code, 0) == SideHeight::Tall
        && wall_side(code, 2) == SideHeight::Tall)
        || (wall_side(code, 1) == SideHeight::Tall && wall_side(code, 3) == SideHeight::Tall);
    if opp_tall {
        return false;
    }
    above.has(POST_OVR) || above.has(LID_POST)
}

fn wall_side(code: u8, i: usize) -> SideHeight {
    POW3.get(i).map_or(SideHeight::None, |pow| {
        SideHeight::from_code(((code % WALL_SIDES_TOTAL) / pow) % WALL_RADIX)
    })
}

fn set_wall_side(code: u8, i: usize, v: SideHeight) -> u8 {
    POW3.get(i).map_or(code, |pow| {
        code.wrapping_sub((wall_side(code, i) as u8).wrapping_mul(*pow))
            .wrapping_add((v as u8).wrapping_mul(*pow))
    })
}

fn set_wall_up(code: u8, up: bool) -> u8 {
    (code % WALL_SIDES_TOTAL).wrapping_add(if up { WALL_SIDES_TOTAL } else { 0 })
}

fn side_height_of(value: &PropertyValue) -> Option<SideHeight> {
    SideHeight::ALL
        .into_iter()
        .find(|side| value.renders_to(side.name()))
}

fn bool_prop(entry: &BlockEntry, state: BlockStateId, name: &str) -> Option<bool> {
    let value = entry.value_of(state, name)?;
    if value.renders_to("true") {
        Some(true)
    } else if value.renders_to("false") {
        Some(false)
    } else {
        None
    }
}

fn intern_table(
    base: BlockStateId,
    states: &mut Vec<BlockStateId>,
    offsets: &mut [Option<u32>],
    build: impl FnOnce(&mut Vec<BlockStateId>) -> Option<()>,
) -> Option<u32> {
    if let Some(existing) = offsets.get(base.index()).copied().flatten() {
        return Some(existing);
    }
    let start = states.len();
    let offset = u32::try_from(start).ok()?;
    if build(states).is_none() {
        states.truncate(start);
        return None;
    }
    *offsets.get_mut(base.index())? = Some(offset);
    Some(offset)
}

fn bake_side(
    entry: &BlockEntry,
    state: BlockStateId,
    kind: SubjectKind,
    states: &mut Vec<BlockStateId>,
    offsets: &mut [Option<u32>],
) -> Option<Subject> {
    let (mut mask, mut base) = (0u8, state);
    for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
        if bool_prop(entry, state, dir.name())? {
            mask |= 1u8 << i;
        }
        base = entry.with_text(base, dir.name(), "false")?;
    }
    let offset = intern_table(base, states, offsets, |out| {
        for bits in 0..16u8 {
            let mut next = base;
            for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
                let value = if bits & (1 << i) != 0 {
                    "true"
                } else {
                    "false"
                };
                next = entry.with_text(next, dir.name(), value)?;
            }
            out.push(next);
        }
        Some(())
    })?;
    Some(Subject {
        kind,
        value: mask,
        offset,
    })
}

fn bake_wall(
    entry: &BlockEntry,
    state: BlockStateId,
    states: &mut Vec<BlockStateId>,
    offsets: &mut [Option<u32>],
) -> Option<Subject> {
    let (mut code, mut base) = (0u8, state);
    for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
        let side = side_height_of(entry.value_of(state, dir.name())?)?;
        code = set_wall_side(code, i, side);
        base = entry.with_text(base, dir.name(), "none")?;
    }
    code = set_wall_up(code, bool_prop(entry, state, "up")?);
    base = entry.with_text(base, "up", "false")?;
    let offset = intern_table(base, states, offsets, |out| {
        for bits in 0..WALL_STATES {
            let mut next = base;
            for (i, dir) in Direction::HORIZONTAL.into_iter().enumerate() {
                next = entry.with_text(next, dir.name(), wall_side(bits, i).name())?;
            }
            let up = if bits >= WALL_SIDES_TOTAL {
                "true"
            } else {
                "false"
            };
            out.push(entry.with_text(next, "up", up)?);
        }
        Some(())
    })?;
    Some(Subject {
        kind: SubjectKind::Wall,
        value: code,
        offset,
    })
}
