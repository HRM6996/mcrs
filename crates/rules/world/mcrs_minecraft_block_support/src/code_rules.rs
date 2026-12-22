use fixedbitset::FixedBitSet;
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_block::placement_filter::Offset;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_resource_id::Id;
use mcrs_voxel::BlockStateId;

use crate::face_test;

pub(crate) fn state_set(
    definitions: &BlockDefinitions,
    matches: impl Fn(BlockStateId) -> bool,
) -> FixedBitSet {
    let mut set = FixedBitSet::with_capacity(definitions.state_count());
    for state in definitions.states().filter(|state| matches(*state)) {
        set.insert(state.index());
    }
    set
}

pub(crate) fn rule_of(
    definitions: &BlockDefinitions,
    block: Id<Block>,
) -> Option<Vec<(Offset, FixedBitSet)>> {
    if block == Block::Fire.id() {
        Some(fire(definitions))
    } else if block == Block::SeaPickle.id() {
        Some(sea_pickle(definitions))
    } else {
        None
    }
}

fn below() -> Offset {
    Offset(Direction::Down.normal().to_array())
}

fn sturdy_top(definitions: &BlockDefinitions) -> FixedBitSet {
    state_set(definitions, |state| {
        definitions.full_faces(state).contains(Direction::Up)
    })
}

fn fire(definitions: &BlockDefinitions) -> Vec<(Offset, FixedBitSet)> {
    let flammable = state_set(definitions, |state| definitions.ignite_odds(state) > 0);
    let mut leaves = vec![(below(), sturdy_top(definitions))];
    leaves.extend(
        Direction::ALL.map(|direction| (Offset(direction.normal().to_array()), flammable.clone())),
    );
    leaves
}

fn sea_pickle(definitions: &BlockDefinitions) -> Vec<(Offset, FixedBitSet)> {
    let carries = state_set(definitions, |state| {
        let shape = definitions.shape(definitions.state(state).collision_shape);
        face_test::has_area(shape, Direction::Up)
    });
    vec![(below(), carries), (below(), sturdy_top(definitions))]
}
