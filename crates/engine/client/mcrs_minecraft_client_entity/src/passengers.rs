use bevy_ecs::prelude::*;
use mcrs_minecraft_client_session::{ControlledPlayer, JoinedGame};
use mcrs_minecraft_engine_entity::{Passengers, Riding};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetPassengers;

use crate::network_entities::NetworkEntities;

pub(crate) fn on_set_passengers(
    event: On<Received<ClientboundSetPassengers>>,
    entities: Res<NetworkEntities>,
    connections: Query<&JoinedGame>,
    own_player: Query<Entity, With<ControlledPlayer>>,
    vehicles: Query<&Passengers>,
    riding: Query<&Riding>,
    mut commands: Commands,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let own_id = connections
        .get(event.entity)
        .ok()
        .map(|joined| joined.player_id);
    let resolve = |network_id: i32| {
        if own_id == Some(network_id) {
            own_player.single().ok()
        } else {
            entities.get(network_id)
        }
    };
    let Some(vehicle) = resolve(packet.vehicle.0) else {
        return;
    };
    if let Ok(passengers) = vehicles.get(vehicle) {
        for passenger in passengers.iter() {
            commands.entity(passenger).try_remove::<Riding>();
        }
    }
    for id in &packet.passengers {
        if let Some(passenger) = resolve(id.0)
            && !carries(vehicle, passenger, &riding)
        {
            commands.entity(passenger).insert(Riding(vehicle));
        }
    }
}

fn carries(vehicle: Entity, passenger: Entity, riding: &Query<&Riding>) -> bool {
    let mut current = vehicle;
    loop {
        if current == passenger {
            return true;
        }
        match riding.get(current) {
            Ok(Riding(below)) => current = *below,
            Err(_) => return false,
        }
    }
}
