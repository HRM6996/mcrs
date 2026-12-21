use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use glam::DVec3;
use mcrs_minecraft_engine_entity::{Passengers, Player};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_visual::{
    ClientEntity, Living, Motion, PlayerPoseTicks, SyncedData, TickRun, tick_entity,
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
    riders: Riders,
    mut entities: Populated<(
        Entity,
        &ClientEntity,
        &mut Motion,
        &mut Age,
        Option<&mut Living>,
        &SyncedData,
        Option<&mut PlayerPoseTicks>,
        &mut TickRun,
    )>,
) {
    for (id, entity, mut motion, mut age, living, data, pose_ticks, mut run) in &mut entities {
        let ticks =
            ticking.runs() || entity.kind == EntityType::Player || riders.carry_a_player(id);
        run.set_if_neq(if ticks {
            TickRun::Ticks
        } else {
            TickRun::Stopped
        });
        if !ticks || !in_ticking_area(area.as_deref(), motion.current.position) {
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

#[derive(SystemParam)]
pub(crate) struct Riders<'w, 's> {
    passengers: Query<'w, 's, &'static Passengers>,
    kinds: Query<'w, 's, (Option<&'static ClientEntity>, Has<Player>)>,
}

impl Riders<'_, '_> {
    fn carry_a_player(&self, vehicle: Entity) -> bool {
        self.passengers.get(vehicle).is_ok_and(|passengers| {
            passengers.iter().any(|passenger| {
                self.kinds.get(passenger).is_ok_and(|(client, player)| {
                    player || client.is_some_and(|client| client.kind == EntityType::Player)
                }) || self.carry_a_player(passenger)
            })
        })
    }
}
