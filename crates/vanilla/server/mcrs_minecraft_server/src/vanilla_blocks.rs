use bevy_app::{App, Plugin, SubApp};
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block_support::{BlockConnections, BlockSupport, SupportAndConnections};
use mcrs_minecraft_engine_block::{
    BakedDrops, BlockSimulationConfig, BlockSimulationPlugin, DimensionBlockRules,
};
use mcrs_minecraft_item_key::item_keys::Item;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_loot_table_bake::{add_loot_tables, bake_loot_tables};
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_registry_load::RegistryAdditions;
use mcrs_minecraft_simulation::{ChainLimit, KernelConfig};
use mcrs_minecraft_vanilla_block_drops::VanillaBlockDrops;
use mcrs_minecraft_vanilla_block_place::BlockPlacePlugin;

const VANILLA_BAKE: BlockSimulationPlugin<SupportAndConnections, VanillaBlockDrops> =
    BlockSimulationPlugin {
        rules: bake_rules,
        drops: bake_drops,
    };

pub struct VanillaBlocksPlugin {
    pub chain_limit: ChainLimit,
    pub placement: bool,
}

impl Default for VanillaBlocksPlugin {
    fn default() -> Self {
        Self {
            chain_limit: KernelConfig::default().chain_limit,
            placement: true,
        }
    }
}

impl Plugin for VanillaBlocksPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(BlockSimulationConfig(KernelConfig {
            chain_limit: self.chain_limit,
            ..KernelConfig::default()
        }));
        app.insert_resource(DimensionBlockRules(if self.placement {
            install_with_placement
        } else {
            install_without_placement
        }));
        add_loot_tables(&mut app.world_mut().get_resource_or_init::<RegistryAdditions>());
    }
}

fn install_without_placement(sub_app: &mut SubApp) {
    sub_app.add_plugins(VANILLA_BAKE);
}

fn install_with_placement(sub_app: &mut SubApp) {
    sub_app.add_plugins(VANILLA_BAKE);
    sub_app.add_plugins(placement_of(bake_rules));
}

fn placement_of<B>(_: fn(&Blocks, &Registries) -> B) -> BlockPlacePlugin<B> {
    BlockPlacePlugin::default()
}

fn bake_drops(
    blocks: &Blocks,
    registries: &Registries,
    items: &ItemTable,
) -> Option<BakedDrops<VanillaBlockDrops>> {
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
    Some(BakedDrops {
        drops: VanillaBlockDrops::new(item_count, blocks.clone()),
        loot,
    })
}

fn bake_rules(blocks: &Blocks, registries: &Registries) -> SupportAndConnections {
    let (support, issues) = BlockSupport::bake(blocks, registries);
    for issue in &issues {
        tracing::warn!("{issue}");
    }
    SupportAndConnections {
        support,
        connections: BlockConnections::bake(blocks, registries),
    }
}
