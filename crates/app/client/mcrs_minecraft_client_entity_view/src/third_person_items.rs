use core::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use glam::{Affine3A, DVec3, Mat3, Mat4, Vec3};
use mcrs_minecraft_client_player::LocalPlayerBody;
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_engine_slots::{Selected, Slots};
use mcrs_minecraft_entity_animation::{Pose, PoseBinding, PoseBone, Rig};
use mcrs_minecraft_entity_model::{BakedGeometry, BonePose};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_view::{
    CpuAnimation, EntityAssets, EntityClock, EntitySlot, EntitySlotSystems, EntityViews,
    PlayerModel,
};
use mcrs_minecraft_entity_visual::{ClientEntity, Equipment, Living, Motion, SyncedData};
use mcrs_minecraft_entity_visual_frame::EntityLight;
use mcrs_minecraft_inventory_player::OFF_HAND;
use mcrs_minecraft_item_equipment::EquipmentSlot;
use mcrs_minecraft_item_model::case_links::CaseLinks;
use mcrs_minecraft_item_model::item_model_asset::DisplayContext;
use mcrs_minecraft_item_model::item_model_bake::ItemModels;
use mcrs_minecraft_item_model::item_model_context::ItemModelContext;
use mcrs_minecraft_item_stack::{Count, ItemStack, ItemTemplate, Kind, Patch};
use mcrs_minecraft_item_table::{ItemTable, StackWithTable};
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_render_viewmodel::{
    HandSide, SpecialQuad, WorldHeldItems, WorldItemVertex, WorldSpecialVertex,
    append_special_model_quads, append_world_item_vertices, append_world_special_vertices,
};
use mcrs_minecraft_trig as trig;
use mcrs_molang_vm::ScalarVm;

pub struct ThirdPersonItemsPlugin;

impl Plugin for ThirdPersonItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldHeldItems>().add_systems(
            PostUpdate,
            sync_third_person_held_items.after(EntitySlotSystems),
        );
    }
}

fn hand_bone_index(geometry: &BakedGeometry, side: HandSide) -> Option<usize> {
    let (primary, fallback) = match side {
        HandSide::Right => ("right_item", "right_arm"),
        HandSide::Left => ("left_item", "left_arm"),
    };
    geometry
        .bones
        .iter()
        .position(|bone| bone.name == primary)
        .or_else(|| geometry.bones.iter().position(|bone| bone.name == fallback))
}

fn hand_transform_from_bones(
    geometry: &BakedGeometry,
    transforms: &[Affine3A],
    side: HandSide,
    entity_position: DVec3,
    body_yaw_deg: f32,
    entity_scale: f32,
) -> Option<([i32; 3], Mat4)> {
    let bone_index = hand_bone_index(geometry, side)?;
    let bone = geometry.bones.get(bone_index)?;
    let bone_affine = *transforms.get(bone_index)?;

    let block_ivec = entity_position.floor().as_ivec3();
    let frac = (entity_position - block_ivec.as_dvec3()).as_vec3();
    let entity_linear =
        Mat3::from_rotation_y((180.0 - body_yaw_deg).to_radians()) * (entity_scale / 16.0);
    let entity_translation = frac + entity_linear * Vec3::new(0.0, 0.016, 0.0);
    let entity_to_block = Mat4::from_mat3_translation(entity_linear, entity_translation);

    let bone_at_pivot = Mat4::from(bone_affine) * Mat4::from_translation(bone.pivot);
    let hand_attachment = Mat4::from_scale(Vec3::splat(16.0))
        * Mat4::from_rotation_x(-FRAC_PI_2)
        * Mat4::from_rotation_y(PI);

    Some((
        block_ivec.to_array(),
        entity_to_block * bone_at_pivot * hand_attachment,
    ))
}

#[must_use]
pub fn posed_hand_item_transform(
    geometry: &BakedGeometry,
    binding: &PoseBinding,
    pose: &Pose,
    side: HandSide,
    entity_position: DVec3,
    body_yaw_deg: f32,
    entity_scale: f32,
) -> Option<([i32; 3], Mat4)> {
    let transforms = binding.model_transforms(geometry, pose);
    hand_transform_from_bones(
        geometry,
        &transforms,
        side,
        entity_position,
        body_yaw_deg,
        entity_scale,
    )
}

fn select_player_geometry<'a>(
    geometries: &'a [Option<BakedGeometry>],
    model: Option<&PlayerModel>,
) -> Option<(bool, &'a BakedGeometry)> {
    let want_slim = matches!(model, Some(PlayerModel::Slim));
    if want_slim
        && let Some(found) = geometries
            .iter()
            .flatten()
            .find(|geo| geo.identifier.contains("slim"))
    {
        return Some((true, found));
    }
    geometries
        .iter()
        .flatten()
        .find(|geo| !geo.identifier.contains("slim"))
        .map(|geo| (false, geo))
        .or_else(|| {
            geometries
                .iter()
                .flatten()
                .next()
                .map(|geo| (want_slim, geo))
        })
}

fn stack_from_entity(
    stack_entity: Option<Entity>,
    stacks: &Query<(&Kind, &Count, &Patch)>,
    table: &ItemTable,
) -> Option<ItemStack> {
    let entity = stack_entity?;
    let (kind, count, patch) = stacks.get(entity).ok()?;
    let mut template = ItemTemplate::new(*kind, *count);
    *template.patch_mut() = patch.clone();
    Some(ItemStack::normalize(template, table.prototypes()))
}

#[derive(Clone, Copy)]
struct ItemSources<'a> {
    item_models: &'a ItemModels,
    table: &'a ItemTable,
    registries: Option<&'a CurrentRegistries>,
    links: Option<&'a CaseLinks>,
}

struct HandPlacement {
    block: [i32; 3],
    hand_matrix: Mat4,
    light: [f32; 2],
    display_context: DisplayContext,
    using_item: bool,
}

fn append_hand_item(
    stack: &ItemStack,
    placement: &HandPlacement,
    sources: ItemSources<'_>,
    scratch: &mut PoseScratch,
) {
    let view = StackWithTable::new(stack, sources.table);
    let context =
        ItemModelContext::new(placement.display_context).with_using(placement.using_item, 0, 0);
    let resolved = sources.item_models.resolve_stack(
        view,
        sources.registries.map(|registries| &**registries),
        sources.links,
        context,
    );
    for layer in &resolved.layers {
        let Some(baked) = sources.item_models.model(layer.model) else {
            continue;
        };
        let transform = placement.hand_matrix * baked.context_matrix(placement.display_context);
        append_world_item_vertices(
            &baked.quads,
            &layer.tints,
            placement.block,
            transform,
            placement.light,
            &mut scratch.items,
        );
    }
    for special in &resolved.specials {
        let display_xform = sources
            .item_models
            .model(special.properties)
            .map_or(Mat4::IDENTITY, |props| {
                props.context_matrix(placement.display_context)
            });
        scratch.special_quads.clear();
        append_special_model_quads(&special.model, &mut scratch.special_quads);
        let transform = placement.hand_matrix * display_xform * special.transform;
        append_world_special_vertices(
            &scratch.special_quads,
            placement.block,
            transform,
            placement.light,
            &mut scratch.specials,
        );
    }
}

struct CachedBinding {
    definition: u16,
    slim: bool,
    binding: PoseBinding,
}

struct PoseScratch {
    vm: ScalarVm,
    pose: Pose,
    bone_poses: Vec<BonePose>,
    bone_transforms: Vec<Affine3A>,
    bindings: Vec<CachedBinding>,
    special_quads: Vec<SpecialQuad>,
    items: Vec<WorldItemVertex>,
    specials: Vec<WorldSpecialVertex>,
}

impl Default for PoseScratch {
    fn default() -> Self {
        Self {
            vm: ScalarVm::new(),
            pose: Pose { bones: Vec::new() },
            bone_poses: Vec::new(),
            bone_transforms: Vec::new(),
            bindings: Vec::new(),
            special_quads: Vec::new(),
            items: Vec::new(),
            specials: Vec::new(),
        }
    }
}

impl PoseScratch {
    fn binding_index(
        &mut self,
        definition: u16,
        slim: bool,
        rig: &Rig,
        geometry: &BakedGeometry,
    ) -> usize {
        if let Some(index) = self
            .bindings
            .iter()
            .position(|entry| entry.definition == definition && entry.slim == slim)
        {
            return index;
        }
        let index = self.bindings.len();
        self.bindings.push(CachedBinding {
            definition,
            slim,
            binding: PoseBinding::new(rig, geometry),
        });
        index
    }

    fn evaluate_bones(
        &mut self,
        definition: u16,
        slim: bool,
        rig: &Rig,
        geometry: &BakedGeometry,
        animation: &mut CpuAnimation,
    ) {
        let index = self.binding_index(definition, slim, rig, geometry);
        self.pose.bones.clear();
        self.pose.bones.resize(rig.bones.len(), PoseBone::REST);
        if let Some(entry) = self.bindings.get(index) {
            animation
                .0
                .pose(rig, &mut self.vm, &entry.binding, &mut self.pose);
            entry.binding.model_transforms_into(
                geometry,
                &self.pose,
                &mut self.bone_poses,
                &mut self.bone_transforms,
            );
        }
    }
}

type PlayerBodyQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static ClientEntity,
        &'static Motion,
        &'static SyncedData,
        Option<&'static Living>,
        Option<&'static Equipment>,
        Option<&'static EntityLight>,
        Option<&'static EntityViews>,
        Option<&'static PlayerModel>,
        Option<&'static EntitySlot>,
        Option<&'static mut CpuAnimation>,
        Has<LocalPlayerBody>,
    ),
>;

fn player_body_yaw(living: Option<&Living>, motion: &Motion, partial_tick: f32) -> f32 {
    if let Some(living) = living {
        trig::wrap_degrees(trig::alerp(
            partial_tick,
            living.previous_body_yaw,
            living.body_yaw,
        ))
    } else {
        trig::wrap_degrees(trig::alerp(
            partial_tick,
            motion.previous.yaw,
            motion.current.yaw,
        ))
    }
}

fn equipment_hands(
    equipment: Option<&Equipment>,
    table: &ItemTable,
) -> (Option<ItemStack>, Option<ItemStack>) {
    let main = equipment
        .and_then(|eq| eq.get(EquipmentSlot::MainHand))
        .map(|template| ItemStack::normalize(template.clone(), table.prototypes()));
    let off = equipment
        .and_then(|eq| eq.get(EquipmentSlot::OffHand))
        .map(|template| ItemStack::normalize(template.clone(), table.prototypes()));
    (main, off)
}

struct PosedPlayer<'a> {
    geometry: &'a BakedGeometry,
    position: DVec3,
    body_yaw: f32,
    scale: f32,
    light: [f32; 2],
    using: bool,
    active_offhand: bool,
}

fn append_player_hands(
    player: &PosedPlayer<'_>,
    main_stack: Option<&ItemStack>,
    off_stack: Option<&ItemStack>,
    sources: ItemSources<'_>,
    scratch: &mut PoseScratch,
) {
    for (side, stack, display_context, using_item) in [
        (
            HandSide::Right,
            main_stack,
            DisplayContext::ThirdpersonRighthand,
            player.using && !player.active_offhand,
        ),
        (
            HandSide::Left,
            off_stack,
            DisplayContext::ThirdpersonLefthand,
            player.using && player.active_offhand,
        ),
    ] {
        let Some(stack) = stack else {
            continue;
        };
        let Some((block, hand_matrix)) = hand_transform_from_bones(
            player.geometry,
            &scratch.bone_transforms,
            side,
            player.position,
            player.body_yaw,
            player.scale,
        ) else {
            continue;
        };
        let placement = HandPlacement {
            block,
            hand_matrix,
            light: player.light,
            display_context,
            using_item,
        };
        append_hand_item(stack, &placement, sources, scratch);
    }
}

type WorldItemResources<'w> = (
    Option<Res<'w, EntityAssets>>,
    Option<Res<'w, EntityClock>>,
    Option<Res<'w, ItemModels>>,
    Option<Res<'w, ItemTable>>,
    Option<Res<'w, CurrentRegistries>>,
    Option<Res<'w, CaseLinks>>,
);

fn flush_held_items(held: &mut WorldHeldItems, scratch: &PoseScratch) {
    if held.item_vertices != scratch.items || held.special_vertices != scratch.specials {
        held.item_vertices.clear();
        held.item_vertices.extend_from_slice(&scratch.items);
        held.special_vertices.clear();
        held.special_vertices.extend_from_slice(&scratch.specials);
        held.revision = held.revision.wrapping_add(1);
    }
}

fn sync_third_person_held_items(
    mut held: ResMut<WorldHeldItems>,
    resources: WorldItemResources<'_>,
    local_player: Query<(&Slots, &Selected), With<Player>>,
    stacks: Query<(&Kind, &Count, &Patch)>,
    mut bodies: PlayerBodyQuery<'_, '_>,
    mut scratch: Local<PoseScratch>,
) {
    scratch.items.clear();
    scratch.specials.clear();

    let (entity_assets, clock, item_models, table, registries, links) = resources;
    let (Some(entity_assets), Some(item_models), Some(table)) = (
        entity_assets.as_deref(),
        item_models.as_deref(),
        table.as_deref(),
    ) else {
        flush_held_items(&mut held, &scratch);
        return;
    };

    let sources = ItemSources {
        item_models,
        table,
        registries: registries.as_deref(),
        links: links.as_deref(),
    };
    let partial_tick = clock.map_or(0.0, |clock| clock.partial_tick);
    let local_hands = local_player.single().ok().map(|(slots, selected)| {
        let main = stack_from_entity(slots.get(usize::from(selected.0)), &stacks, table);
        let off = stack_from_entity(slots.get(usize::from(OFF_HAND)), &stacks, table);
        (main, off)
    });

    for (
        client,
        motion,
        data,
        living,
        equipment,
        entity_light,
        views,
        model,
        slot,
        animation,
        is_local,
    ) in &mut bodies
    {
        if client.kind != EntityType::Player
            || views.is_some_and(|views| (views.0 & EntityViews::WORLD.0) == 0)
            || (!is_local && data.is_invisible())
        {
            continue;
        }
        let remote_hands = (!is_local).then(|| equipment_hands(equipment, table));
        let (main_stack, off_stack) = if is_local {
            match local_hands.as_ref() {
                Some((main, off)) => (main.as_ref(), off.as_ref()),
                None => (None, None),
            }
        } else {
            match remote_hands.as_ref() {
                Some((main, off)) => (main.as_ref(), off.as_ref()),
                None => (None, None),
            }
        };
        if main_stack.is_none() && off_stack.is_none() {
            continue;
        }
        let (Some(slot), Some(mut animation)) = (slot, animation) else {
            continue;
        };
        let Some(pack_entity) = entity_assets
            .pack
            .entities
            .get(usize::from(slot.definition))
        else {
            continue;
        };
        let Some((slim, geometry)) = select_player_geometry(&pack_entity.geometries, model) else {
            continue;
        };

        scratch.evaluate_bones(
            slot.definition,
            slim,
            &pack_entity.rig,
            geometry,
            animation.bypass_change_detection(),
        );

        let sampled = entity_light.copied().unwrap_or(EntityLight::OPEN_SKY);
        let posed = PosedPlayer {
            geometry,
            position: motion.frame_position(partial_tick),
            body_yaw: player_body_yaw(living, motion, partial_tick),
            scale: (data.scale as f32).max(0.01),
            light: [
                f32::from(sampled.block.min(15)) * 16.0,
                f32::from(sampled.sky.min(15)) * 16.0,
            ],
            using: data.is_using_item(),
            active_offhand: (data.living_flags & (1 << 1)) != 0,
        };
        append_player_hands(&posed, main_stack, off_stack, sources, &mut scratch);
    }

    flush_held_items(&mut held, &scratch);
}
