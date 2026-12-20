use bevy_app::{App, FixedFirst, Plugin, SubApp};
use bevy_ecs::prelude::{Commands, Res, resource_added, resource_changed, resource_exists};
use bevy_ecs::schedule::common_conditions::not;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemCondition};
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block_support::{BlockConnections, BlockSupport, SupportAndConnections};
use mcrs_minecraft_core::Versioned;
use mcrs_minecraft_engine_block::{
    BlockDropRules, BlockRules, BlockSimulationConfig, BlockSimulationPlugin, DimensionBlockRules,
    InertBlocks,
};
use mcrs_minecraft_engine_registries::RegistrySnapshot;
use mcrs_minecraft_item_key::item_keys::Item;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_loot_condition_bake::LootRegistriesMissing;
use mcrs_minecraft_loot_table::BakedLoot;
use mcrs_minecraft_loot_table_bake::{LootIssue, add_loot_tables, bake_loot_tables};
use mcrs_minecraft_registries::{CurrentRegistries, Registries};
use mcrs_minecraft_registry_load::RegistryAdditions;
use mcrs_minecraft_simulation::{ChainLimit, KernelConfig};
use mcrs_minecraft_vanilla_block_drops::VanillaBlockDrops;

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
        app.insert_resource(DimensionBlockRules(add_loot_rules));
        add_loot_tables(&mut app.world_mut().get_resource_or_init::<RegistryAdditions>());
    }
}

struct BakedDrops {
    loot: BakedLoot,
    drops: VanillaBlockDrops,
    issues: Vec<LootIssue>,
}

fn bake_drops(
    blocks: &Blocks,
    registries: &Registries,
    items: &ItemTable,
) -> Result<BakedDrops, LootRegistriesMissing> {
    let (loot, issues) = bake_loot_tables(blocks, registries, items)?;
    let item_count = registries.entries::<Item>().map_or(0, |items| items.len());
    Ok(BakedDrops {
        loot,
        drops: VanillaBlockDrops::new(item_count, blocks.clone()),
        issues,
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

fn rebuild_drop_rules(
    blocks: Option<Res<Blocks>>,
    registries: Option<Res<CurrentRegistries>>,
    items: Option<Res<ItemTable>>,
    mut commands: Commands,
) {
    let (Some(blocks), Some(registries)) = (blocks, registries) else {
        return;
    };
    commands.insert_resource(BlockRules(bake_rules(&blocks, &registries)));
    let Some(items) = items else {
        return;
    };
    match bake_drops(&blocks, &registries, &items) {
        Ok(baked) => {
            for issue in &baked.issues {
                tracing::error!("{issue}");
            }
            commands.insert_resource(baked.loot);
            commands.insert_resource(BlockDropRules(baked.drops));
        }
        Err(error) => tracing::error!("{error}; the loot checks are unavailable"),
    }
}

fn add_loot_rules(sub_app: &mut SubApp) {
    sub_app.add_systems(
        FixedFirst,
        rebuild_drop_rules.run_if(
            resource_changed::<Versioned<RegistrySnapshot>>
                .and_then(not(resource_added::<Versioned<RegistrySnapshot>>))
                .or_else(not(resource_exists::<BlockRules<SupportAndConnections>>)),
        ),
    );
    let world = sub_app.world();
    let (Some(blocks), Some(registries)) = (
        world.get_resource::<Blocks>(),
        world.get_resource::<CurrentRegistries>(),
    ) else {
        tracing::warn!("the dimension world has no registries; its blocks drop nothing");
        sub_app.add_plugins(BlockSimulationPlugin::new(InertBlocks, InertBlocks));
        return;
    };
    let rules = bake_rules(blocks, registries);
    let baked = world
        .get_resource::<ItemTable>()
        .map(|items| bake_drops(blocks, registries, items));
    match baked {
        Some(Ok(baked)) => {
            for issue in &baked.issues {
                tracing::error!("{issue}");
            }
            sub_app.world_mut().insert_resource(baked.loot);
            sub_app.add_plugins(BlockSimulationPlugin::new(rules, baked.drops));
        }
        Some(Err(error)) => {
            tracing::error!("{error}; the blocks drop nothing");
            sub_app.add_plugins(BlockSimulationPlugin::new(rules, InertBlocks));
        }
        None => {
            tracing::warn!("the dimension world has no item table; its blocks drop nothing");
            sub_app.add_plugins(BlockSimulationPlugin::new(rules, InertBlocks));
        }
    }
}
