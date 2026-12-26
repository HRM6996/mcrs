use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use mcrs_minecraft_block::definition::{BlockStateFlags, Blocks};
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_world::block_target::{BlockHit, Target};
use mcrs_minecraft_client_world::frame_target::{FrameTarget, FrameTargetSystems};
use mcrs_minecraft_client_world::{
    SpectatorBlocks, SpectatorBlocksPlugin, sitting_cat_in_box_above,
};
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_entity_visual::{ClientEntity, Motion, SyncedData};
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_item_shape::Holds;
use mcrs_minecraft_item_stack::{Kind, Patch};
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_location_predicate::{CanBreak, CanPlaceOn, HeldBlockPredicates};
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_render::block_outline::{Outline, OutlineSurface};
use mcrs_voxel::{BlockPos, BlockStateId};

use crate::block_catalog::BlockCatalog;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockOutlineVisibility {
    #[default]
    Shown,
    Hidden,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetOutline {
    block: Option<(BlockPos, BlockStateId)>,
}

impl TargetOutline {
    #[must_use]
    pub const fn block(&self) -> Option<(BlockPos, BlockStateId)> {
        self.block
    }
}

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TargetOutlineSystems;

pub struct VanillaOutlineRulePlugin;

impl Plugin for VanillaOutlineRulePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<SpectatorBlocksPlugin>() {
            app.add_plugins(SpectatorBlocksPlugin);
        }
        app.init_resource::<BlockOutlineVisibility>()
            .init_resource::<HeldRules>()
            .add_systems(
                PostUpdate,
                bake_held_rules
                    .run_if(held_rules_stale)
                    .before(FrameTargetSystems),
            );
    }
}

pub struct BlockOutlinePlugin;

impl Plugin for BlockOutlinePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<VanillaOutlineRulePlugin>() {
            app.add_plugins(VanillaOutlineRulePlugin);
        }
        app.add_systems(
            PostUpdate,
            write_target_outline
                .in_set(TargetOutlineSystems)
                .after(FrameTargetSystems)
                .run_if(any_with_component::<FrameTarget>.or_else(target_outlined)),
        );
        app.world_mut()
            .spawn((Outline::EMPTY, TargetOutline::default()));
    }
}

fn target_outlined(targets: Query<&TargetOutline>) -> bool {
    targets.iter().any(|target| target.block.is_some())
}

#[derive(Resource, Default)]
struct HeldRules {
    stack: Option<Entity>,
    lists: [HeldBlockPredicates; 2],
}

type Holder = (
    &'static PlayerGameMode,
    Option<&'static Abilities>,
    Option<&'static Slots>,
    Option<&'static Selected>,
);

fn wanted_stack(player: &Query<Holder, With<LocalPlayer>>) -> Option<Entity> {
    let (PlayerGameMode(mode), abilities, slots, selected) = player.single().ok()?;
    if *mode != GameMode::Adventure || abilities.is_some_and(|flags| flags.may_build) {
        return None;
    }
    slots?.get(usize::from(selected?.0))
}

#[cfg_attr(mcrs_lint, mcrs::event_condition)]
fn held_rules_stale(
    player: Query<Holder, With<LocalPlayer>>,
    held: Query<(Ref<Kind>, Ref<Patch>)>,
    blocks: Option<Res<Blocks>>,
    registries: Option<Res<CurrentRegistries>>,
    items: Option<Res<ItemTable>>,
    rules: Res<HeldRules>,
) -> bool {
    let stack = wanted_stack(&player);
    stack != rules.stack
        || stack.is_some_and(|stack| {
            held.get(stack)
                .is_ok_and(|(kind, patch)| kind.is_changed() || patch.is_changed())
                || blocks.is_some_and(|blocks| blocks.is_changed())
                || registries.is_some_and(|registries| registries.is_changed())
                || items.is_some_and(|items| items.is_changed())
        })
}

fn bake_held_rules(
    player: Query<Holder, With<LocalPlayer>>,
    stacks: Option<Stacks>,
    blocks: Option<Res<Blocks>>,
    registries: Option<Res<CurrentRegistries>>,
    mut rules: ResMut<HeldRules>,
) {
    let stack = wanted_stack(&player);
    let view = stack
        .zip(stacks.as_ref())
        .and_then(|(stack, stacks)| stacks.view(stack));
    let lists = match (view, blocks, registries) {
        (Some(view), Some(blocks), Some(registries)) => {
            let bake = |value| HeldBlockPredicates::bake(value, &registries, &blocks.0);
            [
                Holds::<CanBreak>::get(&view).map(|list| bake(list.0)),
                Holds::<CanPlaceOn>::get(&view).map(|list| bake(list.0)),
            ]
            .map(Option::unwrap_or_default)
        }
        _ => Default::default(),
    };
    *rules = HeldRules { stack, lists };
}

#[derive(SystemParam)]
pub struct VanillaOutlineRule<'w, 's> {
    player: Query<'w, 's, (&'static PlayerGameMode, Option<&'static Abilities>), With<LocalPlayer>>,
    cats: Query<'w, 's, (&'static ClientEntity, &'static SyncedData, &'static Motion)>,
    visibility: Option<Res<'w, BlockOutlineVisibility>>,
    blocks: Option<Res<'w, Blocks>>,
    store: Option<Res<'w, ColumnStore>>,
    spectator_blocks: Option<Res<'w, SpectatorBlocks>>,
    held_rules: Res<'w, HeldRules>,
}

impl VanillaOutlineRule<'_, '_> {
    #[must_use]
    pub fn allows(&self, hit: &BlockHit) -> bool {
        if self.visibility.as_deref() == Some(&BlockOutlineVisibility::Hidden) {
            return false;
        }
        let (Some(blocks), Some(store)) = (self.blocks.as_deref(), self.store.as_deref()) else {
            return false;
        };
        let Ok((PlayerGameMode(mode), abilities)) = self.player.single() else {
            return false;
        };
        let state = store.block_or_air(hit.pos);
        if blocks
            .0
            .state(state)
            .flags
            .contains(BlockStateFlags::IS_AIR)
        {
            return false;
        }
        match mode {
            GameMode::Survival | GameMode::Creative => true,
            GameMode::Spectator => self.spectator_blocks.as_deref().is_some_and(|table| {
                table.is_target(
                    &blocks.0,
                    hit.pos,
                    |at| store.block_or_air(at),
                    |at| sitting_cat_in_box_above(&self.cats, at),
                )
            }),
            GameMode::Adventure => {
                abilities.is_some_and(|flags| flags.may_build)
                    || self
                        .held_rules
                        .lists
                        .iter()
                        .any(|list| list.matches(state, || None))
            }
        }
    }
}

fn write_target_outline(
    aimed: Query<&FrameTarget, With<LocalPlayer>>,
    rule: VanillaOutlineRule,
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    catalog: Option<Res<BlockCatalog>>,
    target: Single<(&mut Outline, &mut TargetOutline)>,
) {
    let (mut outline, mut target) = target.into_inner();
    let hit = match aimed.single() {
        Ok(FrameTarget(Some(Target::Block(hit)))) if rule.allows(hit) => Some(hit),
        _ => None,
    };
    let (Some(hit), Some(blocks), Some(store)) = (hit, blocks, store) else {
        outline.set_if_neq(Outline::EMPTY);
        target.set_if_neq(TargetOutline::default());
        return;
    };
    let state = store.block_or_air(hit.pos);
    let surface = if catalog.is_some_and(|catalog| catalog.is_translucent(state)) {
        OutlineSurface::Translucent
    } else {
        OutlineSurface::Solid
    };
    let block = Some((hit.pos, state));
    if target.block == block && outline.surface == surface && !blocks.is_changed() {
        return;
    }
    let shape = blocks.0.shape(blocks.0.state(state).selection_shape);
    let next = Outline::from_boxes(hit.pos, shape, surface);
    target.set_if_neq(TargetOutline {
        block: block.filter(|_| !next.edges.is_empty()),
    });
    outline.set_if_neq(next);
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
    use mcrs_minecraft_voxel_shape::Aabb;
    use mcrs_voxel::ColumnPos;

    #[derive(Resource, Default)]
    struct OutlineWrites(usize);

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
            .add_plugins(BlockOutlinePlugin);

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

    fn drawn(app: &mut App) -> (Outline, Option<(BlockPos, BlockStateId)>) {
        let world = app.world_mut();
        let (outline, target) = world
            .query::<(&Outline, &TargetOutline)>()
            .single(world)
            .unwrap();
        (outline.clone(), target.block())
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
        !drawn(&mut app).0.edges.is_empty()
    }

    #[test]
    fn target_outline_follows_mode_predicates_and_visibility() {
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
    fn target_outline_keeps_follows_and_clears_the_aimed_block() {
        let definitions = test_corpus().0.clone();
        let stone = definitions.default_state("minecraft:stone").unwrap();
        let slab = definitions.default_state("minecraft:stone_slab").unwrap();
        let hit_pos = BlockPos::new(1, 0, 1);

        let (mut app, player) = test_app(GameMode::Survival, hit_pos, stone);
        app.add_systems(
            Last,
            |changed: Query<(), Changed<Outline>>, mut writes: ResMut<OutlineWrites>| {
                writes.0 += changed.iter().count();
            },
        )
        .init_resource::<OutlineWrites>();
        let writes = |app: &App| app.world().resource::<OutlineWrites>().0;

        let expected = |height: f32| {
            let shape = Aabb {
                min: Vec3::ZERO,
                max: Vec3::new(1.0, height, 1.0),
            };
            Outline::from_boxes(hit_pos, &[shape], OutlineSurface::Solid)
        };

        app.update();
        let (outline, block) = drawn(&mut app);
        assert_eq!(outline, expected(1.0));
        assert_eq!(block, Some((hit_pos, stone)));
        assert_eq!(writes(&app), 1);

        app.update();
        assert_eq!(writes(&app), 1);

        app.world_mut()
            .resource_mut::<ColumnStore>()
            .set_block(hit_pos, slab);
        app.update();
        let (outline, block) = drawn(&mut app);
        assert_eq!(outline, expected(0.5));
        assert_eq!(block, Some((hit_pos, slab)));
        assert_eq!(writes(&app), 2);

        app.world_mut().entity_mut(player).insert(FrameTarget(None));
        app.update();
        assert_eq!(drawn(&mut app), (Outline::EMPTY, None));
        assert_eq!(writes(&app), 3);
    }
}
