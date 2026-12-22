use bevy::math::DVec3;
use bevy::prelude::*;
use mcrs_minecraft_attack_cooldown::AttackCounter;
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags, Blocks};
use mcrs_minecraft_block_break::{Dig, Miner, rate as break_rate};
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_client_connection::{ClientConnection, ClientNetworkSystems};
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_engine_bus::GameTime;
use mcrs_minecraft_engine_entity::Transform as PhysicsTransform;
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_visual::SyncedData;
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_item_equipment::{PiercingWeapon, Tool};
use mcrs_minecraft_item_shape::Holds;
use mcrs_minecraft_item_stack::{Kind, PatchEntry};
use mcrs_minecraft_player_motion_state::PlayerState;
use mcrs_minecraft_protocol::ConnectionState;
use mcrs_minecraft_protocol::{VarInt, WritePacket};
use mcrs_minecraft_protocol_field::player::PlayerAction;
use mcrs_minecraft_protocol_serverbound::serverbound::{
    ServerboundAttack, ServerboundPlayerAction, ServerboundPunch, ServerboundSpectatorAction,
};
use mcrs_minecraft_registries::{CurrentRegistries, Registries};
use mcrs_minecraft_volume::BlockVolume;
use mcrs_voxel::{BlockPos, BlockStateId};

use crate::attack_counter_plugin::{self, AttackCounterPlugin};
use crate::block_destructions::{self, BlockDestructions};
use mcrs_minecraft_client_column::AIR;
use mcrs_minecraft_client_column_cache::{BlockPredictions, ColumnStore};
use mcrs_minecraft_client_player::{LocalMotion, LocalPlayerTick, PermissionLevel};
use mcrs_minecraft_client_session::{
    JoinedGame, LocalPlayer, LocalPlayerSpawned, SessionSet, session_boundary,
};
use mcrs_minecraft_client_world::attack_input::AttackInput;
use mcrs_minecraft_client_world::block_target::{BlockHit, Reach, Target};
use mcrs_minecraft_client_world::frame_target::{Pickable, Targets, pick};
use mcrs_minecraft_client_world::hotbar_sync::SendSelectedSlot;
use mcrs_minecraft_client_world::scripted_input::ScriptedInput;
use mcrs_minecraft_client_world::{EyeInWater, EyeInWaterSystems, GuiTick};
use mcrs_minecraft_client_world_time::world_ticks_run;

const BREAK_DELAY: u8 = 5;
const MISS_COOLDOWN: u32 = 10;
const SCREEN_MISS_COOLDOWN: u32 = 10_000;

const OPERATOR_BLOCKS: [Block; 7] = [
    Block::CommandBlock,
    Block::ChainCommandBlock,
    Block::RepeatingCommandBlock,
    Block::StructureBlock,
    Block::Jigsaw,
    Block::TestBlock,
    Block::TestInstanceBlock,
];

pub struct BlockBreakingPlugin;

impl Plugin for BlockBreakingPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<AttackCounterPlugin>() {
            app.add_plugins(AttackCounterPlugin);
        }
        app.init_resource::<AttackInput>()
            .init_resource::<Attack>()
            .init_resource::<ScriptedInput>()
            .init_resource::<BlockDestructions>()
            .add_observer(block_destructions::on_block_destruction)
            .add_observer(reset_on_respawn)
            .add_systems(
                Update,
                (
                    reset_on_mode_or_abilities_change.after(ClientNetworkSystems::Receive),
                    reset_on_session_clear
                        .in_set(SessionSet::Clear)
                        .run_if(session_boundary),
                ),
            )
            .add_systems(
                FixedUpdate,
                (
                    attack
                        .after(SendSelectedSlot)
                        .after(EyeInWaterSystems)
                        .before(LocalPlayerTick),
                    block_destructions::expire_destructions
                        .run_if(world_ticks_run)
                        .run_if(block_destructions::has_destructions)
                        .after(attack),
                ),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outgoing {
    Start {
        pos: BlockPos,
        face: Direction,
        sequence: i32,
    },
    ChangeDirection {
        pos: BlockPos,
        face: Direction,
    },
    Abort {
        pos: BlockPos,
        face: Direction,
    },
    Finish {
        pos: BlockPos,
        face: Direction,
        sequence: i32,
    },
    Attack(Entity),
    Spectate(Option<Entity>),
    Punch,
    Stab,
}

pub trait BreakWorld {
    fn is_air(&self, pos: BlockPos) -> bool;

    fn next_sequence(&mut self) -> i32;

    fn predict_break(&mut self, pos: BlockPos) -> i32;

    fn send(&mut self, packet: Outgoing);

    fn break_progress(&self, _pos: BlockPos) -> f32 {
        0.0
    }

    fn main_hand(&self) -> Option<(Kind, &[PatchEntry])> {
        None
    }

    fn can_destroy_in_creative(&self) -> bool {
        true
    }

    fn set_local_crack(&mut self, _pos: BlockPos, _stage: u8) {}

    fn clear_local_crack(&mut self) {}

    fn holds_piercing_weapon(&self) -> bool {
        false
    }

    fn uses_item(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SurvivalBreak {
    pos: BlockPos,
    face: Direction,
    progress: f32,
    active: bool,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Attack {
    break_delay: u8,
    miss_cooldown: u32,
    current: Option<SurvivalBreak>,
    current_item: Option<Kind>,
    current_patch: Vec<PatchEntry>,
}

impl Attack {
    pub fn tick<W: BreakWorld>(
        &mut self,
        input: AttackInput,
        target: Option<Target>,
        mode: GameMode,
        creative: bool,
        world: &mut W,
    ) {
        if input.screen_open {
            self.miss_cooldown = SCREEN_MISS_COOLDOWN;
            self.stop_break(world);
            return;
        }
        let mut broke_at_once = false;
        for _ in 0..input.presses {
            broke_at_once |= self.press(target, mode, creative, world);
        }
        if input.down && !broke_at_once {
            if self.miss_cooldown == 0 {
                self.hold(target, mode, creative, world);
            } else if !matches!(target, Some(Target::Block(_))) {
                self.stop_break(world);
            }
        } else {
            self.miss_cooldown = 0;
            self.stop_break(world);
        }
        self.miss_cooldown = self.miss_cooldown.saturating_sub(1);
    }

    pub(crate) fn has_active(&self) -> bool {
        self.current.as_ref().is_some_and(|cur| cur.active)
    }

    pub(crate) fn abort_active(&mut self) -> Option<BlockPos> {
        let current = self.current.take()?;
        self.set_item(None);
        current.active.then_some(current.pos)
    }

    fn same_item(&self, hand: Option<(Kind, &[PatchEntry])>) -> bool {
        match (self.current_item, hand) {
            (Some(kind), Some((hand_kind, patch))) => {
                kind == hand_kind && self.current_patch.as_slice() == patch
            }
            (None, None) => true,
            _ => false,
        }
    }

    fn set_item(&mut self, hand: Option<(Kind, &[PatchEntry])>) {
        if let Some((kind, patch)) = hand {
            self.current_item = Some(kind);
            self.current_patch.clear();
            self.current_patch.extend_from_slice(patch);
        } else {
            self.current_item = None;
            self.current_patch.clear();
        }
    }

    fn press<W: BreakWorld>(
        &mut self,
        target: Option<Target>,
        mode: GameMode,
        creative: bool,
        world: &mut W,
    ) -> bool {
        if self.miss_cooldown > 0 || world.uses_item() {
            return false;
        }
        if mode == GameMode::Spectator {
            world.send(Outgoing::Spectate(match target {
                Some(Target::Entity(hit)) => Some(hit.entity),
                _ => None,
            }));
            return false;
        }
        if world.holds_piercing_weapon() {
            world.send(Outgoing::Stab);
            return false;
        }
        let mut broke_at_once = false;
        match target {
            Some(Target::Entity(hit)) => world.send(Outgoing::Attack(hit.entity)),
            Some(Target::Block(hit)) if !world.is_air(hit.pos) => {
                if creative {
                    self.start_creative(hit, world);
                } else if mode == GameMode::Survival {
                    self.start_survival(hit, world);
                }
                broke_at_once = world.is_air(hit.pos);
            }
            _ if mode != GameMode::Creative => self.miss_cooldown = MISS_COOLDOWN,
            _ => {}
        }
        world.send(Outgoing::Punch);
        broke_at_once
    }

    fn hold<W: BreakWorld>(
        &mut self,
        target: Option<Target>,
        mode: GameMode,
        creative: bool,
        world: &mut W,
    ) {
        if world.uses_item() || world.holds_piercing_weapon() {
            return;
        }
        let Some(Target::Block(hit)) = target else {
            self.stop_break(world);
            return;
        };
        if world.is_air(hit.pos) {
            return;
        }
        if creative {
            if self.break_delay > 0 {
                self.break_delay -= 1;
            } else {
                self.start_creative(hit, world);
            }
            world.send(Outgoing::Punch);
        } else if mode == GameMode::Survival {
            self.continue_survival(hit, world);
        }
    }

    fn start_creative<W: BreakWorld>(&mut self, hit: BlockHit, world: &mut W) {
        let sequence = if world.can_destroy_in_creative() {
            world.predict_break(hit.pos)
        } else {
            world.next_sequence()
        };
        world.send(Outgoing::Start {
            pos: hit.pos,
            face: hit.face,
            sequence,
        });
        self.break_delay = BREAK_DELAY;
    }

    fn start_survival<W: BreakWorld>(&mut self, hit: BlockHit, world: &mut W) {
        let same_item = self.same_item(world.main_hand());
        if let Some(prev) = self.current
            && prev.active
            && (prev.pos != hit.pos || !same_item)
        {
            world.clear_local_crack();
            world.send(Outgoing::Abort {
                pos: prev.pos,
                face: hit.face,
            });
        }
        let rate = world.break_progress(hit.pos);
        if rate >= 1.0 {
            let sequence = world.predict_break(hit.pos);
            self.current = None;
            self.set_item(None);
            world.clear_local_crack();
            world.send(Outgoing::Start {
                pos: hit.pos,
                face: hit.face,
                sequence,
            });
        } else {
            self.set_item(world.main_hand());
            let sequence = world.next_sequence();
            self.current = Some(SurvivalBreak {
                pos: hit.pos,
                face: hit.face,
                progress: 0.0,
                active: true,
            });
            world.send(Outgoing::Start {
                pos: hit.pos,
                face: hit.face,
                sequence,
            });
        }
    }

    fn continue_survival<W: BreakWorld>(&mut self, hit: BlockHit, world: &mut W) {
        if self.break_delay > 0 {
            self.break_delay -= 1;
            world.send(Outgoing::Punch);
            return;
        }
        let hand = world.main_hand();
        if !matches!(self.current, Some(cur) if cur.pos == hit.pos) || !self.same_item(hand) {
            self.start_survival(hit, world);
            world.send(Outgoing::Punch);
            return;
        }
        let rate = world.break_progress(hit.pos);
        let Some(cur) = self.current.as_mut() else {
            return;
        };
        cur.progress += rate;
        cur.active = true;
        if cur.progress >= 1.0 {
            let pos = cur.pos;
            let face = cur.face;
            cur.active = false;
            cur.progress = 0.0;
            self.break_delay = BREAK_DELAY;
            world.clear_local_crack();
            let sequence = world.predict_break(pos);
            world.send(Outgoing::Finish {
                pos,
                face,
                sequence,
            });
            world.send(Outgoing::Punch);
            return;
        }
        if cur.face != hit.face {
            cur.face = hit.face;
            world.send(Outgoing::ChangeDirection {
                pos: cur.pos,
                face: hit.face,
            });
        }
        if cur.progress > 0.0 {
            world.set_local_crack(cur.pos, Dig::stage_of(cur.progress));
        }
        world.send(Outgoing::Punch);
    }

    fn stop_break<W: BreakWorld>(&mut self, world: &mut W) {
        if let Some(cur) = self.current.take()
            && cur.active
        {
            world.clear_local_crack();
            world.send(Outgoing::Abort {
                pos: cur.pos,
                face: Direction::Down,
            });
        }
        self.set_item(None);
    }
}

fn broken_state(blocks: &BlockDefinitions, old: BlockStateId) -> BlockStateId {
    match blocks.state(old).fluid {
        Some(fluid) if fluid.fluid == Fluid::Water.id() => {
            blocks.default_state_of(Block::Water.id())
        }
        _ => AIR,
    }
}

fn knock_back_attacker(attacker: &mut PlayerState, attack_knockback: f32) {
    let sprint = if attacker.sprint0 { 0.5 } else { 0.0 };
    if attack_knockback / 2.0 + sprint > 0.0 {
        attacker.body.velocity *= DVec3::new(0.6, 1.0, 0.6);
        attacker.sprint0 = false;
    }
}

fn is_operator_block(blocks: &BlockDefinitions, state: BlockStateId) -> bool {
    blocks.block_index(state).is_some_and(|block| {
        OPERATOR_BLOCKS
            .iter()
            .any(|operator| operator.id() == block)
    })
}

enum ClearCracks {
    Local,
    All,
}

fn reset_break(
    mut attack: ResMut<Attack>,
    mut destructions: ResMut<BlockDestructions>,
    scope: ClearCracks,
) {
    attack.set_if_neq(Attack::default());
    match scope {
        ClearCracks::All => {
            if !destructions.is_empty() {
                destructions.clear();
            }
        }
        ClearCracks::Local => {
            if destructions.has_local() {
                destructions.clear_local();
            }
        }
    }
}

pub(crate) fn abort_for_teleport(
    connection: &mut ClientConnection,
    state: ConnectionState,
    attack: Option<&mut Attack>,
    destructions: Option<&mut BlockDestructions>,
) {
    let Some(attack) = attack else {
        return;
    };
    if !attack.has_active() {
        return;
    }
    let Some(pos) = attack.abort_active() else {
        return;
    };
    if let Some(destructions) = destructions
        && destructions.has_local()
    {
        destructions.clear_local();
    }
    if state == ConnectionState::Game {
        connection.write_packet(&ServerboundPlayerAction {
            action: PlayerAction::AbortDestroyBlock,
            pos,
            direction: Direction::Down,
            sequence: VarInt(0),
        });
    }
}

fn reset_on_respawn(
    _event: On<LocalPlayerSpawned>,
    attack: ResMut<Attack>,
    destructions: ResMut<BlockDestructions>,
) {
    reset_break(attack, destructions, ClearCracks::All);
}

fn reset_on_mode_or_abilities_change(
    players: Populated<
        (Option<&PlayerGameMode>, Option<&Abilities>),
        (
            With<LocalPlayer>,
            Or<(Changed<PlayerGameMode>, Changed<Abilities>)>,
        ),
    >,
    attack: ResMut<Attack>,
    destructions: ResMut<BlockDestructions>,
) {
    if players.iter().any(|(mode, abilities)| {
        mode.is_some_and(|mode| mode.0 != GameMode::Survival)
            || abilities.is_some_and(|abilities| abilities.instant_build)
    }) {
        reset_break(attack, destructions, ClearCracks::Local);
    }
}

fn reset_on_session_clear(attack: ResMut<Attack>, destructions: ResMut<BlockDestructions>) {
    reset_break(attack, destructions, ClearCracks::All);
}

struct ClientWorld<'a, 'w, 's> {
    targets: &'a Query<'w, 's, Targets, Pickable>,
    attacker: Option<Mut<'a, LocalMotion>>,
    attack_knockback: f32,
    mining_efficiency: f32,
    block_break_speed: f32,
    submerged_mining_speed: f32,
    on_ground: bool,
    eyes_in_water: bool,
    counter: Option<Mut<'a, AttackCounter>>,
    tick: Option<&'a GuiTick>,
    store: Mut<'a, ColumnStore>,
    predictions: Mut<'a, BlockPredictions>,
    destructions: ResMut<'w, BlockDestructions>,
    local_player_id: Option<i32>,
    world_time: i64,
    blocks: &'a BlockDefinitions,
    registries: Option<&'a Registries>,
    connection: &'a mut ClientConnection,
    permission: PermissionLevel,
    hand_item: Option<(Kind, &'a [PatchEntry])>,
    hand_entity: Option<Entity>,
    stacks: Option<&'a Stacks<'w, 's>>,
    piercing: bool,
    using_item: bool,
}

impl BreakWorld for ClientWorld<'_, '_, '_> {
    fn is_air(&self, pos: BlockPos) -> bool {
        self.store.block_or_air(pos) == AIR
    }

    fn next_sequence(&mut self) -> i32 {
        self.predictions.next_sequence()
    }

    fn predict_break(&mut self, pos: BlockPos) -> i32 {
        let sequence = self.predictions.next_sequence();
        let Ok(old) = self.store.block(pos) else {
            return sequence;
        };
        let refused =
            is_operator_block(self.blocks, old) && self.permission < PermissionLevel::GAMEMASTERS;
        if old == AIR || refused {
            return sequence;
        }
        if let Some(replaced) = self.store.set_block(pos, broken_state(self.blocks, old)) {
            self.predictions.record(sequence, pos, replaced);
        }
        sequence
    }

    fn break_progress(&self, pos: BlockPos) -> f32 {
        let Ok(state) = self.store.block(pos) else {
            return 0.0;
        };
        let data = self.blocks.state(state);
        let block_id = self.blocks.block_index(state);
        let (item_speed, tool_harvests) = self
            .with_held_tool(|tool| {
                let Some(block_id) = block_id else {
                    return (tool.default_mining_speed, false);
                };
                let tags = self.registries.and_then(Registries::tags::<Block>);
                let in_tag = |index| {
                    tags.as_ref()
                        .is_some_and(|tags| tags.contains_at(index, block_id))
                };
                tool.mining_stats(block_id.index(), in_tag)
            })
            .unwrap_or((1.0, false));
        let requires_tool = data
            .flags
            .contains(BlockStateFlags::REQUIRES_CORRECT_TOOL_FOR_DROPS);
        let harvests = !requires_tool || tool_harvests;
        let miner = Miner {
            item_speed,
            harvests,
            mining_efficiency: self.mining_efficiency,
            block_break_speed: self.block_break_speed,
            submerged_mining_speed: self.submerged_mining_speed,
            on_ground: self.on_ground,
            eyes_in_water: self.eyes_in_water,
        };
        break_rate(data.hardness, &miner)
    }

    fn main_hand(&self) -> Option<(Kind, &[PatchEntry])> {
        self.hand_item
    }

    fn can_destroy_in_creative(&self) -> bool {
        self.with_held_tool(|tool| tool.can_destroy_blocks_in_creative)
            .unwrap_or(true)
    }

    fn set_local_crack(&mut self, pos: BlockPos, stage: u8) {
        if let Some(player_id) = self.local_player_id {
            self.destructions
                .set_local(player_id, pos, stage, self.world_time);
        }
    }

    fn clear_local_crack(&mut self) {
        if self.destructions.has_local() {
            self.destructions.clear_local();
        }
    }

    fn holds_piercing_weapon(&self) -> bool {
        self.piercing
    }

    fn uses_item(&self) -> bool {
        self.using_item
    }

    fn send(&mut self, packet: Outgoing) {
        match packet {
            Outgoing::Start {
                pos,
                face,
                sequence,
            } => self.connection.write_packet(&ServerboundPlayerAction {
                action: PlayerAction::StartDestroyBlock,
                pos,
                direction: face,
                sequence: VarInt(sequence),
            }),
            Outgoing::ChangeDirection { pos, face } => {
                self.connection.write_packet(&ServerboundPlayerAction {
                    action: PlayerAction::ChangeDestroyDirection,
                    pos,
                    direction: face,
                    sequence: VarInt(0),
                });
            }
            Outgoing::Abort { pos, face } => {
                self.connection.write_packet(&ServerboundPlayerAction {
                    action: PlayerAction::AbortDestroyBlock,
                    pos,
                    direction: face,
                    sequence: VarInt(0),
                });
            }
            Outgoing::Finish {
                pos,
                face,
                sequence,
            } => self.connection.write_packet(&ServerboundPlayerAction {
                action: PlayerAction::StopDestroyBlock,
                pos,
                direction: face,
                sequence: VarInt(sequence),
            }),
            Outgoing::Stab => self.connection.write_packet(&ServerboundPlayerAction {
                action: PlayerAction::Stab,
                pos: BlockPos::new(0, 0, 0),
                direction: Direction::Down,
                sequence: VarInt(0),
            }),
            Outgoing::Attack(entity) => {
                let Ok((_, target, ..)) = self.targets.get(entity) else {
                    return;
                };
                self.connection.write_packet(&ServerboundAttack {
                    entity_id: VarInt(target.network_id),
                });
                self.reset_counter();
                if target.kind == EntityType::Player
                    && let Some(attacker) = self.attacker.as_mut()
                {
                    knock_back_attacker(&mut attacker.0, self.attack_knockback);
                }
            }
            Outgoing::Spectate(entity) => {
                let target = match entity {
                    None => 0,
                    Some(entity) => match self.targets.get(entity) {
                        Ok((_, target, ..)) => target.network_id.saturating_add(1),
                        Err(_) => return,
                    },
                };
                self.connection.write_packet(&ServerboundSpectatorAction {
                    target: VarInt(target),
                });
            }
            Outgoing::Punch => {
                self.connection.write_packet(&ServerboundPunch);
                self.reset_counter();
            }
        }
    }
}

impl ClientWorld<'_, '_, '_> {
    fn reset_counter(&mut self) {
        if let Some(counter) = self.counter.as_mut() {
            attack_counter_plugin::reset(counter.reborrow(), self.tick);
        }
    }

    fn with_held_tool<R>(&self, read: impl FnOnce(Tool<'_>) -> R) -> Option<R> {
        let entity = self.hand_entity?;
        let view = self.stacks?.view(entity)?;
        let tool: Tool<'_> = view.get()?;
        Some(read(tool))
    }
}

fn attr_or(attributes: Option<&Attributes>, attribute: Attribute, fallback: f32) -> f32 {
    attributes
        .and_then(|attributes| attributes.instances().value(attribute))
        .map_or(fallback, |value| value as f32)
}

fn attack(
    mut input: ResMut<AttackInput>,
    mut attack: ResMut<Attack>,
    scripted: Res<ScriptedInput>,
    player: Single<
        (
            &PhysicsTransform,
            Option<&mut LocalMotion>,
            Option<&Attributes>,
            Option<&PlayerGameMode>,
            Option<&Abilities>,
            Option<&PermissionLevel>,
            Option<&mut AttackCounter>,
            Option<&Slots>,
            Option<&Selected>,
            Option<&SyncedData>,
            Option<&EyeInWater>,
        ),
        With<LocalPlayer>,
    >,
    stacks: Option<Stacks>,
    tick: Option<Res<GuiTick>>,
    connection: Option<Single<(&mut ClientConnection, &ConnectionState, Option<&JoinedGame>)>>,
    blocks: Option<Res<Blocks>>,
    store: Option<ResMut<ColumnStore>>,
    predictions: Option<ResMut<BlockPredictions>>,
    destructions: ResMut<BlockDestructions>,
    registries: Option<Res<CurrentRegistries>>,
    game_time: Option<Res<GameTime>>,
    targets: Query<Targets, Pickable>,
) {
    let input = if input.presses != 0 {
        input.take()
    } else {
        *input
    }
    .with(scripted.attack);
    let (
        transform,
        motion,
        attributes,
        mode,
        abilities,
        permission,
        counter,
        slots,
        selected,
        synced,
        eye_in_water,
    ) = player.into_inner();
    let (Some(reach), Some(connection), Some(mode), Some(blocks), Some(store), Some(predictions)) = (
        attributes
            .map(Attributes::instances)
            .and_then(Reach::from_instances),
        connection,
        mode,
        blocks,
        store,
        predictions,
    ) else {
        return;
    };
    let (mut connection, state, joined) = connection.into_inner();
    if *state != ConnectionState::Game {
        return;
    }
    let target = pick(
        transform,
        motion.as_deref(),
        reach,
        &blocks,
        &store,
        &targets,
    );
    let on_ground = motion
        .as_deref()
        .is_none_or(|motion| motion.0.body.flags.on_ground);
    let eyes_in_water = eye_in_water.is_some_and(|eye| eye.0);
    let hand_entity = slots
        .zip(selected)
        .and_then(|(slots, selected)| slots.get(usize::from(selected.0)));
    let hand_view = hand_entity.and_then(|entity| stacks.as_ref()?.view(entity));
    let hand_item = hand_view.as_ref().map(|view| (view.kind(), view.patch()));
    let piercing = hand_view.as_ref().is_some_and(|view| {
        let piercing: Option<PiercingWeapon> = view.get();
        piercing.is_some()
    });
    let creative = abilities.map_or(mode.0 == GameMode::Creative, |abilities| {
        abilities.instant_build
    });
    let mut world = ClientWorld {
        targets: &targets,
        attacker: motion,
        attack_knockback: attr_or(attributes, Attribute::AttackKnockback, 0.0),
        mining_efficiency: attr_or(attributes, Attribute::MiningEfficiency, 0.0),
        block_break_speed: attr_or(attributes, Attribute::BlockBreakSpeed, 1.0),
        submerged_mining_speed: attr_or(attributes, Attribute::SubmergedMiningSpeed, 0.2),
        on_ground,
        eyes_in_water,
        counter,
        tick: tick.as_deref(),
        store: store.into(),
        predictions: predictions.into(),
        destructions,
        local_player_id: joined.map(|joined| joined.player_id),
        world_time: game_time.map_or(0, |time| time.0),
        blocks: &blocks,
        registries: registries.as_deref().map(|registries| &**registries),
        connection: &mut connection,
        permission: permission.copied().unwrap_or_default(),
        hand_item,
        hand_entity,
        stacks: stacks.as_ref(),
        piercing,
        using_item: synced.is_some_and(SyncedData::is_using_item),
    };
    attack.tick(input, target, mode.0, creative, &mut world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_client_world::block_target::EntityHit;
    use std::collections::{HashMap, HashSet};

    const STONE: BlockPos = BlockPos::new(0, 0, 0);
    const OTHER: BlockPos = BlockPos::new(1, 0, 0);

    #[derive(Default)]
    struct Fake {
        solid: HashSet<BlockPos>,
        rates: HashMap<BlockPos, f32>,
        stays: bool,
        can_destroy_creative: Option<bool>,
        hand: Option<(Kind, Vec<PatchEntry>)>,
        piercing: bool,
        using_item: bool,
        sequence: i32,
        crack: Option<(BlockPos, u8)>,
        sent: Vec<Outgoing>,
    }

    impl BreakWorld for Fake {
        fn is_air(&self, pos: BlockPos) -> bool {
            !self.solid.contains(&pos)
        }

        fn next_sequence(&mut self) -> i32 {
            self.sequence += 1;
            self.sequence
        }

        fn predict_break(&mut self, pos: BlockPos) -> i32 {
            if !self.stays {
                self.solid.remove(&pos);
            }
            self.sequence += 1;
            self.sequence
        }

        fn send(&mut self, packet: Outgoing) {
            self.sent.push(packet);
        }

        fn break_progress(&self, pos: BlockPos) -> f32 {
            self.rates.get(&pos).copied().unwrap_or(0.0)
        }

        fn main_hand(&self) -> Option<(Kind, &[PatchEntry])> {
            self.hand
                .as_ref()
                .map(|(kind, patch)| (*kind, patch.as_slice()))
        }

        fn can_destroy_in_creative(&self) -> bool {
            self.can_destroy_creative.unwrap_or(true)
        }

        fn set_local_crack(&mut self, pos: BlockPos, stage: u8) {
            self.crack = Some((pos, stage));
        }

        fn clear_local_crack(&mut self) {
            self.crack = None;
        }

        fn holds_piercing_weapon(&self) -> bool {
            self.piercing
        }

        fn uses_item(&self) -> bool {
            self.using_item
        }
    }

    impl Fake {
        fn with(solid: &[BlockPos], stays: bool) -> Fake {
            Fake {
                solid: solid.iter().copied().collect(),
                stays,
                ..Fake::default()
            }
        }

        fn take(&mut self) -> Vec<Outgoing> {
            std::mem::take(&mut self.sent)
        }
    }

    fn hit(pos: BlockPos) -> Option<Target> {
        hit_face(pos, Direction::Up)
    }

    fn hit_face(pos: BlockPos, face: Direction) -> Option<Target> {
        Some(Target::Block(BlockHit {
            pos,
            face,
            point: pos.as_ivec3().as_dvec3(),
        }))
    }

    fn press() -> AttackInput {
        AttackInput {
            presses: 1,
            down: true,
            screen_open: false,
        }
    }

    fn hold() -> AttackInput {
        AttackInput {
            presses: 0,
            ..press()
        }
    }

    fn start(pos: BlockPos, sequence: i32) -> Outgoing {
        Outgoing::Start {
            pos,
            face: Direction::Up,
            sequence,
        }
    }

    fn finish(pos: BlockPos, sequence: i32) -> Outgoing {
        Outgoing::Finish {
            pos,
            face: Direction::Up,
            sequence,
        }
    }

    fn start_ticks(stays: bool) -> Vec<usize> {
        let mut world = Fake::with(&[STONE], stays);
        let mut attack = Attack::default();
        let mut ticks = Vec::new();
        for tick in 0..13 {
            let input = if tick == 0 { press() } else { hold() };
            world.solid.insert(STONE);
            attack.tick(input, hit(STONE), GameMode::Creative, true, &mut world);
            if world
                .take()
                .iter()
                .any(|packet| matches!(packet, Outgoing::Start { .. }))
            {
                ticks.push(tick);
            }
        }
        ticks
    }

    #[test]
    fn cbk_inp_003_a_press_and_a_hold_do_nothing_while_the_player_uses_an_item() {
        for (input, mode, creative) in [
            (press(), GameMode::Survival, false),
            (press(), GameMode::Creative, true),
            (hold(), GameMode::Creative, true),
        ] {
            let mut world = Fake::with(&[STONE], false);
            world.using_item = true;
            Attack::default().tick(input, hit(STONE), mode, creative, &mut world);
            assert_eq!(world.take(), [], "{input:?} in {mode:?}");
            assert!(world.solid.contains(&STONE));
        }
    }

    #[test]
    fn cbk_cre_004_a_hold_starts_a_break_every_six_ticks() {
        assert_eq!(start_ticks(false), [0, 6, 12]);
    }

    #[test]
    fn cbk_cre_004_a_press_that_leaves_a_block_makes_the_first_interval_five_ticks() {
        assert_eq!(start_ticks(true), [0, 5, 11]);
    }

    #[test]
    fn cbk_cre_004_tool_blocking_creative_break_sends_start_without_local_break() {
        let mut world = Fake::with(&[STONE], false);
        world.can_destroy_creative = Some(false);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(
            world.take(),
            [start(STONE, 1), Outgoing::Punch, Outgoing::Punch]
        );
        assert!(world.solid.contains(&STONE));
    }

    #[test]
    fn cbk_inp_001_creative_flag_controls_breaking_while_mode_controls_miss_cooldown() {
        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        attack.tick(press(), None, GameMode::Survival, true, &mut world);
        assert_eq!(world.take(), [Outgoing::Punch]);
        attack.tick(press(), hit(STONE), GameMode::Survival, true, &mut world);
        assert_eq!(world.take(), []);
        assert!(world.solid.contains(&STONE));

        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, true, &mut world);
        assert_eq!(world.take(), [start(STONE, 1), Outgoing::Punch]);
        assert!(!world.solid.contains(&STONE));
    }

    #[test]
    fn cbk_cre_001_a_press_sends_the_start_and_then_the_punch() {
        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(world.take(), [start(STONE, 1), Outgoing::Punch]);

        let mut stays = Fake::with(&[STONE], true);
        Attack::default().tick(press(), hit(STONE), GameMode::Creative, true, &mut stays);
        assert_eq!(
            stays.take(),
            [start(STONE, 1), Outgoing::Punch, Outgoing::Punch]
        );
    }

    #[test]
    fn cbk_inp_005_a_piercing_weapon_stabs_and_neither_breaks_nor_punches() {
        let mut world = Fake::with(&[STONE], false);
        world.piercing = true;
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        attack.tick(hold(), hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(world.take(), vec![Outgoing::Stab]);
        assert!(!world.is_air(STONE));
    }

    #[test]
    fn cbk_cre_003_a_miss_does_not_count_down_the_break_delay() {
        let mut world = Fake::with(&[STONE, OTHER], false);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        world.take();
        for _ in 0..10 {
            attack.tick(hold(), None, GameMode::Creative, true, &mut world);
        }
        assert_eq!(world.take(), []);
        for _ in 0..5 {
            attack.tick(hold(), hit(OTHER), GameMode::Creative, true, &mut world);
        }
        assert_eq!(world.take(), [Outgoing::Punch; 5]);
        attack.tick(hold(), hit(OTHER), GameMode::Creative, true, &mut world);
        assert_eq!(world.take(), [start(OTHER, 2), Outgoing::Punch]);
    }

    #[test]
    fn cbk_cre_007_a_second_press_on_the_broken_block_only_swings() {
        let mut world = Fake::with(&[STONE], false);
        let input = AttackInput {
            presses: 2,
            ..press()
        };
        Attack::default().tick(input, hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(
            world.take(),
            [start(STONE, 1), Outgoing::Punch, Outgoing::Punch]
        );
    }

    #[test]
    fn cbk_inp_008_a_spectator_press_sends_only_the_spectator_action() {
        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        let pig = Some(Target::Entity(EntityHit {
            entity: Entity::PLACEHOLDER,
            point: DVec3::ZERO,
        }));
        attack.tick(press(), pig, GameMode::Spectator, false, &mut world);
        attack.tick(press(), hit(STONE), GameMode::Spectator, false, &mut world);
        attack.tick(press(), None, GameMode::Spectator, false, &mut world);
        attack.tick(hold(), pig, GameMode::Spectator, false, &mut world);
        assert_eq!(
            world.take(),
            [
                Outgoing::Spectate(Some(Entity::PLACEHOLDER)),
                Outgoing::Spectate(None),
                Outgoing::Spectate(None),
            ]
        );
    }

    #[test]
    fn cbk_inp_004_a_press_on_an_entity_attacks_it_and_swings_and_the_hold_does_not_repeat() {
        let mut world = Fake::default();
        let mut attack = Attack::default();
        let pig = Some(Target::Entity(EntityHit {
            entity: Entity::PLACEHOLDER,
            point: DVec3::ZERO,
        }));
        let attacked = [Outgoing::Attack(Entity::PLACEHOLDER), Outgoing::Punch];
        attack.tick(press(), pig, GameMode::Survival, false, &mut world);
        attack.tick(hold(), pig, GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), attacked);
        attack.tick(press(), pig, GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), attacked);
    }

    #[test]
    fn cbk_inp_009_adventure_press_only_punches() {
        let mut world = Fake::with(&[STONE], false);
        world.rates.insert(STONE, 1.0);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Adventure, false, &mut world);
        assert_eq!(world.take(), [Outgoing::Punch]);
        assert!(world.solid.contains(&STONE));
    }

    #[test]
    fn cbk_srv_001_instant_survival_break_breaks_on_press_without_hold() {
        let mut world = Fake::with(&[STONE], false);
        world.rates.insert(STONE, 1.0);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), [start(STONE, 1), Outgoing::Punch]);
        assert!(!world.solid.contains(&STONE));
        assert_eq!(world.crack, None);
    }

    #[test]
    fn cbk_srv_002_004_005_007_full_survival_dig_face_change_crack_finish_and_delay() {
        let mut world = Fake::with(&[STONE, OTHER], false);
        world.rates.insert(STONE, 0.35);
        world.rates.insert(OTHER, 0.5);
        let mut attack = Attack::default();

        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(
            world.take(),
            [start(STONE, 1), Outgoing::Punch, Outgoing::Punch]
        );
        assert_eq!(world.crack, Some((STONE, 3)));

        attack.tick(
            hold(),
            hit_face(STONE, Direction::North),
            GameMode::Survival,
            false,
            &mut world,
        );
        assert_eq!(
            world.take(),
            [
                Outgoing::ChangeDirection {
                    pos: STONE,
                    face: Direction::North,
                },
                Outgoing::Punch,
            ]
        );
        assert_eq!(world.crack, Some((STONE, 7)));

        attack.tick(
            hold(),
            hit_face(STONE, Direction::North),
            GameMode::Survival,
            false,
            &mut world,
        );
        assert_eq!(
            world.take(),
            [
                Outgoing::Finish {
                    pos: STONE,
                    face: Direction::North,
                    sequence: 2,
                },
                Outgoing::Punch,
            ]
        );
        assert!(!world.solid.contains(&STONE));
        assert_eq!(world.crack, None);

        for _ in 0..5 {
            attack.tick(hold(), hit(OTHER), GameMode::Survival, false, &mut world);
        }
        assert_eq!(world.take(), [Outgoing::Punch; 5]);

        attack.tick(hold(), hit(OTHER), GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), [start(OTHER, 3), Outgoing::Punch]);
        assert_eq!(world.crack, None);
    }

    #[test]
    fn cbk_srv_001_switching_target_or_item_aborts_previous_and_starts_new() {
        let mut world = Fake::with(&[STONE, OTHER], false);
        world.rates.insert(STONE, 0.2);
        world.rates.insert(OTHER, 0.2);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        world.take();

        attack.tick(
            hold(),
            hit_face(OTHER, Direction::East),
            GameMode::Survival,
            false,
            &mut world,
        );
        assert_eq!(
            world.take(),
            [
                Outgoing::Abort {
                    pos: STONE,
                    face: Direction::East,
                },
                Outgoing::Start {
                    pos: OTHER,
                    face: Direction::East,
                    sequence: 2,
                },
                Outgoing::Punch,
            ]
        );

        world.hand = Some((Kind(1), Vec::new()));
        attack.tick(
            hold(),
            hit_face(OTHER, Direction::East),
            GameMode::Survival,
            false,
            &mut world,
        );
        assert_eq!(
            world.take(),
            [
                Outgoing::Abort {
                    pos: OTHER,
                    face: Direction::East,
                },
                Outgoing::Start {
                    pos: OTHER,
                    face: Direction::East,
                    sequence: 3,
                },
                Outgoing::Punch,
            ]
        );
    }

    #[test]
    fn cbk_srv_002_cu6_hold_on_restored_block_continues_without_new_start() {
        let mut world = Fake::with(&[STONE], true);
        world.rates.insert(STONE, 0.6);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        attack.tick(hold(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(
            world.take(),
            [
                start(STONE, 1),
                Outgoing::Punch,
                Outgoing::Punch,
                finish(STONE, 2),
                Outgoing::Punch,
            ]
        );
        for _ in 0..5 {
            attack.tick(hold(), hit(STONE), GameMode::Survival, false, &mut world);
        }
        world.take();
        attack.tick(hold(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), [Outgoing::Punch]);
        assert_eq!(world.crack, Some((STONE, 6)));
        attack.tick(hold(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(world.take(), [finish(STONE, 3), Outgoing::Punch]);

        let mut cancel_world = Fake::with(&[STONE], true);
        cancel_world.rates.insert(STONE, 0.6);
        let mut cancel_attack = Attack::default();
        cancel_attack.tick(
            press(),
            hit(STONE),
            GameMode::Survival,
            false,
            &mut cancel_world,
        );
        cancel_attack.tick(
            hold(),
            hit(STONE),
            GameMode::Survival,
            false,
            &mut cancel_world,
        );
        for _ in 0..5 {
            cancel_attack.tick(
                hold(),
                hit(STONE),
                GameMode::Survival,
                false,
                &mut cancel_world,
            );
        }
        cancel_world.take();
        cancel_attack.tick(
            hold(),
            hit(STONE),
            GameMode::Survival,
            false,
            &mut cancel_world,
        );
        assert_eq!(cancel_world.crack, Some((STONE, 6)));
        cancel_world.take();
        cancel_attack.tick(
            AttackInput::default(),
            hit(STONE),
            GameMode::Survival,
            false,
            &mut cancel_world,
        );
        assert_eq!(
            cancel_world.take(),
            [Outgoing::Abort {
                pos: STONE,
                face: Direction::Down,
            }]
        );
        assert_eq!(cancel_world.crack, None);
    }

    #[test]
    fn cbk_srv_006_release_miss_and_screen_abort_active_break() {
        for cancel in [
            AttackInput::default(),
            AttackInput {
                screen_open: true,
                ..hold()
            },
        ] {
            let mut world = Fake::with(&[STONE], false);
            world.rates.insert(STONE, 0.2);
            let mut attack = Attack::default();
            attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
            world.take();
            attack.tick(cancel, hit(STONE), GameMode::Survival, false, &mut world);
            assert_eq!(
                world.take(),
                [Outgoing::Abort {
                    pos: STONE,
                    face: Direction::Down,
                }]
            );
            assert_eq!(world.crack, None);
        }

        let mut world = Fake::with(&[STONE], false);
        world.rates.insert(STONE, 0.2);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        world.take();
        attack.tick(hold(), None, GameMode::Survival, false, &mut world);
        assert_eq!(
            world.take(),
            [Outgoing::Abort {
                pos: STONE,
                face: Direction::Down,
            }]
        );
        assert_eq!(world.crack, None);
    }

    #[test]
    fn cbk_srv_003_zero_rate_never_finishes_or_shows_crack() {
        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        for _ in 0..20 {
            attack.tick(hold(), hit(STONE), GameMode::Survival, false, &mut world);
        }
        assert!(world.solid.contains(&STONE));
        assert_eq!(world.crack, None);
        assert!(
            !world
                .take()
                .iter()
                .any(|packet| matches!(packet, Outgoing::Finish { .. }))
        );
    }

    #[test]
    fn atk_kb_003_only_an_attack_with_knockback_slows_the_attacker_and_stops_its_sprint() {
        let velocity = DVec3::new(1.0, 0.5, -1.0);
        let slowed = DVec3::new(0.6, 0.5, -0.6);
        for (sprinting, attack_knockback, expected) in [
            (false, 0.0, velocity),
            (true, 0.0, slowed),
            (false, 1.0, slowed),
        ] {
            let mut attacker = PlayerState::default();
            attacker.body.velocity = velocity;
            attacker.sprint0 = sprinting;
            knock_back_attacker(&mut attacker, attack_knockback);
            assert_eq!(
                (attacker.body.velocity, attacker.sprint0),
                (expected, false)
            );
        }
    }

    #[test]
    fn cbk_inp_007_after_a_screen_the_input_is_dead_until_it_is_released() {
        let mut world = Fake::with(&[STONE], false);
        let mut attack = Attack::default();
        let screen = AttackInput {
            screen_open: true,
            ..hold()
        };
        attack.tick(screen, hit(STONE), GameMode::Creative, true, &mut world);
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        attack.tick(hold(), hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(world.take(), []);

        attack.tick(
            AttackInput::default(),
            hit(STONE),
            GameMode::Creative,
            true,
            &mut world,
        );
        attack.tick(press(), hit(STONE), GameMode::Creative, true, &mut world);
        assert_eq!(world.take(), [start(STONE, 1), Outgoing::Punch]);
    }

    #[test]
    fn cbk_srv_006_miss_press_cancels_active_break_even_under_cooldown() {
        let mut world = Fake::with(&[STONE], false);
        world.rates.insert(STONE, 0.25);
        let mut attack = Attack::default();
        attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
        assert_eq!(world.crack, Some((STONE, 2)));
        world.take();

        attack.tick(press(), None, GameMode::Survival, false, &mut world);
        assert_eq!(
            world.take(),
            [
                Outgoing::Punch,
                Outgoing::Abort {
                    pos: STONE,
                    face: Direction::Down,
                },
            ]
        );
        assert_eq!(world.crack, None);
        assert_eq!(attack.current, None);
        assert!(attack.miss_cooldown > 0);
    }

    #[test]
    fn cbk_srv_006_release_aborts_even_when_using_item_or_holding_piercing_weapon() {
        for (using_item, piercing) in [(true, false), (false, true)] {
            let mut world = Fake::with(&[STONE], false);
            world.rates.insert(STONE, 0.25);
            let mut attack = Attack::default();
            attack.tick(press(), hit(STONE), GameMode::Survival, false, &mut world);
            assert_eq!(world.crack, Some((STONE, 2)));
            world.take();

            world.using_item = using_item;
            world.piercing = piercing;
            attack.tick(
                AttackInput::default(),
                hit(STONE),
                GameMode::Survival,
                false,
                &mut world,
            );
            assert_eq!(
                world.take(),
                [Outgoing::Abort {
                    pos: STONE,
                    face: Direction::Down,
                }],
                "using_item={using_item} piercing={piercing}"
            );
            assert_eq!(world.crack, None);
        }
    }
}
