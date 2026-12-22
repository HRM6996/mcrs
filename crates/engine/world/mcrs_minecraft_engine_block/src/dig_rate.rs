use bevy_ecs::entity::Entity;
use bevy_math::DVec3;
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags};
use mcrs_minecraft_block::eyes_in_water;
use mcrs_minecraft_block_break::{Miner, rate};
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player_state::ClientOnGround;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_item_equipment::Tool;
use mcrs_minecraft_item_shape::Holds;
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_volume::BlockVolume;
use mcrs_voxel::BlockStateId;

pub(crate) struct DigContext<'a, 'w, 's> {
    pub(crate) blocks: &'a BlockDefinitions,
    pub(crate) registries: Option<&'a Registries>,
    pub(crate) stacks: Option<&'a Stacks<'w, 's>>,
}

pub(crate) struct MinerState<'a> {
    pub(crate) eye: DVec3,
    pub(crate) body_width: f32,
    pub(crate) on_ground: ClientOnGround,
    pub(crate) attributes: Option<&'a Attributes>,
    pub(crate) main_hand: Option<Entity>,
}

pub(crate) fn main_hand_entity(
    slots: Option<&Slots>,
    selected: Option<&Selected>,
) -> Option<Entity> {
    slots?.get(usize::from(selected.map_or(0, |slot| slot.0)))
}

pub(crate) fn dig_rate(
    context: &DigContext<'_, '_, '_>,
    world: &impl BlockVolume,
    state: BlockStateId,
    miner_state: MinerState<'_>,
) -> f32 {
    let data = context.blocks.state(state);
    let (item_speed, tool_harvests) =
        tool_stats(context, miner_state.main_hand, state).unwrap_or((1.0, false));
    let requires_tool = data
        .flags
        .contains(BlockStateFlags::REQUIRES_CORRECT_TOOL_FOR_DROPS);
    let instances = miner_state.attributes.map(Attributes::instances);
    let miner = Miner {
        item_speed,
        harvests: !requires_tool || tool_harvests,
        mining_efficiency: instances
            .and_then(|i| i.value(Attribute::MiningEfficiency))
            .unwrap_or(0.0) as f32,
        block_break_speed: instances
            .and_then(|i| i.value(Attribute::BlockBreakSpeed))
            .unwrap_or(1.0) as f32,
        submerged_mining_speed: instances
            .and_then(|i| i.value(Attribute::SubmergedMiningSpeed))
            .unwrap_or(0.2) as f32,
        on_ground: miner_state.on_ground.0,
        eyes_in_water: eyes_in_water(
            context.blocks,
            miner_state.eye,
            miner_state.body_width,
            |pos| world.block(pos).ok(),
        ),
    };
    rate(data.hardness, &miner)
}

pub(crate) fn harvests(
    context: &DigContext<'_, '_, '_>,
    main_hand: Option<Entity>,
    state: BlockStateId,
) -> bool {
    let requires_tool = context
        .blocks
        .state(state)
        .flags
        .contains(BlockStateFlags::REQUIRES_CORRECT_TOOL_FOR_DROPS);
    if !requires_tool {
        return true;
    }
    tool_stats(context, main_hand, state).is_some_and(|(_, correct)| correct)
}

fn tool_stats(
    context: &DigContext<'_, '_, '_>,
    main_hand: Option<Entity>,
    state: BlockStateId,
) -> Option<(f32, bool)> {
    let entity = main_hand?;
    let view = context.stacks?.view(entity)?;
    let tool: Tool<'_> = view.get()?;
    let Some(block_id) = context.blocks.block_index(state) else {
        return Some((tool.default_mining_speed, false));
    };
    let tags = context.registries.and_then(Registries::tags::<Block>);
    let in_tag = |index| {
        tags.as_ref()
            .is_some_and(|tags| tags.contains_at(index, block_id))
    };
    Some(tool.mining_stats(block_id.index(), in_tag))
}
