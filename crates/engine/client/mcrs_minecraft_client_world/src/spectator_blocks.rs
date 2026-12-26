use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockEntry, BlockStateFlags, Blocks};
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_collision_shape::Aabb;
use mcrs_minecraft_core::{Direction, Rotation};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_visual::{ClientEntity, Motion, SyncedData};
use mcrs_voxel::{BlockPos, BlockStateId};

use crate::frame_target::FrameTargetSystems;

const MENU_BLOCKS: [&str; 21] = [
    "minecraft:crafting_table",
    "minecraft:cartography_table",
    "minecraft:smithing_table",
    "minecraft:loom",
    "minecraft:stonecutter",
    "minecraft:grindstone",
    "minecraft:anvil",
    "minecraft:chipped_anvil",
    "minecraft:damaged_anvil",
    "minecraft:enchanting_table",
    "minecraft:furnace",
    "minecraft:smoker",
    "minecraft:blast_furnace",
    "minecraft:brewing_stand",
    "minecraft:beacon",
    "minecraft:barrel",
    "minecraft:dispenser",
    "minecraft:dropper",
    "minecraft:hopper",
    "minecraft:crafter",
    "minecraft:shulker_box",
];
const PORTALS: [&str; 3] = [
    "minecraft:nether_portal",
    "minecraft:end_portal",
    "minecraft:end_gateway",
];
const CHESTS: [&str; 2] = ["minecraft:chest", "minecraft:trapped_chest"];
const SHULKER_BOX_SUFFIX: &str = "_shulker_box";
const COPPER_CHEST_SUFFIX: &str = "copper_chest";
const LECTERN: &str = "minecraft:lectern";
const HAS_BOOK: &str = "has_book";
const FACING: &str = "facing";
const TYPE: &str = "type";
const LEFT: &str = "left";
const RIGHT: &str = "right";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SpectatorBlock {
    #[default]
    Other,
    Target,
    Chest(Option<OtherHalf>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OtherHalf {
    dx: i32,
    dz: i32,
    state: BlockStateId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockRole {
    Other,
    Target,
    Chest,
    Lectern,
}

#[derive(Resource, Debug, Default)]
pub(crate) struct SpectatorBlocks(Vec<SpectatorBlock>);

pub struct SpectatorBlocksPlugin;

impl Plugin for SpectatorBlocksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpectatorBlocks>().add_systems(
            PostUpdate,
            index_spectator_blocks
                .run_if(resource_exists_and_changed::<Blocks>)
                .before(FrameTargetSystems),
        );
    }
}

fn index_spectator_blocks(blocks: Res<Blocks>, mut table: ResMut<SpectatorBlocks>) {
    *table = SpectatorBlocks::of(&blocks.0);
}

#[derive(SystemParam)]
pub struct SpectatorTargets<'w, 's> {
    table: Res<'w, SpectatorBlocks>,
    blocks: Option<Res<'w, Blocks>>,
    store: Option<Res<'w, ColumnStore>>,
    cats: Query<'w, 's, (&'static ClientEntity, &'static SyncedData, &'static Motion)>,
}

impl SpectatorTargets<'_, '_> {
    #[must_use]
    pub fn is_target(&self, pos: BlockPos) -> bool {
        self.blocks
            .as_deref()
            .zip(self.store.as_deref())
            .is_some_and(|(blocks, store)| {
                self.table.is_target(
                    &blocks.0,
                    pos,
                    |at| store.block_or_air(at),
                    |at| sitting_cat_in_box_above(&self.cats, at),
                )
            })
    }
}

impl SpectatorBlocks {
    fn of(definitions: &BlockDefinitions) -> Self {
        let mut states = vec![SpectatorBlock::Other; definitions.state_count()];
        for entry in definitions.blocks() {
            let role = block_role(entry.identifier.as_str());
            for offset in 0..entry.state_count {
                let Some(state) = entry.state_at(offset) else {
                    continue;
                };
                if let Some(slot) = states.get_mut(state.index()) {
                    *slot = state_role(entry, state, role);
                }
            }
        }
        SpectatorBlocks(states)
    }

    fn is_target(
        &self,
        definitions: &BlockDefinitions,
        pos: BlockPos,
        block_at: impl Fn(BlockPos) -> BlockStateId,
        sitting_cat_above: impl Fn(BlockPos) -> bool,
    ) -> bool {
        match self
            .0
            .get(block_at(pos).index())
            .copied()
            .unwrap_or_default()
        {
            SpectatorBlock::Other => false,
            SpectatorBlock::Target => true,
            SpectatorBlock::Chest(other) => {
                let blocked =
                    |at: BlockPos| lid_blocked(definitions, at, &block_at, &sitting_cat_above);
                !blocked(pos)
                    && !other.is_some_and(|half| {
                        let at = pos.offset(half.dx, 0, half.dz);
                        block_at(at) == half.state && blocked(at)
                    })
            }
        }
    }
}

fn sitting_cat_in_box_above(
    cats: &Query<(&ClientEntity, &SyncedData, &Motion)>,
    pos: BlockPos,
) -> bool {
    let above = DVec3::new(f64::from(pos.x), f64::from(pos.y + 1), f64::from(pos.z));
    let lid_box = Aabb::new(above, above + DVec3::ONE);
    cats.iter().any(|(client, data, motion)| {
        client.kind == EntityType::Cat
            && data.is_sitting()
            && client.dimensions(data).is_some_and(|size| {
                Aabb::of_body(motion.current.position, size.width, size.height).intersects(&lid_box)
            })
    })
}

fn lid_blocked(
    definitions: &BlockDefinitions,
    pos: BlockPos,
    block_at: &impl Fn(BlockPos) -> BlockStateId,
    sitting_cat_above: &impl Fn(BlockPos) -> bool,
) -> bool {
    definitions
        .state(block_at(pos.offset(0, 1, 0)))
        .flags
        .contains(BlockStateFlags::REDSTONE_CONDUCTOR)
        || sitting_cat_above(pos)
}

fn other_half(entry: &BlockEntry, state: BlockStateId) -> Option<OtherHalf> {
    let facing = Direction::HORIZONTAL.into_iter().find(|direction| {
        entry
            .value_of(state, FACING)
            .is_some_and(|v| v.renders_to(direction.name()))
    })?;
    let (other, toward) = if entry.value_of(state, TYPE)?.renders_to(LEFT) {
        (RIGHT, Rotation::Clockwise90.rotate(facing))
    } else if entry.value_of(state, TYPE)?.renders_to(RIGHT) {
        (LEFT, Rotation::Clockwise90.rotate(facing).opposite())
    } else {
        return None;
    };
    let step = toward.normal();
    Some(OtherHalf {
        dx: step.x,
        dz: step.z,
        state: entry.with_text(state, TYPE, other)?,
    })
}

fn block_role(id: &str) -> BlockRole {
    if MENU_BLOCKS.contains(&id) || PORTALS.contains(&id) || id.ends_with(SHULKER_BOX_SUFFIX) {
        BlockRole::Target
    } else if CHESTS.contains(&id) || id.ends_with(COPPER_CHEST_SUFFIX) {
        BlockRole::Chest
    } else if id == LECTERN {
        BlockRole::Lectern
    } else {
        BlockRole::Other
    }
}

fn state_role(entry: &BlockEntry, state: BlockStateId, role: BlockRole) -> SpectatorBlock {
    match role {
        BlockRole::Other => SpectatorBlock::Other,
        BlockRole::Target => SpectatorBlock::Target,
        BlockRole::Chest => SpectatorBlock::Chest(other_half(entry, state)),
        BlockRole::Lectern => {
            if entry
                .value_of(state, HAS_BOOK)
                .is_some_and(|value| value.renders_to("true"))
            {
                SpectatorBlock::Target
            } else {
                SpectatorBlock::Other
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use mcrs_minecraft_block::definition::build_block_definitions;
    use mcrs_minecraft_block_key::block_keys::Block;
    use mcrs_minecraft_entity_visual::Placement;

    use super::*;
    fn definitions() -> BlockDefinitions {
        let names: Vec<&str> = Block::ALL
            .iter()
            .map(|block| block.as_static_str())
            .collect();
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(
            std::fs::canonicalize("../../../..")
                .unwrap()
                .join("assets/mcrs/block_definition"),
        )
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| (path.display().to_string(), std::fs::read(&path).unwrap()))
        .collect();
        files.sort();
        build_block_definitions(&names, files).unwrap().0
    }

    #[test]
    fn chr_show_002_the_other_half_of_a_double_chest() {
        let definitions = definitions();
        let table = SpectatorBlocks::of(&definitions);
        let chest = definitions.block("minecraft:chest").unwrap();
        let stone = definitions.default_state("minecraft:stone").unwrap();
        let air = definitions.default_state("minecraft:air").unwrap();
        let half = |facing: &str, kind: &str| {
            let state = chest
                .with_text(chest.default_state_id, "facing", facing)
                .unwrap();
            chest.with_text(state, "type", kind).unwrap()
        };
        let at = BlockPos::new(0, 0, 0);
        #[rustfmt::skip]
        let cases = [
            ("north left, partner east", "north", "left", 1, 0, "right"),
            ("north right, partner west", "north", "right", -1, 0, "left"),
            ("south left, partner west", "south", "left", -1, 0, "right"),
            ("west left, partner north", "west", "left", 0, -1, "right"),
            ("east right, partner north", "east", "right", 0, -1, "left"),
            ("east left, partner south", "east", "left", 0, 1, "right"),
        ];
        for (name, facing, kind, dx, dz, other_kind) in cases {
            for (partner_blocked, expected) in [(true, false), (false, true)] {
                let own = half(facing, kind);
                let partner = half(facing, other_kind);
                let partner_at = at.offset(dx, 0, dz);
                let block_at = |pos: BlockPos| {
                    if pos == at {
                        own
                    } else if pos == partner_at {
                        partner
                    } else if pos == partner_at.offset(0, 1, 0) && partner_blocked {
                        stone
                    } else {
                        air
                    }
                };
                assert_eq!(
                    table.is_target(&definitions, at, block_at, |_| false),
                    expected,
                    "{name}"
                );
            }
        }
        let lone = half("north", "left");
        let wrong_facing = half("south", "right");
        let block_at = |pos: BlockPos| match (pos.x, pos.y) {
            (0, 0) => lone,
            (1, 0) => wrong_facing,
            (1, 1) => stone,
            _ => air,
        };
        assert!(
            table.is_target(&definitions, at, block_at, |_| false),
            "a mismatched neighbour is no half"
        );
    }

    #[test]
    fn chr_show_002_a_sitting_cat_blocks_either_half() {
        let definitions = definitions();
        let table = SpectatorBlocks::of(&definitions);
        let chest = definitions.block("minecraft:chest").unwrap();
        let air = definitions.default_state("minecraft:air").unwrap();
        let state = chest
            .with_text(chest.default_state_id, "facing", "north")
            .unwrap();
        let own = chest.with_text(state, "type", "left").unwrap();
        let partner = chest.with_text(state, "type", "right").unwrap();
        let at = BlockPos::new(0, 0, 0);
        let partner_at = BlockPos::new(1, 0, 0);
        let block_at = |pos: BlockPos| {
            if pos == at {
                own
            } else if pos == partner_at {
                partner
            } else {
                air
            }
        };
        let cases = [
            ("no cat", None, true),
            ("a cat above the chest", Some(at), false),
            ("a cat above the other half", Some(partner_at), false),
            ("a cat elsewhere", Some(BlockPos::new(5, 0, 0)), true),
        ];
        for (name, cat, expected) in cases {
            assert_eq!(
                table.is_target(&definitions, at, block_at, |pos| Some(pos) == cat),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn chr_show_002_the_spectator_target_blocks() {
        let definitions = definitions();
        let table = SpectatorBlocks::of(&definitions);
        let default = |name: &str| {
            definitions
                .default_state(&format!("minecraft:{name}"))
                .unwrap()
        };
        let lectern = definitions.block("minecraft:lectern").unwrap();
        let with_book = lectern
            .with_text(lectern.default_state_id, HAS_BOOK, "true")
            .unwrap();
        let without_book = lectern
            .with_text(lectern.default_state_id, HAS_BOOK, "false")
            .unwrap();
        let at = BlockPos::new(0, 0, 0);
        let cases = [
            ("crafting table", default("crafting_table"), "air", true),
            (
                "a coloured shulker box",
                default("red_shulker_box"),
                "stone",
                true,
            ),
            ("a lectern with a book", with_book, "air", true),
            ("a lectern without a book", without_book, "air", false),
            ("nether portal", default("nether_portal"), "air", true),
            ("a free chest", default("chest"), "air", true),
            ("a chest under glass", default("chest"), "glass", true),
            ("a chest under stone", default("chest"), "stone", false),
            ("a free copper chest", default("copper_chest"), "air", true),
            (
                "a copper chest under stone",
                default("copper_chest"),
                "stone",
                false,
            ),
            ("ender chest", default("ender_chest"), "air", false),
            ("fletching table", default("fletching_table"), "air", false),
            ("stone", default("stone"), "air", false),
        ];
        for (name, state, above, expected) in cases {
            let above = default(above);
            let block_at = |pos: BlockPos| if pos == at { state } else { above };
            assert_eq!(
                table.is_target(&definitions, at, block_at, |_| false),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn chr_show_002_a_sitting_cat_in_the_box_above_blocks_the_lid() {
        let lid = BlockPos::new(0, 0, 0);
        let cases = [
            ("sitting cat above", true, DVec3::new(0.5, 1.0, 0.5), true),
            (
                "standing cat above",
                false,
                DVec3::new(0.5, 1.0, 0.5),
                false,
            ),
            (
                "sitting cat touching the top",
                true,
                DVec3::new(0.5, 2.0, 0.5),
                false,
            ),
            (
                "sitting cat touching the side",
                true,
                DVec3::new(1.0 + f64::from(0.6_f32 / 2.0), 1.0, 0.5),
                false,
            ),
            (
                "sitting cat beside the chest",
                true,
                DVec3::new(0.5, 0.0, 0.5),
                false,
            ),
        ];
        for (name, sitting, position, expected) in cases {
            let mut world = World::new();
            world.spawn((
                ClientEntity {
                    network_id: 1,
                    uuid: mcrs_minecraft_protocol::uuid::Uuid::from_u128(1),
                    kind: EntityType::Cat,
                },
                SyncedData {
                    tame_flags: u8::from(sitting),
                    ..SyncedData::default()
                },
                Motion::new(Placement::new(position, 0.0, 0.0), DVec3::ZERO),
            ));
            let found = world
                .run_system_once(move |cats: Query<(&ClientEntity, &SyncedData, &Motion)>| {
                    sitting_cat_in_box_above(&cats, lid)
                })
                .unwrap();
            assert_eq!(found, expected, "{name}");
        }
    }
}
