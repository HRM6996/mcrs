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

type Props<'a> = Vec<(&'a str, &'a str)>;

fn block_and_props(text: &str) -> (&str, Props<'_>) {
    let Some((block, props)) = text.trim().split_once('[') else {
        return (text.trim(), Vec::new());
    };
    let props = props
        .trim_end_matches(']')
        .split(',')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair
                .split_once('=')
                .unwrap_or_else(|| panic!("bad property {pair} in {text}"));
            (name.trim(), value.trim())
        })
        .collect();
    (block, props)
}

fn state(defs: &BlockDefinitions, text: &str) -> BlockStateId {
    let (name, props) = block_and_props(text);
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let entry = defs
        .block(&format!("minecraft:{name}"))
        .unwrap_or_else(|| panic!("unknown block {name} in {text:?}"));
    props
        .into_iter()
        .fold(entry.default_state_id, |cur, (k, v)| {
            entry
                .with_text(cur, k, v)
                .unwrap_or_else(|| panic!("bad {k}={v} in {text:?}"))
        })
}

fn around(blocks: &[(Direction, BlockStateId)]) -> Vec<(BlockPos, BlockStateId)> {
    blocks.iter().map(|(d, id)| (P + d.normal(), *id)).collect()
}
