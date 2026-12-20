#![cfg(test)]
#![expect(
    clippy::disallowed_macros,
    clippy::disallowed_types,
    reason = "test input is written as JSON"
)]

mod block_support;
mod connections;

use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_core::Direction;
use mcrs_voxel::{BlockPos, BlockStateId};

const P: BlockPos = BlockPos::new(0, 64, 0);

fn state(defs: &BlockDefinitions, text: &str) -> BlockStateId {
    let (name, props) = text.trim().split_once('[').unwrap_or((text.trim(), ""));
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let entry = defs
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

fn around(blocks: &[(Direction, BlockStateId)]) -> Vec<(BlockPos, BlockStateId)> {
    blocks.iter().map(|(d, id)| (P + d.normal(), *id)).collect()
}
