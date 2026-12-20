use bevy::prelude::*;
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundGameEvent, ClientboundLogin, ClientboundRespawn,
};
use mcrs_minecraft_protocol_clientbound::game_event::GameEventKind;

use crate::joined_game::CurrentDimension;

pub(crate) fn add_systems(app: &mut App) {
    app.init_resource::<WeatherLevel>()
        .add_observer(on_game_event)
        .add_observer(on_login)
        .add_observer(on_respawn);
}

pub(crate) fn reset_weather(mut weather: ResMut<WeatherLevel>) {
    weather.set_if_neq(WeatherLevel::default());
}

fn on_game_event(event: On<Received<ClientboundGameEvent>>, mut weather: ResMut<WeatherLevel>) {
    let Some(packet) = event.packet() else {
        return;
    };
    let mut next = *weather;
    match packet.game_event {
        GameEventKind::BeginRaining => next.begin_rain(),
        GameEventKind::EndRaining => next.end_rain(),
        GameEventKind::RainLevelChange(value) => next.set_rain(value),
        GameEventKind::ThunderLevelChange(value) => next.set_thunder(value),
        _ => return,
    }
    weather.set_if_neq(next);
}

fn on_login(event: On<Received<ClientboundLogin>>, mut weather: ResMut<WeatherLevel>) {
    if event.packet().is_some() {
        weather.set_if_neq(WeatherLevel::default());
    }
}

fn on_respawn(
    event: On<Received<ClientboundRespawn>>,
    current: Query<&CurrentDimension>,
    mut weather: ResMut<WeatherLevel>,
) {
    let Some(respawn) = event.packet() else {
        return;
    };
    let same_dimension = current
        .get(event.entity)
        .is_ok_and(|dim| dim.key == respawn.player_spawn_info.dimension);
    if !same_dimension {
        weather.set_if_neq(WeatherLevel::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registries::SessionSet;
    use crate::session::session_boundary;
    use crate::test_support::{login, receive};
    use mcrs_minecraft_client_connection::ConnectionEnded;
    use mcrs_minecraft_dimension_key::dimension_keys::{OVERWORLD, THE_NETHER};
    use mcrs_minecraft_dimension_key::registry_keys::{Dimension, DimensionType};
    use mcrs_minecraft_game_mode::GameMode;
    use mcrs_minecraft_protocol::ConnectionState;
    use mcrs_minecraft_protocol_field::player::PlayerSpawnInfo;
    use mcrs_minecraft_resource::ResourceKeyBuf;
    use mcrs_minecraft_resource_id::Id;

    fn test_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<ConnectionEnded>().add_systems(
            Update,
            reset_weather
                .in_set(SessionSet::Clear)
                .run_if(session_boundary),
        );
        add_systems(&mut app);
        let connection = app
            .world_mut()
            .spawn((
                ConnectionState::Game,
                CurrentDimension {
                    key: OVERWORLD.into(),
                    dimension_type: Id::<DimensionType>::checked(0, 4).unwrap(),
                },
            ))
            .id();
        (app, connection)
    }

    fn game_event(app: &mut App, connection: Entity, game_event: GameEventKind) {
        receive(app, connection, &ClientboundGameEvent { game_event });
    }

    fn respawn(app: &mut App, connection: Entity, dimension: ResourceKeyBuf<Dimension>) {
        let packet = ClientboundRespawn {
            player_spawn_info: PlayerSpawnInfo::new(
                Id::<DimensionType>::checked(1, 4).unwrap(),
                dimension,
                GameMode::Survival,
            ),
            data_to_keep: 0,
        };
        receive(app, connection, &packet);
    }

    #[test]
    fn weather_game_events_update_immediately_without_stepping() {
        let (mut app, connection) = test_app();
        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.6));
        game_event(&mut app, connection, GameEventKind::ThunderLevelChange(0.8));
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 0.6,
                thunder: 0.8,
            }
        );

        game_event(
            &mut app,
            connection,
            GameEventKind::RainLevelChange(f32::NAN),
        );
        game_event(
            &mut app,
            connection,
            GameEventKind::ThunderLevelChange(f32::NAN),
        );
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 0.6,
                thunder: 0.8,
            }
        );

        game_event(&mut app, connection, GameEventKind::BeginRaining);
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 1.0,
                thunder: 0.8,
            }
        );
        game_event(&mut app, connection, GameEventKind::EndRaining);
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 0.0,
                thunder: 0.8,
            }
        );

        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.5));
        game_event(&mut app, connection, GameEventKind::ThunderLevelChange(0.5));
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 0.5,
                thunder: 0.5,
            }
        );
    }

    #[test]
    fn login_respawn_and_session_boundary_reset_weather() {
        let (mut app, connection) = test_app();
        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.7));
        game_event(&mut app, connection, GameEventKind::ThunderLevelChange(0.4));

        respawn(&mut app, connection, OVERWORLD.into());
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel {
                rain: 0.7,
                thunder: 0.4,
            }
        );

        respawn(&mut app, connection, THE_NETHER.into());
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );

        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.9));
        game_event(&mut app, connection, GameEventKind::ThunderLevelChange(0.3));
        login(&mut app, connection, OVERWORLD.into());
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );

        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.6));
        *app.world_mut()
            .get_mut::<ConnectionState>(connection)
            .unwrap() = ConnectionState::Configuration;
        app.update();
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );
    }

    #[test]
    fn cross_dimension_respawn_resets_even_when_prior_observer_inserts_dimension() {
        let mut app = App::new();
        app.add_observer(
            |event: On<Received<ClientboundRespawn>>, mut commands: Commands| {
                if let Some(respawn) = event.packet() {
                    commands
                        .entity(event.entity)
                        .insert(CurrentDimension::of(&respawn.player_spawn_info));
                }
            },
        );
        add_systems(&mut app);
        let connection = app
            .world_mut()
            .spawn((
                ConnectionState::Game,
                CurrentDimension {
                    key: OVERWORLD.into(),
                    dimension_type: Id::<DimensionType>::checked(0, 4).unwrap(),
                },
            ))
            .id();
        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.7));
        respawn(&mut app, connection, THE_NETHER.into());
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );
    }
}
