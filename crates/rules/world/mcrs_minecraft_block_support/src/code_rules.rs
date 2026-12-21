use mcrs_minecraft_block::placement_filter::Offset;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_core::Direction;
use mcrs_minecraft_core::direction::DirectionSet;
use mcrs_minecraft_resource_id::Id;

use crate::block_support::{Baker, Node};
use crate::face_test;

pub(crate) fn rule_of(baker: &mut Baker<'_>, block: Id<Block>) -> Option<(Node, DirectionSet)> {
    let node = if block == Block::Fire.id() {
        fire(baker)
    } else if block == Block::SeaPickle.id() {
        sea_pickle(baker)
    } else {
        return None;
    };
    Some((node, DirectionSet::all()))
}

fn below() -> Offset {
    Offset(Direction::Down.normal().to_array())
}

fn sturdy_top(baker: &mut Baker<'_>) -> usize {
    let definitions = baker.definitions;
    baker.states(|state| definitions.full_faces(state).contains(Direction::Up))
}

fn fire(baker: &mut Baker<'_>) -> Node {
    let definitions = baker.definitions;
    let flammable = baker.states(|state| definitions.ignite_odds(state) > 0);
    let sturdy = sturdy_top(baker);
    let neighbours = Direction::ALL.map(|direction| Node::Leaf {
        at: Offset(direction.normal().to_array()),
        set: flammable,
    });
    let mut nodes = vec![Node::Leaf {
        at: below(),
        set: sturdy,
    }];
    nodes.extend(neighbours);
    Node::AnyOf(nodes.into_boxed_slice())
}

fn sea_pickle(baker: &mut Baker<'_>) -> Node {
    let definitions = baker.definitions;
    let carries = baker.states(|state| {
        let shape = definitions.shape(definitions.state(state).collision_shape);
        face_test::has_area(shape, Direction::Up)
    });
    let sturdy = sturdy_top(baker);
    Node::AnyOf(Box::new([
        Node::Leaf {
            at: below(),
            set: carries,
        },
        Node::Leaf {
            at: below(),
            set: sturdy,
        },
    ]))
}
