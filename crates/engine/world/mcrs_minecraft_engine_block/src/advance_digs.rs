use crate::block_break::{
    DESTRUCTION_NONE, Hit, break_block, destruction, harvest, level_event, observed,
};
use crate::break_session::{BreakSession, Crack};
use crate::dig_rate::{DigContext, MinerState, dig_rate, main_hand_entity};
use crate::diggers::Diggers;
use crate::pending_writes::BlockWrites;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::system::{Query, Res, ResMut};
use mcrs_minecraft_block::definition::{BlockStateFlags, Blocks};
use mcrs_minecraft_engine_block_update::BlockBroken;
use mcrs_minecraft_engine_bus::{ColumnChange, OutboundPlayerPacket};
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_entity::Transform;
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_player_state::ClientOnGround;
use mcrs_minecraft_engine_player_state::PlayerBody;
use mcrs_minecraft_engine_section::{DimensionView, WorldView};
use mcrs_minecraft_engine_session::{Owner, PlayerSession};
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_registries::{CurrentRegistries, Registries};
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::{BlockPos, BlockStateId};

const HIT_EVENT: i32 = 2019;
const FOURTH_HIT_EVENT: i32 = 2020;

pub(crate) fn any_digger(diggers: Res<Diggers>) -> bool {
    !diggers.0.is_empty()
}

fn advance(
    crack: &mut Crack,
    rate: f32,
    breaker: PlayerSession,
    changes: &mut MessageWriter<ColumnChange>,
) {
    crack.dig.advance(rate);
    let stage = crack.dig.stage();
    if stage != crack.sent_stage {
        crack.sent_stage = stage;
        changes.write(destruction(breaker, crack.pos, stage.cast_signed()));
    }
}

fn diggable_at(
    view: Option<&DimensionView<'_>>,
    dig_context: &DigContext<'_, '_, '_>,
    miner: &MinerState<'_>,
    pos: BlockPos,
) -> Result<Option<(BlockStateId, f32)>, Unavailable> {
    let Some(view) = view else {
        return Ok(None);
    };
    let state = match view.block(pos) {
        Ok(state) => state,
        Err(Unavailable::Outside) => return Ok(None),
        Err(unreadable) => return Err(unreadable),
    };
    let air = dig_context
        .blocks
        .state(state)
        .flags
        .contains(BlockStateFlags::IS_AIR);
    let rate = (!air).then(|| {
        dig_rate(
            dig_context,
            view,
            state,
            MinerState {
                eye: miner.eye,
                body_width: miner.body_width,
                on_ground: miner.on_ground,
                attributes: miner.attributes,
                main_hand: miner.main_hand,
            },
        )
    });
    Ok(rate.map(|rate| (state, rate)))
}

struct DelayedEnv<'a, 'v, 'm> {
    view: Option<&'a DimensionView<'v>>,
    definitions: &'a Blocks,
    registries: Option<&'a Registries>,
    miner_state: &'a MinerState<'m>,
    session: PlayerSession,
    dimension: Entity,
    player: Entity,
}

fn advance_delayed(
    digging: &mut BreakSession,
    env: DelayedEnv<'_, '_, '_>,
    stacks: &mut Option<Stacks>,
    packets: &mut MessageWriter<OutboundPlayerPacket>,
    changes: &mut MessageWriter<ColumnChange>,
    blocks: &mut BlockWrites,
    broken_blocks: &mut MessageWriter<BlockBroken>,
) {
    let Some(mut delayed) = digging.delayed.take() else {
        return;
    };
    let pos = delayed.crack.pos;
    let found = {
        let dig_context = DigContext {
            blocks: env.definitions,
            registries: env.registries,
            stacks: stacks.as_ref(),
        };
        diggable_at(env.view, &dig_context, env.miner_state, pos)
    };
    let same_block = found
        .ok()
        .flatten()
        .filter(|(state, _)| *state == delayed.state);
    if found.is_err() {
        digging.delayed = Some(delayed);
    } else if let (Some((state, rate)), Some(view)) = (same_block, env.view) {
        advance(&mut delayed.crack, rate, env.session, changes);
        if delayed.crack.dig.progress() < 1.0 {
            digging.delayed = Some(delayed);
        } else {
            let hit = Hit {
                pos,
                state,
                breaker: env.session,
                dimension: env.dimension,
            };
            let replaced = break_block(env.definitions, view, &hit, packets, changes, blocks);
            broken_blocks.write_batch(harvest(
                env.definitions,
                env.registries,
                stacks.as_mut(),
                env.miner_state.main_hand,
                &hit,
                &replaced,
                env.player,
            ));
        }
    }
}

#[cfg_attr(
    mcrs_lint,
    expect(
        mcrs::missed_set_if_neq,
        reason = "the dig is taken out of the component before it advances, so the take already marks the component changed"
    )
)]
pub(crate) fn advance_digs(
    mut diggers: ResMut<Diggers>,
    mut players: Query<(
        &Owner,
        &PlayerGameMode,
        &InDimension,
        &Transform,
        PlayerBody,
        &ClientOnGround,
        &mut BreakSession,
        Option<&Slots>,
        Option<&Selected>,
    )>,
    world: WorldView,
    definitions: Option<Res<Blocks>>,
    registries: Option<Res<CurrentRegistries>>,
    mut stacks: Option<Stacks>,
    mut packets: MessageWriter<OutboundPlayerPacket>,
    mut changes: MessageWriter<ColumnChange>,
    mut blocks: BlockWrites,
    mut broken_blocks: MessageWriter<BlockBroken>,
) {
    let Some(definitions) = definitions else {
        return;
    };
    let registries = registries.as_deref().map(|registries| &**registries);
    diggers.0.retain(|&player| {
        let Ok((
            &Owner(session),
            mode,
            dimension,
            transform,
            body,
            &on_ground,
            mut digging,
            slots,
            selected,
        )) = players.get_mut(player)
        else {
            return false;
        };
        let main_hand = main_hand_entity(slots, selected);
        let dimensions = body.dimensions();
        let miner_state = MinerState {
            eye: dimensions.eye(transform.translation),
            body_width: dimensions.width,
            on_ground,
            attributes: body.attributes,
            main_hand,
        };
        let view = world
            .get(dimension.0)
            .filter(|_| mode.0 == GameMode::Survival);
        if let Some(mut dig) = digging.dig.take() {
            let pos = dig.crack.pos;
            let dig_context = DigContext {
                blocks: &definitions,
                registries,
                stacks: stacks.as_ref(),
            };
            match diggable_at(view.as_ref(), &dig_context, &miner_state, pos) {
                Ok(Some((_, rate))) => {
                    advance(&mut dig.crack, rate, session, &mut changes);
                    if dig.crack.dig.progress() <= 1.0 {
                        let effect = if dig.crack.dig.ticks().is_multiple_of(4) {
                            FOURTH_HIT_EVENT
                        } else {
                            HIT_EVENT
                        };
                        let face = dig.face as i32;
                        changes.write(observed(pos, level_event(effect, pos, face), None));
                    }
                    digging.dig = Some(dig);
                }
                Ok(None) => {
                    changes.write(destruction(session, pos, DESTRUCTION_NONE));
                }
                Err(_) => digging.dig = Some(dig),
            }
        }
        advance_delayed(
            &mut digging,
            DelayedEnv {
                view: view.as_ref(),
                definitions: &definitions,
                registries,
                miner_state: &miner_state,
                session,
                dimension: dimension.0,
                player,
            },
            &mut stacks,
            &mut packets,
            &mut changes,
            &mut blocks,
            &mut broken_blocks,
        );
        !digging.is_idle()
    });
}
