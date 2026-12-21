use bevy_ecs::prelude::*;
use bevy_ecs::query::QueryData;
use bevy_ecs::relationship::RelationshipTarget;
use bevy_ecs::system::SystemParam;
use glam::DVec3;
use mcrs_minecraft_engine_entity::{Passengers, Player, Riding};
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_visual::{
    ClientEntity, Living, Motion, PlayerPoseTicks, SyncedData, TickRun, seat_position, tick_entity,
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
    roots: Query<Entity, (With<ClientEntity>, Without<Riding>)>,
    mut entities: Populated<Ticked>,
) {
    let step = Step {
        area: area.as_deref(),
        ticking: &ticking,
        riders: &riders,
    };
    for root in &roots {
        step.visit(entities.reborrow(), root, Carrier::None);
    }
}

#[derive(Clone, Copy)]
enum Carrier {
    None,
    Seat(DVec3),
    Idle,
}

#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct Ticked {
    client: &'static ClientEntity,
    motion: &'static mut Motion,
    age: &'static mut Age,
    living: Option<&'static mut Living>,
    data: &'static SyncedData,
    pose_ticks: Option<&'static mut PlayerPoseTicks>,
    run: &'static mut TickRun,
}

struct Step<'a, A> {
    area: Option<&'a A>,
    ticking: &'a ServerTicking,
    riders: &'a Riders<'a, 'a>,
}

impl<A: TickingArea> Step<'_, A> {
    fn visit(&self, mut entities: Query<Ticked>, id: Entity, carrier: Carrier) {
        let Ok(mut item) = entities.get_mut(id) else {
            return;
        };
        let is_player = item.client.kind == EntityType::Player;
        let ticks = self.ticking.runs() || is_player || self.riders.carry_a_player(id);
        item.run.set_if_neq(if ticks {
            TickRun::Ticks
        } else {
            TickRun::Stopped
        });
        let loaded = in_ticking_area(self.area, item.motion.current.position);
        let ran = ticks
            && match carrier {
                Carrier::None => loaded,
                Carrier::Seat(_) => is_player || loaded,
                Carrier::Idle => false,
            };
        let next = if ran {
            tick_entity(
                item.client,
                &mut item.motion,
                &mut item.age,
                item.living.map(Mut::into_inner),
                item.data,
                self.ticking.tick_speed(),
            );
            if let Some(mut pose_ticks) = item.pose_ticks {
                pose_ticks.advance(item.data);
            }
            if let Carrier::Seat(seat) = carrier
                && item.motion.current.position != seat
            {
                item.motion.current.position = seat;
            }
            Carrier::Seat(seat_position(
                item.client.kind,
                item.data.baby,
                &item.motion.current,
            ))
        } else {
            Carrier::Idle
        };
        for passenger in self.riders.passengers_of(id) {
            self.visit(entities.reborrow(), passenger, next);
        }
    }
}

#[derive(SystemParam)]
pub(crate) struct Riders<'w, 's> {
    passengers: Query<'w, 's, &'static Passengers>,
    kinds: Query<'w, 's, (Option<&'static ClientEntity>, Has<Player>)>,
}

impl Riders<'_, '_> {
    fn passengers_of(&self, vehicle: Entity) -> impl Iterator<Item = Entity> + '_ {
        self.passengers
            .get(vehicle)
            .into_iter()
            .flat_map(RelationshipTarget::iter)
    }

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
