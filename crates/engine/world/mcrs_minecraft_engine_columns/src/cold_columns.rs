use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::event::{EntityEvent, EventPattern};
use bevy_ecs::lifecycle::{Insert, Remove};
use bevy_ecs::message::MessageReader;
use bevy_ecs::prelude::{Commands, Has, Local, On, Query, Res, ResMut, Single, With};
use bevy_ecs::resource::Resource;
use mcrs_minecraft_engine_block_update::BlockPlaced;
use mcrs_minecraft_engine_column_lifecycle::{ColumnCoverage, ColumnLoading};
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_section::{
    BlockEntityInSection, ColumnIndex, ColumnSections, SectionIndex, SectionLookup, SectionStage,
};
use mcrs_voxel::{ColumnPos, SectionPos};

use crate::column_snapshot::{ColumnSnapshots, section_rows};
use crate::column_store::ColumnStoreLink;
use crate::scheduled_ticks::{HandedTicks, ScheduledTicks};
use crate::section_edits::SectionEdits;
use crate::stored_column::{
    BlockEntityPos, CustomBlockEntity, LandedCustomBlockEntity, SavedLight,
};
use crate::stored_columns_landing::TakenFromStore;
use mcrs_minecraft_anvil::StoredColumn;
use mcrs_minecraft_engine_bus::GameTime;
use mcrs_minecraft_random_tick::GameTick;

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveRequest {
    Dirty,
    All,
    Last,
}

impl SaveRequest {
    #[must_use]
    pub fn writes_all(self) -> bool {
        matches!(self, Self::All | Self::Last)
    }
}

pub(crate) fn mark_changed_sections(
    mut placed: MessageReader<BlockPlaced>,
    mut sections: Query<(&mut SectionEdits, Option<&mut SavedLight>)>,
) {
    for placed in placed.read() {
        if let Ok((mut edits, light)) = sections.get_mut(placed.chunk) {
            edits.set_if_neq(SectionEdits::Unsaved);
            if let Some(mut light) = light {
                light.set_if_neq(SavedLight::Stale);
            }
        }
    }
}

pub(crate) fn mark_block_entity<E: EventPattern<Event: EntityEvent>>(
    changed: On<E>,
    links: Query<&BlockEntityInSection>,
    mut edits: Query<&mut SectionEdits>,
) {
    if let Ok(&BlockEntityInSection(section)) = links.get(changed.event_target())
        && let Ok(mut edits) = edits.get_mut(section)
    {
        edits.set_if_neq(SectionEdits::Unsaved);
    }
}

fn resolve_section(
    in_section: Option<&BlockEntityInSection>,
    pos: Option<&BlockEntityPos>,
    in_dim: Option<&InDimension>,
    indices: &Query<&SectionIndex>,
) -> Option<Entity> {
    if let Some(link) = in_section {
        return Some(link.0);
    }
    let dim = in_dim?.0;
    let pos = pos?.0;
    indices.get(dim).ok()?.get(SectionPos::from(pos))
}

type CustomBlockEntityLink = (
    Option<&'static BlockEntityInSection>,
    Option<&'static BlockEntityPos>,
    Option<&'static InDimension>,
    Has<LandedCustomBlockEntity>,
);

fn mark_loaded_section_unsaved(
    section: Entity,
    mut sections: Query<(&SectionStage, &mut SectionEdits)>,
) {
    if let Ok((stage, mut edits)) = sections.get_mut(section)
        && *stage == SectionStage::Loaded
    {
        edits.set_if_neq(SectionEdits::Unsaved);
    }
}

fn mark_section_unsaved(
    in_section: Option<&BlockEntityInSection>,
    pos: Option<&BlockEntityPos>,
    in_dim: Option<&InDimension>,
    indices: &Query<&SectionIndex>,
    sections: Query<(&SectionStage, &mut SectionEdits)>,
) {
    let Some(section) = resolve_section(in_section, pos, in_dim, indices) else {
        return;
    };
    mark_loaded_section_unsaved(section, sections);
}

pub(crate) fn mark_custom_block_entity_inserted(
    event: On<Insert<CustomBlockEntity>>,
    entities: Query<CustomBlockEntityLink>,
    indices: Query<&SectionIndex>,
    mut sections: Query<(&SectionStage, &mut SectionEdits)>,
    mut commands: Commands,
) {
    let Ok((in_section, pos, in_dim, landed)) = entities.get(event.entity) else {
        return;
    };
    if landed {
        commands
            .entity(event.entity)
            .remove::<LandedCustomBlockEntity>();
        return;
    }
    mark_section_unsaved(in_section, pos, in_dim, &indices, sections.reborrow());
}

pub(crate) fn mark_custom_block_entity_linked(
    event: On<Insert<BlockEntityInSection>>,
    links: Query<(&BlockEntityInSection, Has<LandedCustomBlockEntity>), With<CustomBlockEntity>>,
    mut sections: Query<(&SectionStage, &mut SectionEdits)>,
) {
    let Ok((in_section, landed)) = links.get(event.entity) else {
        return;
    };
    if landed {
        return;
    }
    mark_loaded_section_unsaved(in_section.0, sections.reborrow());
}

pub(crate) fn mark_custom_block_entity_removed(
    event: On<Remove<CustomBlockEntity>>,
    entities: Query<CustomBlockEntityLink>,
    indices: Query<&SectionIndex>,
    mut sections: Query<(&SectionStage, &mut SectionEdits)>,
) {
    let Ok((in_section, pos, in_dim, landed)) = entities.get(event.entity) else {
        return;
    };
    if landed {
        return;
    }
    mark_section_unsaved(in_section, pos, in_dim, &indices, sections.reborrow());
}
type SectionMarks = (
    &'static SectionStage,
    Has<TakenFromStore>,
    &'static SectionEdits,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Unchanged,
    Kept,
    Generated,
}

fn cooled(
    coverage: &mut MessageReader<ColumnCoverage>,
    loading: &ColumnLoading,
    out: &mut Vec<ColumnPos>,
) {
    out.clear();
    out.extend(
        coverage
            .read()
            .filter_map(|change| match *change {
                ColumnCoverage::Left(column) => Some(column),
                ColumnCoverage::Entered(_) | ColumnCoverage::Unlit(_) => None,
            })
            .filter(|&column| !loading.is_column_loaded(column)),
    );
    out.sort_unstable();
    out.dedup();
}

pub(crate) fn report_cold_columns(
    mut coverage: MessageReader<ColumnCoverage>,
    loading: Option<Single<&ColumnLoading>>,
    mut store: ResMut<ColumnStoreLink>,
    mut columns: Local<Vec<ColumnPos>>,
) {
    let Some(loading) = loading else {
        coverage.clear();
        return;
    };
    cooled(&mut coverage, &loading, &mut columns);
    for &column in &*columns {
        store.check_written(column);
    }
}

pub(crate) fn write_cold_columns(
    mut coverage: MessageReader<ColumnCoverage>,
    dims: Option<Single<(&ColumnLoading, &ColumnIndex)>>,
    columns: Query<&ColumnSections>,
    marks: Query<SectionMarks>,
    snapshots: ColumnSnapshots,
    mut store: ResMut<ColumnStoreLink>,
    mut scheduled: ResMut<ScheduledTicks>,
    time: Res<GameTime>,
    mut cold: Local<Vec<ColumnPos>>,
) {
    let now = GameTick(time.0);
    let Some(dims) = dims else {
        coverage.clear();
        return;
    };
    let (loading, index) = dims.into_inner();
    cooled(&mut coverage, loading, &mut cold);
    for &column in &*cold {
        let Some(slot) = index.get(&column) else {
            continue;
        };
        let Ok(column_sections) = columns.get(slot.entity) else {
            continue;
        };
        let Some(rows) = section_rows(column_sections) else {
            continue;
        };
        let taken = scheduled.take_column(column, rows, now);
        let Some(origin) = origin(column_sections, &marks) else {
            continue;
        };
        match origin {
            Origin::Unchanged if !taken.changed => continue,
            Origin::Unchanged | Origin::Generated | Origin::Kept => {}
        }
        if let Some(stored) = snapshots.take_saved(slot.entity) {
            store.put(column, restamp(stored, taken, now));
        }
    }
}

fn restamp(mut stored: StoredColumn, handed: HandedTicks, now: GameTick) -> StoredColumn {
    stored.last_update = now.0;
    stored.ticks = handed.ticks;
    stored
}

#[cfg_attr(
    mcrs_lint,
    expect(
        mcrs::alloc_in_tick,
        reason = "runs only on a save request, and each snapshot moves into the column store"
    )
)]
<<<<<<< HEAD
#[cfg_attr(mcrs_lint, mcrs::alloc_sites(7))]
pub(crate) fn save_loaded_columns(
=======
#[cfg_attr(mcrs_lint, mcrs::alloc_sites(11))]
pub(crate) fn save_dirty_loaded_columns(
>>>>>>> 31e1d327 (feat(columns): expose CustomBlockEntity for Anvil persistence)
    dims: Query<(&ColumnLoading, &ColumnIndex)>,
    columns: Query<&ColumnSections>,
    snapshots: ColumnSnapshots,
    mut store: ResMut<ColumnStoreLink>,
    mut scheduled: ResMut<ScheduledTicks>,
    time: Res<GameTime>,
    mut marks: Query<(
        &'static SectionStage,
        Has<TakenFromStore>,
        &'static mut SectionEdits,
    )>,
    mut commands: Commands,
    request: Res<SaveRequest>,
) {
    let now = GameTick(time.0);
    for (loading, index) in &dims {
        for column in loading.loaded_columns() {
            let Some(slot) = index.get(&column) else {
                continue;
            };
            let Ok(column_sections) = columns.get(slot.entity) else {
                continue;
            };
            let Some(rows) = section_rows(column_sections) else {
                continue;
            };
            let copied = scheduled.copy_column(column, rows, now);
            let unchanged = match *request {
                SaveRequest::Dirty => !has_unsaved(column_sections, &marks.as_readonly()),
                SaveRequest::All | SaveRequest::Last => {
                    origin(column_sections, &marks.as_readonly()) == Some(Origin::Unchanged)
                }
            };
            if unchanged && !copied.changed {
                continue;
            }
            let Some(stored) = snapshots.take_saved(slot.entity) else {
                continue;
            };
            scheduled.note_recorded(column, &copied.ticks);
            store.put(column, restamp(stored, copied, now));
            for lookup in column_sections.iter() {
                if let SectionLookup::Loaded(section) = lookup
                    && let Ok((_, _, mut edits)) = marks.get_mut(section)
                {
                    edits.set_if_neq(SectionEdits::Saved);
                }
            }
        }
    }
    if *request == SaveRequest::Last {
        store.put_waiting_generated();
    }
    commands.remove_resource::<SaveRequest>();
}

<<<<<<< HEAD
fn has_unsaved(column: &ColumnSections, marks: &Query<SectionMarks>) -> bool {
    column.iter().any(|lookup| {
        matches!(lookup, SectionLookup::Loaded(section)
            if marks.get(section).is_ok_and(|(_, _, edits)| *edits == SectionEdits::Unsaved))
    })
=======
fn dirty_sections(column: &ColumnSections, unsaved: impl Fn(Entity) -> bool) -> Vec<Entity> {
    column
        .iter()
        .filter_map(|lookup| match lookup {
            SectionLookup::Loaded(section) if unsaved(section) => Some(section),
            _ => None,
        })
        .collect()
}

#[cfg_attr(
    mcrs_lint,
    expect(
        mcrs::alloc_in_tick,
        reason = "runs only on a save request, and each snapshot moves into the column store"
    )
)]
#[cfg_attr(mcrs_lint, mcrs::alloc_sites(10))]
pub(crate) fn save_all_loaded_columns(
    dims: Query<(&ColumnLoading, &ColumnIndex)>,
    columns: Query<&ColumnSections>,
    snapshots: ColumnSnapshots,
    mut store: ResMut<ColumnStoreLink>,
    mut scheduled: Option<ResMut<ScheduledTicks>>,
    time: Res<GameTime>,
    mut commands: Commands,
    request: Option<Res<SaveRequest>>,
    mut edits: Query<&mut SectionEdits>,
) {
    if request.as_deref() != Some(&SaveRequest::All) {
        return;
    }
    let now = GameTick(time.0);
    for (loading, index) in &dims {
        for column in loading.loaded_columns() {
            let Some(slot) = index.get(&column) else {
                continue;
            };
            let Some(rows) = columns.get(slot.entity).ok().and_then(section_rows) else {
                continue;
            };
            let taken = scheduled
                .as_deref_mut()
                .map(|scheduled| scheduled.take_column(column, rows, now));
            if let Some(stored) = snapshots.take_unlit(slot.entity) {
                store.put(column, restamp(stored, taken, now));
            }
        }
    }
    for mut edits in &mut edits {
        edits.set_if_neq(SectionEdits::Saved);
    }
    commands.remove_resource::<SaveRequest>();
>>>>>>> 31e1d327 (feat(columns): expose CustomBlockEntity for Anvil persistence)
}

fn origin(column: &ColumnSections, marks: &Query<SectionMarks>) -> Option<Origin> {
    let mut any_taken = false;
    let mut all_taken = true;
    let mut any_changed = false;
    for lookup in column.iter() {
        let SectionLookup::Loaded(section) = lookup else {
            return None;
        };
        let (stage, taken, edits) = marks.get(section).ok()?;
        if *stage != SectionStage::Loaded {
            return None;
        }
        any_taken |= taken;
        all_taken &= taken;
        any_changed |= *edits == SectionEdits::Unsaved;
    }
    Some(if all_taken && !any_changed {
        Origin::Unchanged
    } else if any_taken || any_changed {
        Origin::Kept
    } else {
        Origin::Generated
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_app::App;
    use bevy_ecs::lifecycle::{Discard, Insert};
    use bevy_ecs::prelude::resource_exists;
    use bevy_ecs::schedule::IntoScheduleConfigs;
    use bevy_ecs::world::World;
    use mcrs_engine_store::StoreInput;
    use mcrs_minecraft_anvil::StoredTick;
    use mcrs_minecraft_block_entity::GeneratedBlockEntity;
    use mcrs_minecraft_block_key::block_keys::Block;
    use mcrs_minecraft_chunk::ChunkBlocks;
    use mcrs_minecraft_chunk::voxel_palette::BiomePalette;
    use mcrs_minecraft_engine_dimension::InDimension;
    use mcrs_minecraft_engine_section::BlockEntity;
    use mcrs_minecraft_engine_section::{ColumnSlot, SectionIndex, SectionStates, Ticking};
    use mcrs_minecraft_heightmap::ColumnHeightmapSet;
    use mcrs_minecraft_random_tick::{SubTick, TickKey};
    use mcrs_minecraft_scheduled_tick::TickUrgency;
    use mcrs_minecraft_simulation_queue::PositionedTick;
    use mcrs_minecraft_volume::ColumnLayout;
    use mcrs_voxel::{BlockPos, BlockStateId, ColumnPos, SectionPos};

    #[derive(Resource, Default)]
    struct Dirty(bool);

    fn collect_dirty(
        columns: Query<&ColumnSections>,
        marks: Query<SectionMarks>,
        mut out: ResMut<Dirty>,
    ) {
        out.0 = columns.iter().any(|column| has_unsaved(column, &marks));
    }

    #[test]
    fn only_a_changed_section_makes_its_column_dirty() {
        let mut app = App::new();
        app.init_resource::<Dirty>();
        app.add_systems(bevy_app::Update, collect_dirty);
        let section = app
            .world_mut()
            .spawn((SectionStage::Loaded, SectionEdits::Saved))
            .id();
        let mut column = ColumnSections::new(0, 1);
        column.set_loaded(0, section);
        app.world_mut().spawn(column);
        app.update();
        assert!(!app.world().resource::<Dirty>().0);

        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Unsaved);
        app.update();
        assert!(app.world().resource::<Dirty>().0);
    }

    #[test]
    fn a_block_entity_marks_its_section_when_it_comes_changes_or_leaves() {
        let mut app = App::new();
        app.add_observer(mark_block_entity::<Insert<(BlockEntityInSection, BlockEntity)>>);
        app.add_observer(mark_block_entity::<Discard<(BlockEntityInSection, BlockEntity)>>);
        let section = app.world_mut().spawn(SectionEdits::Saved).id();
        let chest = |seed| {
            BlockEntity(GeneratedBlockEntity::chest(
                BlockPos::new(0, 0, 0),
                "loot".to_owned(),
                seed,
            ))
        };
        let world = app.world_mut();
        let take_mark = |world: &mut World| {
            let marked = *world.get::<SectionEdits>(section).unwrap();
            world.entity_mut(section).insert(SectionEdits::Saved);
            marked
        };
        let entity = world.spawn((BlockEntityInSection(section), chest(0))).id();
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it comes");
        world.entity_mut(entity).insert(chest(1));
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it changes");
        world.entity_mut(entity).remove::<BlockEntity>();
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it loses its data");
        world.entity_mut(entity).insert(chest(2));
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "its data returns");
        let other = world.spawn(SectionEdits::Saved).id();
        world.entity_mut(entity).insert(BlockEntityInSection(other));
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it moves away");
        world
            .entity_mut(entity)
            .insert(BlockEntityInSection(section));
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it moves in");
        world.despawn(entity);
        assert_eq!(take_mark(world), SectionEdits::Unsaved, "it leaves");
    }

    #[test]
    fn each_save_writes_the_scheduled_ticks_and_keeps_them_in_the_queue() {
        let pos = BlockPos::new(1, 2, 3);
        let kind = Block::Stone.id();
        let column = ColumnPos::new(0, 0);
        let section_pos = SectionPos::from(pos);
        for request in [SaveRequest::Dirty, SaveRequest::All] {
            let mut scheduled = ScheduledTicks::default();
            scheduled.block_ticks.schedule(PositionedTick {
                pos,
                kind,
                key: TickKey {
                    due: GameTick(10),
                    priority: TickUrgency::Normal,
                    sequence: SubTick::runtime(GameTick(1), 1),
                },
            });
            let mut app = App::new();
            app.insert_resource(scheduled);
            app.insert_resource(GameTime(1));
            app.insert_resource(ColumnStoreLink::default());
            app.add_systems(
                bevy_app::Update,
                save_loaded_columns.run_if(resource_exists::<SaveRequest>),
            );
            let dim = app.world_mut().spawn_empty().id();
            let section = app
                .world_mut()
                .spawn((
                    SectionStage::Loaded,
                    SectionEdits::Saved,
                    section_pos,
                    InDimension(dim),
                    BiomePalette::default(),
                ))
                .id();
            let mut sections = SectionIndex::new();
            sections.insert(section_pos, section);
            assert!(sections.land(
                section_pos,
                section,
                ChunkBlocks::new(SectionStates::homogeneous(BlockStateId::AIR)),
                None,
                Ticking::Static,
            ));
            let mut column_sections = ColumnSections::new(0, 1);
            column_sections.set_loaded(0, section);
            let heightmaps =
                ColumnHeightmapSet::new(ColumnLayout::new(0, 1).expect("a column extent"));
            let entity = app.world_mut().spawn((column_sections, heightmaps)).id();
            let loading = ColumnLoading::bounded(0..=0).with_tickets([column]);
            let mut index = ColumnIndex::default();
            index.insert(column, ColumnSlot { entity });
            app.world_mut()
                .entity_mut(dim)
                .insert((loading, index, sections));

            for save in ["first", "second"] {
                app.insert_resource(request);
                app.update();
                let mut sent = Vec::new();
                app.world_mut()
                    .resource_mut::<ColumnStoreLink>()
                    .take_sent(&mut sent);
                let [StoreInput::Put { key, chunk }] = sent.as_slice() else {
                    panic!("the {save} {request:?} save sends {} inputs", sent.len());
                };
                assert_eq!(*key, column);
                assert_eq!(
                    chunk.chunk.ticks.block,
                    [StoredTick::new(pos, kind, 9, TickUrgency::Normal)],
                    "the ticks that the {save} {request:?} save writes"
                );
                assert!(
                    app.world()
                        .resource::<ScheduledTicks>()
                        .block_ticks
                        .contains(pos, kind),
                    "the {save} {request:?} save removes the tick from the queue"
                );
            }

            app.world_mut().entity_mut(section).insert(TakenFromStore);
            app.insert_resource(ScheduledTicks::default());
            app.insert_resource(request);
            app.update();
            let mut sent = Vec::new();
            app.world_mut()
                .resource_mut::<ColumnStoreLink>()
                .take_sent(&mut sent);
            assert!(
                sent.is_empty(),
                "a {request:?} save writes no column that the store gave and nothing changed"
            );
        }
    }

    fn custom_be_app(stage: SectionStage) -> (App, Entity, Entity, ColumnPos, SectionPos) {
        let column = ColumnPos::new(1, 2);
        let pos = SectionPos::new(column.x, 0, column.z);
        let mut app = App::new();
        app.add_observer(mark_custom_block_entity_inserted);
        app.add_observer(mark_custom_block_entity_linked);
        app.add_observer(mark_custom_block_entity_removed);
        let mut index = SectionIndex::new();
        let dim = app.world_mut().spawn_empty().id();
        let section = app
            .world_mut()
            .spawn((stage, SectionEdits::Saved, pos, InDimension(dim)))
            .id();
        index.insert(pos, section);
        app.world_mut().entity_mut(dim).insert((
            mcrs_minecraft_engine_dimension::Dimension,
            index,
            ColumnIndex::default(),
            mcrs_minecraft_engine_dimension::DimensionTypeConfig::new(0, 16),
        ));
        (app, dim, section, column, pos)
    }

    fn custom_nbt(id: &str, key: &str, value: i32) -> CustomBlockEntity {
        let mut data = mcrs_minecraft_nbt::nbt_tag::NbtCompound::new();
        data.put_int(key, value);
        CustomBlockEntity {
            id: id.to_owned(),
            data,
        }
    }

    fn anvil_custom_nbt(
        id: &str,
        pos: BlockPos,
        key: &str,
        value: i32,
    ) -> mcrs_minecraft_nbt::nbt_tag::NbtCompound {
        let mut data = mcrs_minecraft_nbt::nbt_tag::NbtCompound::new();
        data.put_int(key, value);
        data.put_string("id", id.to_owned());
        data.put_int("x", pos.x);
        data.put_int("y", pos.y);
        data.put_int("z", pos.z);
        data
    }

    #[test]
    fn unknown_block_entities_land_as_custom_block_entities_and_round_trip_without_dirtying() {
        use crate::column_production::ColumnProduction;
        use crate::heightmap::PendingColumnHeightmaps;
        use crate::stored_columns_landing::tests::empty_column;
        use crate::stored_columns_landing::{PendingColumnFacts, land_stored_columns};
        use bevy_ecs::message::MessageRegistry;
        use bevy_ecs::system::RunSystemOnce;
        use mcrs_engine_store::{ChunkVersion, StoreOutput, VersionedChunk};
        use mcrs_minecraft_anvil::StoredSection;
        use mcrs_minecraft_chunk::ChunkBlocks;
        use mcrs_minecraft_chunk::voxel_palette::BiomePalette;
        use mcrs_minecraft_engine_section::{
            SectionStageChanged, SectionStates, reconcile_columns,
        };
        use mcrs_minecraft_nbt::nbt_tag::NbtCompound;
        use mcrs_voxel::BlockStateId;

        let (mut app, dim, section, column, _pos) = custom_be_app(SectionStage::Fetching);
        MessageRegistry::register_message::<SectionStageChanged>(app.world_mut());
        app.init_resource::<PendingColumnHeightmaps>();
        app.init_resource::<PendingColumnFacts>();
        app.init_resource::<ColumnProduction>();

        let mut stored = empty_column();
        stored.sections = vec![StoredSection::new(
            ChunkBlocks::new(SectionStates::homogeneous(BlockStateId::AIR)),
            BiomePalette::default(),
            None,
            None,
        )];
        let custom_pos = BlockPos::new(column.x * 16 + 3, 5, column.z * 16 + 4);
        let valid_entry = custom_nbt("example:rotor", "rpm", 32);
        let valid_anvil = anvil_custom_nbt("example:rotor", custom_pos, "rpm", 32);
        let mut malformed = NbtCompound::new();
        malformed.put_string("id", "example:partial".to_owned());
        malformed.put_int("y", 7);
        let mut missing_id = NbtCompound::new();
        missing_id.put_int("x", custom_pos.x + 1);
        missing_id.put_int("y", custom_pos.y);
        missing_id.put_int("z", custom_pos.z);
        stored.unknown_block_entities =
            vec![valid_anvil.clone(), malformed.clone(), missing_id.clone()];

        let mut store = ColumnStoreLink::default();
        store.take(column, section);
        store.receive(vec![StoreOutput::Found {
            key: column,
            chunk: VersionedChunk {
                version: ChunkVersion::default(),
                chunk: stored,
            },
        }]);
        app.insert_resource(store);
        app.world_mut()
            .run_system_once(land_stored_columns)
            .unwrap();
        app.world_mut().run_system_once(reconcile_columns).unwrap();

        let (be_pos, in_section, custom, landed) = app
            .world_mut()
            .query::<(
                &BlockEntityPos,
                &InSection,
                &CustomBlockEntity,
                Has<LandedCustomBlockEntity>,
            )>()
            .single(app.world())
            .unwrap();
        assert_eq!(be_pos.0, custom_pos);
        assert_eq!(in_section.0, section);
        assert_eq!(custom, &valid_entry);
        assert_eq!(custom.id, "example:rotor");
        assert!(!landed);
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );

        let col_entity = app.world().get::<ColumnIndex>(dim).unwrap()[&column].entity;
        let maps = mcrs_minecraft_heightmap::ColumnHeightmapSet::new(
            mcrs_minecraft_volume::ColumnLayout::new(0, 1).expect("a column extent"),
        );
        app.world_mut().entity_mut(col_entity).insert((
            maps.surface,
            maps.solid,
            maps.motion,
            maps.no_leaves,
        ));
        let snapshot = app
            .world_mut()
            .run_system_once(move |snapshots: ColumnSnapshots| snapshots.take(col_entity))
            .unwrap()
            .expect("the column is whole");
        assert_eq!(
            snapshot.unknown_block_entities,
            vec![valid_anvil, malformed, missing_id]
        );
    }

    #[test]
    fn runtime_custom_block_entity_insert_update_and_remove_mark_section_unsaved() {
        let (mut app, dim, section, column, _sec_pos) = custom_be_app(SectionStage::Loaded);
        let pos = BlockPos::new(column.x * 16 + 2, 3, column.z * 16 + 4);
        let loaded = app
            .world_mut()
            .spawn((
                BlockEntityPos(pos),
                InDimension(dim),
                InSection(section),
                custom_nbt("example:device", "step", 1),
                LandedCustomBlockEntity,
            ))
            .id();
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );

        app.world_mut()
            .entity_mut(loaded)
            .insert(custom_nbt("example:device", "step", 2));
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Unsaved)
        );

        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Saved);
        let spawned_pos = BlockPos::new(column.x * 16 + 5, 6, column.z * 16 + 7);
        let spawned = app
            .world_mut()
            .spawn((
                BlockEntityPos(spawned_pos),
                InDimension(dim),
                custom_nbt("example:device", "step", 1),
            ))
            .id();
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Unsaved)
        );

        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Saved);
        app.world_mut().despawn(spawned);
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Unsaved)
        );

        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Saved);
        let orphan_pos = BlockPos::new(column.x * 16 + 5, 200, column.z * 16 + 7);
        let orphan = app
            .world_mut()
            .spawn((
                BlockEntityPos(orphan_pos),
                InDimension(dim),
                custom_nbt("example:device", "step", 1),
            ))
            .id();
        app.world_mut().despawn(orphan);
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );
    }

    #[test]
    fn custom_block_entity_landing_and_unloading_keep_section_saved() {
        let (mut app, dim, section, column, _sec_pos) = custom_be_app(SectionStage::Loaded);
        let pos = BlockPos::new(column.x * 16 + 2, 3, column.z * 16 + 4);
        let loaded = app
            .world_mut()
            .spawn((
                BlockEntityPos(pos),
                InDimension(dim),
                InSection(section),
                custom_nbt("example:device", "step", 1),
                LandedCustomBlockEntity,
            ))
            .id();
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );
        assert!(
            !app.world()
                .entity(loaded)
                .contains::<LandedCustomBlockEntity>()
        );

        app.world_mut()
            .commands()
            .queue(move |world: &mut bevy_ecs::world::World| {
                let mut cmd = world.commands();
                let entity = cmd
                    .spawn((
                        BlockEntityPos(pos),
                        InDimension(dim),
                        InSection(section),
                        custom_nbt("example:device", "step", 10),
                        LandedCustomBlockEntity,
                    ))
                    .id();
                cmd.entity(entity)
                    .insert(custom_nbt("example:device", "step", 11));
            });
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Unsaved)
        );

        app.world_mut()
            .entity_mut(section)
            .insert((SectionEdits::Saved, SectionStage::Unloading));
        app.world_mut()
            .entity_mut(loaded)
            .insert(custom_nbt("example:device", "step", 12));
        app.world_mut().despawn(loaded);
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );
    }

    #[test]
    fn late_in_section_link_marks_runtime_custom_block_entity_unsaved_and_keeps_landed_saved() {
        let (mut app, dim, section, column, _sec_pos) = custom_be_app(SectionStage::Loaded);
        let runtime_pos = BlockPos::new(column.x * 16 + 1, 2, column.z * 16 + 3);
        let runtime = app
            .world_mut()
            .spawn((
                BlockEntityPos(runtime_pos),
                InDimension(dim),
                custom_nbt("example:device", "step", 1),
            ))
            .id();
        app.world_mut().flush();
        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Saved);
        app.world_mut()
            .entity_mut(runtime)
            .insert(InSection(section));
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Unsaved)
        );

        let forward_pos = BlockPos::new(column.x * 16 + 2, 3, column.z * 16 + 4);
        app.world_mut()
            .entity_mut(section)
            .insert(SectionEdits::Saved);
        app.world_mut().spawn((
            BlockEntityPos(forward_pos),
            InDimension(dim),
            InSection(section),
            custom_nbt("example:device", "step", 2),
            LandedCustomBlockEntity,
        ));
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );

        let reverse_pos = BlockPos::new(column.x * 16 + 3, 4, column.z * 16 + 5);
        app.world_mut().spawn((
            custom_nbt("example:device", "step", 3),
            LandedCustomBlockEntity,
            InSection(section),
            BlockEntityPos(reverse_pos),
            InDimension(dim),
        ));
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<SectionEdits>(section),
            Some(&SectionEdits::Saved)
        );
    }
}
