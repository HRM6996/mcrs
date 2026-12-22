use bevy::prelude::*;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags, Blocks};
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_terrain::block_catalog::BlockCatalog;
use mcrs_minecraft_client_world::block_target::Target;
use mcrs_minecraft_client_world::frame_target::{FrameTarget, FrameTargetSystems};
use mcrs_minecraft_client_world::{
    SpectatorBlocks, SpectatorBlocksPlugin, sitting_cat_in_box_above,
};
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_entity_visual::{ClientEntity, Motion, SyncedData};
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_item_shape::Holds;
use mcrs_minecraft_location_predicate::{CanBreak, CanPlaceOn, block_predicates_allow};
use mcrs_minecraft_registries::{CurrentRegistries, Registries};
use mcrs_minecraft_render::block_outline::{BlockOutline, OutlineSegment};
use mcrs_minecraft_voxel_shape::{OutlineEdge, OutlineScratch, outline_edges_with};
use mcrs_voxel::{BlockPos, BlockStateId};

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BlockOutlineVisibility {
    #[default]
    Shown,
    Hidden,
}

#[derive(Resource, Default)]
struct OutlineCache {
    last: Option<(BlockPos, BlockStateId, bool)>,
    edges: Vec<OutlineEdge>,
    scratch: OutlineScratch,
}

pub(crate) struct BlockOutlineSyncPlugin;

impl Plugin for BlockOutlineSyncPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<SpectatorBlocksPlugin>() {
            app.add_plugins(SpectatorBlocksPlugin);
        }
        app.init_resource::<BlockOutlineVisibility>()
            .init_resource::<OutlineCache>()
            .add_systems(
                PostUpdate,
                sync_block_outline
                    .after(FrameTargetSystems)
                    .run_if(any_with_component::<FrameTarget>.or_else(outline_shown)),
            );
    }
}

fn outline_shown(outline: Res<BlockOutline>) -> bool {
    !outline.edges.is_empty()
}

struct OutlineRuleContext<'a> {
    definitions: &'a BlockDefinitions,
    registries: Option<&'a Registries>,
    spectator_blocks: Option<&'a SpectatorBlocks>,
    block_at: &'a dyn Fn(BlockPos) -> BlockStateId,
    sitting_cat_above: &'a dyn Fn(BlockPos) -> bool,
}

fn can_outline_block(
    visibility: BlockOutlineVisibility,
    mode: GameMode,
    abilities: Option<Abilities>,
    pos: BlockPos,
    state: BlockStateId,
    held_predicates: (Option<CanBreak<'_>>, Option<CanPlaceOn<'_>>),
    ctx: &OutlineRuleContext<'_>,
) -> bool {
    if visibility == BlockOutlineVisibility::Hidden {
        return false;
    }
    if ctx
        .definitions
        .state(state)
        .flags
        .contains(BlockStateFlags::IS_AIR)
    {
        return false;
    }
    match mode {
        GameMode::Spectator => ctx.spectator_blocks.is_some_and(|table| {
            table.is_target(ctx.definitions, pos, ctx.block_at, ctx.sitting_cat_above)
        }),
        GameMode::Adventure => {
            if abilities.is_some_and(|flags| flags.may_build) {
                return true;
            }
            let Some(registries) = ctx.registries else {
                return false;
            };
            let (can_break, can_place_on) = held_predicates;
            can_break.is_some_and(|pred| {
                block_predicates_allow(pred.0, registries, ctx.definitions, state, |_| false)
            }) || can_place_on.is_some_and(|pred| {
                block_predicates_allow(pred.0, registries, ctx.definitions, state, |_| false)
            })
        }
        GameMode::Survival | GameMode::Creative => true,
    }
}

fn clear_outline(cache: &mut OutlineCache, outline: &mut BlockOutline) {
    if cache.last.take().is_some() || !outline.edges.is_empty() {
        outline.edges.clear();
        outline.revision = outline.revision.wrapping_add(1);
    }
}

fn sync_block_outline(
    player: Query<
        (
            &FrameTarget,
            &PlayerGameMode,
            Option<&Abilities>,
            Option<&Slots>,
            Option<&Selected>,
        ),
        With<LocalPlayer>,
    >,
    cats: Query<(&ClientEntity, &SyncedData, &Motion)>,
    visibility: Res<BlockOutlineVisibility>,
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    catalog: Option<Res<BlockCatalog>>,
    registries: Option<Res<CurrentRegistries>>,
    spectator_blocks: Option<Res<SpectatorBlocks>>,
    stacks: Option<Stacks>,
    mut cache: ResMut<OutlineCache>,
    mut outline: ResMut<BlockOutline>,
) {
    let (Some(blocks), Some(store)) = (blocks.as_deref(), store.as_deref()) else {
        clear_outline(&mut cache, &mut outline);
        return;
    };
    let Ok((
        FrameTarget(Some(Target::Block(hit))),
        PlayerGameMode(mode),
        abilities,
        slots,
        selected,
    )) = player.single()
    else {
        clear_outline(&mut cache, &mut outline);
        return;
    };
    let block_at = |pos| store.block_or_air(pos);
    let state = block_at(hit.pos);
    let held_view = (*mode == GameMode::Adventure)
        .then(|| slots.zip(selected))
        .flatten()
        .and_then(|(slots, selected)| slots.get(usize::from(selected.0)))
        .and_then(|stack| stacks.as_ref()?.view(stack));
    let held_predicates = (
        held_view.as_ref().and_then(Holds::get),
        held_view.as_ref().and_then(Holds::get),
    );
    let sitting_cat_above = |at: BlockPos| sitting_cat_in_box_above(&cats, at);
    let ctx = OutlineRuleContext {
        definitions: &blocks.0,
        registries: registries.as_deref().map(std::ops::Deref::deref),
        spectator_blocks: spectator_blocks.as_deref(),
        block_at: &block_at,
        sitting_cat_above: &sitting_cat_above,
    };
    if !can_outline_block(
        *visibility,
        *mode,
        abilities.copied(),
        hit.pos,
        state,
        held_predicates,
        &ctx,
    ) {
        clear_outline(&mut cache, &mut outline);
        return;
    }
    let translucent = catalog
        .as_deref()
        .is_some_and(|catalog| catalog.is_translucent(state));
    let key = Some((hit.pos, state, translucent));
    if cache.last == key {
        return;
    }
    let shape = blocks.0.shape(blocks.0.state(state).selection_shape);
    let cache = &mut *cache;
    outline_edges_with(shape, &mut cache.scratch, &mut cache.edges);
    if cache.edges.is_empty() {
        clear_outline(cache, &mut outline);
        return;
    }
    cache.last = key;
    outline.block = IVec3::new(hit.pos.x, hit.pos.y, hit.pos.z);
    outline.translucent = translucent;
    outline.edges.clear();
    outline
        .edges
        .extend(cache.edges.iter().map(|edge| OutlineSegment {
            start: edge.start,
            end: edge.end,
        }));
    outline.revision = outline.revision.wrapping_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_client_column::Column;
    use mcrs_minecraft_client_session_fixtures::air_section;
    use mcrs_minecraft_client_world::block_target::BlockHit;
    use mcrs_minecraft_core::Direction;
    use mcrs_minecraft_engine_slots::InSlot;
    use mcrs_minecraft_item_component_key::component_type::ComponentType;
    use mcrs_minecraft_item_registries::registry_names::RegistryNames;
    use mcrs_minecraft_item_shape::Typed;
    use mcrs_minecraft_item_stack::{Count, Kind, Patch, PatchEntry, UndecodedWireValue};
    use mcrs_minecraft_item_stack_saved::read_saved_bytes;
    use mcrs_minecraft_item_table::ItemTable;
    use mcrs_minecraft_registry_fixtures::{test_corpus, test_registries};
    use mcrs_minecraft_volume::ColumnLayout;
    use mcrs_voxel::ColumnPos;

    fn predicate_patch(ty: ComponentType, snbt: &str) -> Patch {
        let items = ItemTable::leak([]);
        let names = RegistryNames::new(test_registries(), &items);
        let tag = mcrs_minecraft_snbt::parse_tag(snbt).unwrap();
        let mut out = Vec::new();
        read_saved_bytes(ty, &tag, &names, &mut out)
            .unwrap()
            .unwrap();
        let mut patch = Patch::default();
        patch.put_entry(PatchEntry::Value(UndecodedWireValue::new(ty, out)));
        patch
    }

    fn test_app(mode: GameMode, hit_pos: BlockPos, state: BlockStateId) -> (App, Entity) {
        let definitions = test_corpus().0.clone();
        let spectator_blocks = SpectatorBlocks::of(&definitions);
        let mut store = ColumnStore::default();
        store.enter(ColumnLayout::new(0, 16).unwrap());
        store.insert(
            ColumnPos::new(0, 0),
            Column::unlit(0, vec![air_section(0); 16]),
        );
        store.set_block(hit_pos, state);

        let mut app = App::new();
        app.insert_resource(definitions)
            .insert_resource(CurrentRegistries::new(test_registries().clone()))
            .insert_resource(ItemTable::leak([]))
            .insert_resource(spectator_blocks)
            .insert_resource(store)
            .init_resource::<BlockOutlineVisibility>()
            .init_resource::<OutlineCache>()
            .init_resource::<BlockOutline>()
            .add_systems(Update, sync_block_outline);

        let player = app
            .world_mut()
            .spawn((
                LocalPlayer,
                PlayerGameMode(mode),
                FrameTarget(Some(Target::Block(BlockHit {
                    pos: hit_pos,
                    face: Direction::Up,
                    point: bevy::math::DVec3::new(1.5, 1.0, 1.5),
                }))),
            ))
            .id();
        (app, player)
    }

    fn equip_patch(app: &mut App, player: Entity, ty: ComponentType, snbt: &str) {
        let patch = predicate_patch(ty, snbt);
        app.world_mut()
            .entity_mut(player)
            .insert((Slots::new(9), Selected(0)));
        app.world_mut().spawn((
            Kind(0),
            Count::new(1).unwrap(),
            patch,
            InSlot::new_raw(player, 0),
        ));
    }

    fn run_outline_case(
        hit_pos: BlockPos,
        visibility: BlockOutlineVisibility,
        mode: GameMode,
        may_build: Option<bool>,
        state: BlockStateId,
        held: Option<(ComponentType, &str)>,
    ) -> bool {
        let (mut app, player) = test_app(mode, hit_pos, state);
        *app.world_mut().resource_mut::<BlockOutlineVisibility>() = visibility;
        if let Some(may_build) = may_build {
            app.world_mut().entity_mut(player).insert(Abilities {
                may_build,
                ..Abilities::new(mode)
            });
        }
        if let Some((ty, snbt)) = held {
            equip_patch(&mut app, player, ty, snbt);
        }
        app.update();
        !app.world().resource::<BlockOutline>().edges.is_empty()
    }

    #[test]
    fn sync_block_outline_follows_mode_predicates_and_visibility() {
        use BlockOutlineVisibility::{Hidden, Shown};
        use GameMode::{Adventure, Creative, Spectator, Survival};

        let definitions = &test_corpus().0;
        let stone = definitions.default_state("minecraft:stone").unwrap();
        let air = definitions.default_state("minecraft:air").unwrap();
        let chest = definitions.default_state("minecraft:chest").unwrap();
        let portal = definitions
            .default_state("minecraft:nether_portal")
            .unwrap();
        let hit_pos = BlockPos::new(1, 0, 1);
        let stone_pred = r#"[{blocks: "minecraft:stone"}]"#;

        let cases = [
            ("survival stone", Shown, Survival, None, stone, None, true),
            ("creative stone", Shown, Creative, None, stone, None, true),
            ("hud hidden", Hidden, Survival, None, stone, None, false),
            ("air", Shown, Survival, None, air, None, false),
            (
                "adventure may_build",
                Shown,
                Adventure,
                Some(true),
                stone,
                None,
                true,
            ),
            (
                "adventure empty hand",
                Shown,
                Adventure,
                Some(false),
                stone,
                None,
                false,
            ),
            (
                "adventure can_break",
                Shown,
                Adventure,
                Some(false),
                stone,
                Some((CanBreak::TYPE, stone_pred)),
                true,
            ),
            (
                "adventure can_place_on",
                Shown,
                Adventure,
                Some(false),
                stone,
                Some((CanPlaceOn::TYPE, stone_pred)),
                true,
            ),
            (
                "adventure wrong block",
                Shown,
                Adventure,
                Some(false),
                chest,
                Some((CanBreak::TYPE, stone_pred)),
                false,
            ),
            (
                "spectator stone",
                Shown,
                Spectator,
                Some(false),
                stone,
                None,
                false,
            ),
            (
                "spectator chest",
                Shown,
                Spectator,
                Some(false),
                chest,
                None,
                true,
            ),
            (
                "spectator nether portal",
                Shown,
                Spectator,
                Some(false),
                portal,
                None,
                true,
            ),
        ];

        for (name, visibility, mode, may_build, state, held, expected) in cases {
            assert_eq!(
                run_outline_case(hit_pos, visibility, mode, may_build, state, held),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn sync_block_outline_caches_and_clears_revision() {
        let definitions = test_corpus().0.clone();
        let stone = definitions.default_state("minecraft:stone").unwrap();
        let slab = definitions.default_state("minecraft:stone_slab").unwrap();
        let hit_pos = BlockPos::new(1, 0, 1);

        let (mut app, player) = test_app(GameMode::Survival, hit_pos, stone);

        app.update();
        let rev1 = app.world().resource::<BlockOutline>().revision;
        assert_eq!(app.world().resource::<BlockOutline>().edges.len(), 12);
        assert_eq!(
            app.world().resource::<BlockOutline>().block,
            IVec3::new(1, 0, 1)
        );
        assert!(!app.world().resource::<BlockOutline>().translucent);

        app.update();
        assert_eq!(app.world().resource::<BlockOutline>().revision, rev1);

        app.world_mut()
            .resource_mut::<ColumnStore>()
            .set_block(hit_pos, slab);
        app.update();
        let rev2 = app.world().resource::<BlockOutline>().revision;
        assert!(rev2 > rev1);
        assert_eq!(app.world().resource::<BlockOutline>().edges.len(), 12);

        app.world_mut().entity_mut(player).insert(FrameTarget(None));
        app.update();
        let outline = app.world().resource::<BlockOutline>();
        assert!(outline.revision > rev2);
        assert!(outline.edges.is_empty());
    }
}
