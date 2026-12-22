use bevy::prelude::*;
use mcrs_minecraft_client_session::{SessionSet, session_boundary};
use mcrs_minecraft_engine_bus::{GameTime, count_game_tick};
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_engine_registries::WorldClockSystems;
use mcrs_minecraft_environment::WorldClocks;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetTime;
use mcrs_minecraft_resource_id::Id;

pub(crate) fn add_systems(app: &mut App) {
    app.init_resource::<WorldClocks>()
        .add_systems(
            FixedUpdate,
            (
                count_game_tick.run_if(resource_exists::<GameTime>),
                advance_clocks,
            )
                .in_set(WorldClockSystems),
        )
        .add_systems(
            Update,
            reset_game_time
                .in_set(SessionSet::Clear)
                .run_if(session_boundary),
        )
        .add_observer(on_set_time);
}

fn reset_game_time(mut commands: Commands) {
    commands.remove_resource::<GameTime>();
}

fn advance_clocks(mut clocks: ResMut<WorldClocks>) {
    for (_, state) in clocks.iter_mut() {
        state.advance_by_game_ticks(1);
    }
}

fn on_set_time(
    event: On<Received<ClientboundSetTime>>,
    time: Option<ResMut<GameTime>>,
    mut clocks: ResMut<WorldClocks>,
    mut commands: Commands,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let elapsed = if let Some(mut time) = time {
        let elapsed = packet.game_time.saturating_sub(time.0);
        time.set_if_neq(GameTime(packet.game_time));
        elapsed
    } else {
        commands.insert_resource(GameTime(packet.game_time));
        0
    };
    for (_, state) in clocks.iter_mut() {
        state.advance_by_game_ticks(elapsed);
    }
    let count = clocks.len();
    for update in packet
        .clocks
        .iter()
        .filter(|update| update.partial_tick.is_finite() && update.rate.is_finite())
    {
        let state = u16::try_from(update.clock.0)
            .ok()
            .and_then(|number| Id::checked(number, count))
            .and_then(|id| clocks.get_mut(id));
        if let Some(state) = state {
            state.total_ticks = update.total_ticks.0;
            state.partial_tick = update.partial_tick;
            state.rate = update.rate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server_ticking;
    use mcrs_minecraft_client_session_fixtures::{clock_time, receive, set_time};
    use mcrs_minecraft_engine_registries::WorldClockPlugin;
    use mcrs_minecraft_environment::ClockTime;
    use mcrs_minecraft_environment_key::registry_keys::WorldClock;
    use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundTickingState;

    fn test_app() -> (App, Entity, Id<WorldClock>) {
        let (app, connection) = app_with_clocks(1);
        (app, connection, Id::<WorldClock>::checked(0, 1).unwrap())
    }

    fn app_with_clocks(count: usize) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(WorldClockPlugin);
        add_systems(&mut app);
        app.world_mut()
            .resource_mut::<WorldClocks>()
            .reconcile(count);
        let connection = app.world_mut().spawn_empty().id();
        (app, connection)
    }

    #[test]
    fn set_time_advances_clocks_for_stopped_fractional_and_negative_rates() {
        let (mut app, connection, clock) = test_app();
        set_time(&mut app, connection, 100, &[(0, 6000, 0.5, 0.0)]).unwrap();
        for _ in 0..20 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: 6000,
                partial_tick: 0.5,
                rate: 0.0,
                paused: false
            })
        );

        set_time(&mut app, connection, 120, &[(0, 100, 0.0, 0.25)]).unwrap();
        for _ in 0..10 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: 102,
                partial_tick: 0.5,
                rate: 0.25,
                paused: false
            })
        );

        set_time(&mut app, connection, 130, &[(0, 100, 0.0, -1.0)]).unwrap();
        for _ in 0..5 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: 95,
                partial_tick: 0.0,
                rate: -1.0,
                paused: false
            })
        );
    }

    #[test]
    fn set_time_with_empty_entries_advances_existing_clocks_in_f64() {
        let (mut app, connection, clock) = test_app();
        let past_f32_exact = 16_777_217_i64;
        set_time(&mut app, connection, 100, &[(0, 0, 0.0, 1.0)]).unwrap();
        set_time(&mut app, connection, 100 + past_f32_exact, &[]).unwrap();
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: past_f32_exact,
                partial_tick: 0.0,
                rate: 1.0,
                paused: false
            })
        );
        assert_eq!(
            app.world().get_resource::<GameTime>().copied(),
            Some(GameTime(100 + past_f32_exact))
        );

        set_time(&mut app, connection, 115, &[(0, 100, 0.0, -1.0)]).unwrap();
        set_time(&mut app, connection, 120, &[]).unwrap();
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: 95,
                partial_tick: 0.0,
                rate: -1.0,
                paused: false
            })
        );
    }

    #[test]
    fn frozen_ticks_do_not_advance_game_time_or_rewind_clocks() {
        let (mut app, connection, clock) = test_app();
        server_ticking::add_systems(&mut app);
        set_time(&mut app, connection, 500, &[(0, 6000, 0.25, 1.0)]).unwrap();

        receive(
            &mut app,
            connection,
            &ClientboundTickingState {
                tick_rate: 20.0,
                frozen: true,
            },
        )
        .unwrap();
        for _ in 0..10 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(
            app.world().get_resource::<GameTime>().copied(),
            Some(GameTime(500))
        );
        set_time(&mut app, connection, 500, &[]).unwrap();
        assert_eq!(
            clock_time(&app, clock),
            Some(ClockTime {
                total_ticks: 6000,
                partial_tick: 0.25,
                rate: 1.0,
                paused: false,
            })
        );
    }

    #[test]
    fn set_time_with_mixed_valid_and_invalid_entries_applies_only_valid() {
        let (mut app, connection) = app_with_clocks(2);
        let first = Id::<WorldClock>::checked(0, 2).unwrap();
        let second = Id::<WorldClock>::checked(1, 2).unwrap();

        set_time(&mut app, connection, 100, &[(0, 1000, 0.25, 1.0)]).unwrap();
        set_time(
            &mut app,
            connection,
            100,
            &[(0, 9999, f32::NAN, 1.0), (1, 2000, 0.5, 2.0)],
        )
        .unwrap();
        let clocks = app.world().resource::<WorldClocks>();
        assert_eq!(
            *clocks.get(first).unwrap(),
            ClockTime {
                total_ticks: 1000,
                partial_tick: 0.25,
                rate: 1.0,
                paused: false,
            }
        );
        assert_eq!(
            *clocks.get(second).unwrap(),
            ClockTime {
                total_ticks: 2000,
                partial_tick: 0.5,
                rate: 2.0,
                paused: false,
            }
        );

        app.world_mut().run_schedule(FixedUpdate);
        let clocks = app.world().resource::<WorldClocks>();
        assert_eq!(
            *clocks.get(first).unwrap(),
            ClockTime {
                total_ticks: 1001,
                partial_tick: 0.25,
                rate: 1.0,
                paused: false
            }
        );
        assert_eq!(
            *clocks.get(second).unwrap(),
            ClockTime {
                total_ticks: 2002,
                partial_tick: 0.5,
                rate: 2.0,
                paused: false
            }
        );
    }
}
