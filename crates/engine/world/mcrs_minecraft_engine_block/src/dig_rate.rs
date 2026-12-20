use bevy_math::DVec3;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags};
use mcrs_minecraft_block::in_fluid;
use mcrs_minecraft_block_break::{Miner, rate};
use mcrs_minecraft_block_key::fluid_keys::Fluid;
use mcrs_minecraft_engine_player_state::ClientOnGround;
use mcrs_minecraft_volume::BlockVolume;
use mcrs_voxel::BlockStateId;

pub(crate) fn dig_rate(
    blocks: &BlockDefinitions,
    world: &impl BlockVolume,
    state: BlockStateId,
    eye: DVec3,
    on_ground: ClientOnGround,
) -> f32 {
    let data = blocks.state(state);
    let miner = Miner {
        item_speed: 1.0,
        harvests: harvests(blocks, state),
        on_ground: on_ground.0,
        eyes_in_water: in_fluid(blocks, Fluid::Water.id(), eye, |pos| world.block(pos).ok()),
    };
    rate(data.hardness, &miner)
}

pub(crate) fn harvests(blocks: &BlockDefinitions, state: BlockStateId) -> bool {
    !blocks
        .state(state)
        .flags
        .contains(BlockStateFlags::REQUIRES_CORRECT_TOOL_FOR_DROPS)
}
