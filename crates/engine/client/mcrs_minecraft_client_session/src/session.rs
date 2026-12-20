use bevy::ecs::message::{MessageCursor, Messages};
use bevy::prelude::*;
use mcrs_minecraft_client_connection::ConnectionEnded;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol::ConnectionState;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundGameEvent;
use mcrs_minecraft_protocol_clientbound::game_event::GameEventKind;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[relationship(relationship_target = SessionEntities)]
pub struct InSession(pub Entity);

#[derive(Component, Debug)]
#[relationship_target(relationship = InSession, linked_spawn)]
pub struct SessionEntities(Vec<Entity>);

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct LevelChunksLoadStarted;

pub fn session_boundary(
    connections: Query<&ConnectionState, Changed<ConnectionState>>,
    ended: Option<Res<Messages<ConnectionEnded>>>,
    mut cursor: Local<MessageCursor<ConnectionEnded>>,
) -> bool {
    let session_ended = ended.is_some_and(|messages| cursor.read(&messages).count() > 0);
    session_ended || entered_configuration(connections)
}

pub fn entered_configuration(
    connections: Query<&ConnectionState, Changed<ConnectionState>>,
) -> bool {
    connections
        .iter()
        .any(|state| *state == ConnectionState::Configuration)
}

pub(crate) fn add_observers(app: &mut App) {
    app.add_observer(on_level_chunks_load_start);
}

fn on_level_chunks_load_start(event: On<Received<ClientboundGameEvent>>, mut commands: Commands) {
    if let Some(packet) = event.packet()
        && matches!(packet.game_event, GameEventKind::LevelChunksLoadStart)
    {
        commands
            .entity(event.entity)
            .try_insert(LevelChunksLoadStarted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_client_connection::ConnectionEnd;

    #[derive(Resource, Default)]
    struct BoundaryHits(u32);

    fn record_hit(mut hits: ResMut<BoundaryHits>) {
        hits.0 += 1;
    }

    #[test]
    fn session_boundary_works_with_and_without_connection_ended_messages() {
        let mut without = App::new();
        without
            .init_resource::<BoundaryHits>()
            .add_systems(Update, record_hit.run_if(session_boundary));
        let connection = without.world_mut().spawn(ConnectionState::Game).id();
        without.update();
        assert_eq!(without.world().resource::<BoundaryHits>().0, 0);
        without
            .world_mut()
            .entity_mut(connection)
            .insert(ConnectionState::Configuration);
        without.update();
        assert_eq!(without.world().resource::<BoundaryHits>().0, 1);

        let mut with = App::new();
        with.init_resource::<BoundaryHits>()
            .add_message::<ConnectionEnded>()
            .add_systems(Update, record_hit.run_if(session_boundary));
        with.update();
        assert_eq!(with.world().resource::<BoundaryHits>().0, 0);
        with.world_mut().write_message(ConnectionEnded {
            reason: ConnectionEnd::Left,
        });
        with.update();
        assert_eq!(with.world().resource::<BoundaryHits>().0, 1);
        with.update();
        assert_eq!(with.world().resource::<BoundaryHits>().0, 1);
    }
}
