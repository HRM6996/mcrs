use bevy::color::Srgba;
use bevy::math::{IVec3, Vec3};
use bevy::prelude::*;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_terrain::block_outline::{TargetOutline, TargetOutlineSystems};
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_render::block_outline::{
    Outline, OutlineStyle, OutlineSurface, Stroke, StrokeWidth,
};
use mcrs_minecraft_voxel_shape::Aabb;
use mcrs_voxel::{BlockPos, BlockStateId};

const VEIN_LIMIT: usize = 64;

const AIMED: Stroke = Stroke {
    color: Srgba::WHITE,
    width: StrokeWidth::Scaled(4.0),
};

const VEIN: Stroke = Stroke {
    color: Srgba::new(1.0, 0.75, 0.1, 1.0),
    width: StrokeWidth::Pixels(3.0),
};

#[derive(Component)]
struct VeinOutline;

pub(crate) struct OreVeinOutlinePlugin;

impl Plugin for OreVeinOutlinePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (
                restyle_target.run_if(any_match_filter::<Added<TargetOutline>>),
                outline_vein.run_if(any_match_filter::<Changed<TargetOutline>>),
            )
                .after(TargetOutlineSystems),
        );
        app.world_mut().spawn((
            VeinOutline,
            Outline::EMPTY,
            OutlineStyle {
                normal: VEIN,
                ..OutlineStyle::default()
            },
        ));
    }
}

// Only the normal look changes, so the high-contrast option keeps its own strokes.
fn restyle_target(mut style: Single<&mut OutlineStyle, With<TargetOutline>>) {
    style.normal = AIMED;
}

fn outline_vein(
    target: Single<&TargetOutline>,
    mut vein: Single<&mut Outline, With<VeinOutline>>,
    blocks: Option<Res<Blocks>>,
    registries: Option<Res<CurrentRegistries>>,
    store: Option<Res<ColumnStore>>,
) {
    let next = match (target.block(), blocks, registries, store) {
        (Some((origin, state)), Some(blocks), Some(registries), Some(store))
            if is_ore(&blocks, &registries, state) =>
        {
            let block = blocks.0.block_index(state);
            let boxes: Vec<Aabb> = connected(origin, |pos| {
                blocks.0.block_index(store.block_or_air(pos)) == block
            })
            .into_iter()
            .map(|pos| unit_box(origin, pos))
            .collect();
            Outline::from_boxes(origin, &boxes, OutlineSurface::Solid)
        }
        _ => Outline::EMPTY,
    };
    vein.set_if_neq(next);
}

// The game has no single tag for all ores. It has one block tag for each metal and gem.
fn is_ore(blocks: &Blocks, registries: &CurrentRegistries, state: BlockStateId) -> bool {
    let (Some(block), Some(tags)) = (blocks.0.block_index(state), registries.tags::<Block>())
    else {
        return false;
    };
    tags.iter()
        .any(|(tag, name)| name.path().ends_with("_ores") && tags.contains(tag, block))
}

fn connected(origin: BlockPos, same: impl Fn(BlockPos) -> bool) -> Vec<BlockPos> {
    const FACES: [IVec3; 6] = [
        IVec3::X,
        IVec3::NEG_X,
        IVec3::Y,
        IVec3::NEG_Y,
        IVec3::Z,
        IVec3::NEG_Z,
    ];
    let mut found = vec![origin];
    let mut visited = 0;
    while let Some(&from) = found.get(visited) {
        visited += 1;
        for face in FACES {
            let next = from + face;
            if found.len() < VEIN_LIMIT && !found.contains(&next) && same(next) {
                found.push(next);
            }
        }
    }
    found
}

fn unit_box(origin: BlockPos, pos: BlockPos) -> Aabb {
    let min = Vec3::new(
        (pos.x - origin.x) as f32,
        (pos.y - origin.y) as f32,
        (pos.z - origin.z) as f32,
    );
    Aabb {
        min,
        max: min + Vec3::ONE,
    }
}
