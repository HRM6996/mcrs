use bevy_app::{App, Plugin};
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block_support::{BlockConnections, BlockSupport, SupportAndConnections};
use mcrs_minecraft_engine_block::{
    BlockRulesBake, BlockSimulationConfig, BlockSimulationPlugin, DimensionBlockRules,
};
use mcrs_minecraft_item_key::item_keys::Item;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_loot_table::BakedLoot;
use mcrs_minecraft_loot_table_bake::{add_loot_tables, bake_loot_tables};
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_registry_load::RegistryAdditions;
use mcrs_minecraft_simulation::{ChainLimit, KernelConfig};
use mcrs_minecraft_vanilla_block_drops::VanillaBlockDrops;

pub(crate) type VanillaRules = SupportAndConnections;

const VANILLA_BAKE: BlockRulesBake<VanillaRules, VanillaBlockDrops> = BlockRulesBake {
    rules: bake_rules,
    drops: bake_drops,
};

pub struct VanillaBlocksPlugin {
    pub chain_limit: ChainLimit,
}

impl Default for VanillaBlocksPlugin {
    fn default() -> Self {
        Self {
            chain_limit: KernelConfig::default().chain_limit,
        }
    }
}

impl Plugin for VanillaBlocksPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(BlockSimulationConfig(KernelConfig {
            chain_limit: self.chain_limit,
            ..KernelConfig::default()
        }));
        app.insert_resource(DimensionBlockRules(|sub_app| {
            sub_app.add_plugins(BlockSimulationPlugin::new(VANILLA_BAKE));
        }));
        add_loot_tables(&mut app.world_mut().get_resource_or_init::<RegistryAdditions>());
    }
}

fn bake_drops(
    blocks: &Blocks,
    registries: &Registries,
    items: &ItemTable,
) -> Option<(VanillaBlockDrops, BakedLoot)> {
    let (loot, issues) = match bake_loot_tables(blocks, registries, items) {
        Ok(baked) => baked,
        Err(error) => {
            tracing::error!("{error}; the loot checks are unavailable");
            return None;
        }
    };
    for issue in &issues {
        tracing::error!("{issue}");
    }
    let item_count = registries.entries::<Item>().map_or(0, |items| items.len());
    Some((VanillaBlockDrops::new(item_count, blocks.clone()), loot))
}

fn bake_rules(blocks: &Blocks, registries: &Registries) -> VanillaRules {
    let (support, issues) = BlockSupport::bake(blocks, registries);
    for issue in &issues {
        tracing::warn!("{issue}");
    }
    SupportAndConnections {
        support,
        connections: BlockConnections::bake(blocks, registries),
    }
}
