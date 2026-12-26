use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use mcrs_minecraft_block::definition::{BlockStateFlags, Blocks};
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_session::{HudVisibility, LocalPlayer};
use mcrs_minecraft_client_world::block_target::{BlockHit, Target};
use mcrs_minecraft_client_world::frame_target::{FrameTarget, FrameTargetSystems};
use mcrs_minecraft_client_world::{SpectatorBlocksPlugin, SpectatorTargets};
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_item_shape::Holds;
use mcrs_minecraft_item_stack::{Kind, Patch};
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_location_predicate::{CanBreak, CanPlaceOn, HeldBlockPredicates};
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_render::block_outline::{Outline, OutlineSurface};
use mcrs_voxel::{BlockPos, BlockStateId};

use crate::block_catalog::BlockCatalog;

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
        app.init_resource::<HudVisibility>()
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
            (
                decide_target_outline
                    .run_if(any_with_component::<FrameTarget>.or_else(target_outlined)),
                write_target_outline.run_if(
                    any_match_filter::<Changed<TargetOutline>>
                        .or_else(resource_exists_and_changed::<Blocks>)
                        .or_else(resource_changed_or_removed::<BlockCatalog>),
                ),
            )
                .chain()
                .in_set(TargetOutlineSystems)
                .after(FrameTargetSystems),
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

type Holder = (Option<&'static Slots>, Option<&'static Selected>);

fn wanted_stack(player: &Query<Holder, With<LocalPlayer>>) -> Option<Entity> {
    let (slots, selected) = player.single().ok()?;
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
    hud: Res<'w, HudVisibility>,
    blocks: Option<Res<'w, Blocks>>,
    store: Option<Res<'w, ColumnStore>>,
    spectator_targets: SpectatorTargets<'w, 's>,
    held_rules: Res<'w, HeldRules>,
}

impl VanillaOutlineRule<'_, '_> {
    #[must_use]
    pub fn allows(&self, hit: &BlockHit) -> bool {
        if *self.hud == HudVisibility::Hidden {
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
            GameMode::Spectator => self.spectator_targets.is_target(hit.pos),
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

fn decide_target_outline(
    aimed: Query<&FrameTarget, With<LocalPlayer>>,
    rule: VanillaOutlineRule,
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    mut target: Single<&mut TargetOutline>,
) {
    let hit = match aimed.single() {
        Ok(FrameTarget(Some(Target::Block(hit)))) if rule.allows(hit) => Some(hit),
        _ => None,
    };
    let block = hit
        .zip(blocks)
        .zip(store)
        .and_then(|((hit, blocks), store)| {
            let state = store.block_or_air(hit.pos);
            let shape = blocks.0.shape(blocks.0.state(state).selection_shape);
            (!shape.is_empty()).then_some((hit.pos, state))
        });
    target.set_if_neq(TargetOutline { block });
}

fn write_target_outline(
    blocks: Option<Res<Blocks>>,
    catalog: Option<Res<BlockCatalog>>,
    target: Single<(&mut Outline, &TargetOutline)>,
) {
    let (mut outline, target) = target.into_inner();
    let next = match (target.block, blocks) {
        (Some((pos, state)), Some(blocks)) => {
            let surface = if catalog.is_some_and(|catalog| catalog.is_translucent(state)) {
                OutlineSurface::Translucent
            } else {
                OutlineSurface::Solid
            };
            let shape = blocks.0.shape(blocks.0.state(state).selection_shape);
            Outline::from_boxes(pos, shape, surface)
        }
        _ => Outline::EMPTY,
    };
    outline.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_client_column::Column;
    use mcrs_minecraft_client_session_fixtures::{TestSession, air_section};
    use mcrs_minecraft_client_world::block_target::BlockHit;
    use mcrs_minecraft_core::Direction;
    use mcrs_minecraft_engine_slots::InSlot;
    use mcrs_minecraft_item_registries::registry_names::RegistryNames;
    use mcrs_minecraft_item_stack::{Count, Kind, Patch};
    use mcrs_minecraft_item_stack_saved::read_saved_patch;
    use mcrs_minecraft_item_table::ItemTable;
    use mcrs_minecraft_registry_fixtures::{test_corpus, test_registries};
    use mcrs_minecraft_volume::ColumnLayout;
    use mcrs_minecraft_voxel_shape::Aabb;
    use mcrs_voxel::ColumnPos;

    #[derive(Resource, Default)]
    struct OutlineWrites(usize);

    fn predicate_patch(snbt: &str) -> Patch {
        let items = ItemTable::leak([]);
        let names = RegistryNames::new(test_registries(), &items);
        let saved = mcrs_minecraft_snbt::parse_compound(snbt).unwrap();
        read_saved_patch(&saved, &names).unwrap()
    }

    fn test_session(mode: GameMode, hit_pos: BlockPos, state: BlockStateId) -> TestSession {
        let mut store = ColumnStore::default();
        store.enter(ColumnLayout::new(0, 16).unwrap());
        store.insert(
            ColumnPos::new(0, 0),
            Column::unlit(0, vec![air_section(0); 16]),
        );
        store.set_block(hit_pos, state);

        let mut session = TestSession::new(
            BlockOutlinePlugin,
            (
                LocalPlayer,
                PlayerGameMode(mode),
                FrameTarget(Some(Target::Block(BlockHit {
                    pos: hit_pos,
                    face: Direction::Up,
                    point: bevy::math::DVec3::new(1.5, 1.0, 1.5),
                }))),
            ),
        );
        session
            .app
            .insert_resource(ItemTable::leak([]))
            .insert_resource(store);
        session
    }

    fn drawn(app: &mut App) -> (Outline, Option<(BlockPos, BlockStateId)>) {
        let world = app.world_mut();
        let (outline, target) = world
            .query::<(&Outline, &TargetOutline)>()
            .single(world)
            .unwrap();
        (outline.clone(), target.block())
    }

    fn equip_patch(session: &mut TestSession, snbt: &str) {
        session.insert((Slots::new(9), Selected(0)));
        session.app.world_mut().spawn((
            Kind(0),
            Count::new(1).unwrap(),
            predicate_patch(snbt),
            InSlot::new_raw(session.player, 0),
        ));
    }

    fn run_outline_case(
        visibility: HudVisibility,
        mode: GameMode,
        may_build: Option<bool>,
        state: BlockStateId,
        held: Option<&str>,
    ) -> bool {
        let mut session = test_session(mode, BlockPos::new(1, 0, 1), state);
        *session.app.world_mut().resource_mut::<HudVisibility>() = visibility;
        if let Some(may_build) = may_build {
            session.insert(Abilities {
                may_build,
                ..Abilities::new(mode)
            });
        }
        if let Some(snbt) = held {
            equip_patch(&mut session, snbt);
        }
        session.app.update();
        !drawn(&mut session.app).0.edges.is_empty()
    }

    #[test]
    fn target_outline_follows_mode_predicates_and_visibility() {
        use GameMode::{Adventure, Creative, Spectator, Survival};
        use HudVisibility::{Hidden, Shown};

        let definitions = &test_corpus().0;
        let stone = definitions.default_state("minecraft:stone").unwrap();
        let air = definitions.default_state("minecraft:air").unwrap();
        let chest = definitions.default_state("minecraft:chest").unwrap();
        let portal = definitions
            .default_state("minecraft:nether_portal")
            .unwrap();
        let can_break = r#"{"minecraft:can_break": [{blocks: "minecraft:stone"}]}"#;
        let can_place_on = r#"{"minecraft:can_place_on": [{blocks: "minecraft:stone"}]}"#;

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
                Some(can_break),
                true,
            ),
            (
                "adventure can_place_on",
                Shown,
                Adventure,
                Some(false),
                stone,
                Some(can_place_on),
                true,
            ),
            (
                "adventure wrong block",
                Shown,
                Adventure,
                Some(false),
                chest,
                Some(can_break),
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
                run_outline_case(visibility, mode, may_build, state, held),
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

        let mut session = test_session(GameMode::Survival, hit_pos, stone);
        let app = &mut session.app;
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
        let (outline, block) = drawn(app);
        assert_eq!(outline, expected(1.0));
        assert_eq!(block, Some((hit_pos, stone)));
        assert_eq!(writes(app), 1);

        app.update();
        assert_eq!(writes(app), 1);

        app.world_mut()
            .resource_mut::<ColumnStore>()
            .set_block(hit_pos, slab);
        app.update();
        let (outline, block) = drawn(app);
        assert_eq!(outline, expected(0.5));
        assert_eq!(block, Some((hit_pos, slab)));
        assert_eq!(writes(app), 2);

        session.insert(FrameTarget(None));
        let app = &mut session.app;
        app.update();
        assert_eq!(drawn(app), (Outline::EMPTY, None));
        assert_eq!(writes(app), 3);
    }
}
