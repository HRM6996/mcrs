use bevy::prelude::*;
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundGameEvent;
use mcrs_minecraft_protocol_clientbound::game_event::GameEventKind;

use crate::joined_game::CurrentDimension;

pub(crate) fn add_systems(app: &mut App) {
    app.init_resource::<WeatherLevel>()
        .add_observer(on_game_event)
        .add_observer(on_leave_dimension);
}

fn on_game_event(event: On<Received<ClientboundGameEvent>>, mut weather: ResMut<WeatherLevel>) {
    let Some(packet) = event.packet() else {
        return;
    };
    let mut next = *weather;
    let (level, value) = match packet.game_event {
        GameEventKind::BeginRaining => (&mut next.rain, 1.0),
        GameEventKind::EndRaining => (&mut next.rain, 0.0),
        GameEventKind::RainLevelChange(value) => (&mut next.rain, value),
        GameEventKind::ThunderLevelChange(value) => (&mut next.thunder, value),
        _ => return,
    };
    if value.is_nan() {
        return;
    }
    *level = value.clamp(0.0, 1.0);
    weather.set_if_neq(next);
}

fn on_leave_dimension(_: On<Discard<CurrentDimension>>, mut weather: ResMut<WeatherLevel>) {
    weather.set_if_neq(WeatherLevel::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_client_session_fixtures::receive;
    use mcrs_minecraft_dimension_key::dimension_keys::{OVERWORLD, THE_NETHER};
    use mcrs_minecraft_dimension_key::registry_keys::{Dimension, DimensionType};
    use mcrs_minecraft_resource::ResourceKeyBuf;
    use mcrs_minecraft_resource_id::Id;

    fn in_dimension(key: ResourceKeyBuf<Dimension>) -> CurrentDimension {
        CurrentDimension {
            key,
            dimension_type: Id::<DimensionType>::checked(0, 4).unwrap(),
        }
    }

    fn test_app() -> (App, Entity) {
        let mut app = App::new();
        add_systems(&mut app);
        let connection = app.world_mut().spawn(in_dimension(OVERWORLD.into())).id();
        (app, connection)
    }

    fn game_event(app: &mut App, connection: Entity, game_event: GameEventKind) {
        receive(app, connection, &ClientboundGameEvent { game_event }).unwrap();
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
    fn weather_levels_clamp_to_the_unit_range_and_ignore_nan() {
        let (mut app, connection) = test_app();
        for (input, rain) in [
            (1.8, 1.0),
            (-0.5, 0.0),
            (f32::INFINITY, 1.0),
            (f32::NEG_INFINITY, 0.0),
            (0.4, 0.4),
            (f32::NAN, 0.4),
        ] {
            game_event(&mut app, connection, GameEventKind::RainLevelChange(input));
            game_event(
                &mut app,
                connection,
                GameEventKind::ThunderLevelChange(input),
            );
            assert_eq!(
                *app.world().resource::<WeatherLevel>(),
                WeatherLevel {
                    rain,
                    thunder: rain,
                },
                "{input}"
            );
        }
    }

    #[test]
    fn leaving_a_dimension_resets_weather() {
        let (mut app, connection) = test_app();
        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.7));
        game_event(&mut app, connection, GameEventKind::ThunderLevelChange(0.4));
        app.world_mut()
            .entity_mut(connection)
            .insert(in_dimension(THE_NETHER.into()));
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );

        game_event(&mut app, connection, GameEventKind::RainLevelChange(0.6));
        app.world_mut()
            .entity_mut(connection)
            .remove::<CurrentDimension>();
        assert_eq!(
            *app.world().resource::<WeatherLevel>(),
            WeatherLevel::default()
        );
    }
}
