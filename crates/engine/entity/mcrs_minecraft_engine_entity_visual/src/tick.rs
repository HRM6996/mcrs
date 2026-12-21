use bevy_ecs::prelude::*;
use glam::DVec3;
use mcrs_minecraft_entity_visual::{
    ClientEntity, Living, Motion, PlayerPoseTicks, SyncedData, tick_entity,
};
use mcrs_minecraft_motion_state::Age;
use mcrs_minecraft_server_ticking::ServerTicking;
use mcrs_voxel::ColumnPos;

use crate::ticking_area::TickingArea;

#[must_use]
pub fn in_ticking_area<A: TickingArea>(area: Option<&A>, position: DVec3) -> bool {
    let column = ColumnPos::new(
        (position.x.floor() as i32) >> 4,
        (position.z.floor() as i32) >> 4,
    );
    area.is_none_or(|area| area.holds(column))
}

pub(crate) fn tick_entities<A: TickingArea>(
    area: Option<Res<A>>,
    ticking: Res<ServerTicking>,
    mut entities: Populated<(
        &ClientEntity,
        &mut Motion,
        &mut Age,
        Option<&mut Living>,
        &SyncedData,
        Option<&mut PlayerPoseTicks>,
    )>,
) {
    for (entity, mut motion, mut age, living, data, pose_ticks) in &mut entities {
        if !in_ticking_area(area.as_deref(), motion.current.position) {
            continue;
        }
        tick_entity(
            entity,
            &mut motion,
            &mut age,
            living.map(Mut::into_inner),
            data,
            ticking.tick_speed(),
        );
        if let Some(mut pose_ticks) = pose_ticks
            && in_ticking_area(area.as_deref(), motion.current.position)
        {
            pose_ticks.advance(data);
        }
    }
}
