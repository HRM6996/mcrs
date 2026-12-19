use bevy_ecs::query::Has;
use bevy_ecs::query::With;
use bevy_ecs::system::Local;
use bevy_ecs::system::Query;
use bevy_ecs::system::Res;
use bevy_ecs::system::ResMut;
use bevy_tasks::ComputeTaskPool;
use bevy_tasks::TaskPool;
use bevy_utils::Parallel;
use mcrs_minecraft_body_grid::BodyGrid;
use mcrs_minecraft_body_grid::TileRows;
use mcrs_minecraft_body_grid::grid_row;
use mcrs_minecraft_engine_damage::Dying;
use mcrs_minecraft_engine_entity_motion_state::MotionId;
use mcrs_minecraft_engine_entity_motion_state::MotionKind;
use mcrs_minecraft_engine_entity_motion_state::MotionState;

use crate::living_flags::living_flags;

const BATCHES_PER_THREAD: usize = 4;

type Bodies = (With<MotionState>, With<MotionKind>, With<MotionId>);

#[derive(Default)]
pub(crate) struct RebuildParts {
    gathered: Parallel<TileRows>,
    parts: Vec<TileRows>,
}

pub(crate) fn rebuild_pending(bodies: Query<(), Bodies>, grid: Res<BodyGrid>) -> bool {
    !bodies.is_empty() || !grid.is_empty()
}

pub(crate) fn rebuild_body_grid(
    mut grid: ResMut<BodyGrid>,
    bodies: Query<(&MotionState, &MotionKind, &MotionId, Has<Dying>)>,
    mut buffers: Local<RebuildParts>,
) {
    let RebuildParts { gathered, parts } = &mut *buffers;
    let located = &*grid;
    let gathering = &*gathered;
    bodies.par_iter().for_each_init(
        || gathering.borrow_local_mut(),
        |part, (state, kind, id, dying)| {
            if let Some(row) = grid_row(&state.0, &kind.0, id.0, living_flags(dying)) {
                located.stage(part, row);
            }
        },
    );
    for (slot, local) in gathered.iter_mut().enumerate() {
        if parts.len() == slot {
            parts.push(TileRows::default());
        }
        if let Some(part) = parts.get_mut(slot) {
            core::mem::swap(part, local);
        }
    }
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    grid.rebuild(
        parts,
        |parts| in_parallel(pool, parts, TileRows::sort),
        |tiles, parts| in_parallel(pool, tiles, |tile| tile.fill(parts)),
    );
}

fn in_parallel<T: Send>(pool: &TaskPool, items: &mut [T], work: impl Fn(&mut T) + Sync) {
    let batches = pool.thread_num().saturating_mul(BATCHES_PER_THREAD);
    let batch = (items.len().checked_div(batches))
        .unwrap_or_default()
        .saturating_add(1);
    let work = &work;
    pool.scope(|scope| {
        for items in items.chunks_mut(batch) {
            scope.spawn(async move { items.iter_mut().for_each(work) });
        }
    });
}
