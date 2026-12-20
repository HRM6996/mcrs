use bevy::prelude::*;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_engine_registries::WorldClockSystems;
use mcrs_minecraft_environment::WorldClocks;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSetTime;
use mcrs_minecraft_resource_id::Id;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientGameTime(pub Option<i64>);

pub(crate) fn add_systems(app: &mut App) {
    app.init_resource::<ClientGameTime>()
        .add_systems(
            FixedUpdate,
            count_game_tick
                .in_set(WorldClockSystems)
                .run_if(game_time_known),
        )
        .add_observer(on_set_time);
}

pub(crate) fn reset_game_time(mut time: ResMut<ClientGameTime>) {
    time.set_if_neq(ClientGameTime::default());
}

fn game_time_known(time: Res<ClientGameTime>) -> bool {
    time.0.is_some()
}

fn count_game_tick(mut time: ResMut<ClientGameTime>) {
    if let Some(game_time) = time.0.as_mut() {
        *game_time = game_time.saturating_add(1);
    }
}

fn on_set_time(
    event: On<Received<ClientboundSetTime>>,
    mut time: ResMut<ClientGameTime>,
    mut clocks: ResMut<WorldClocks>,
) {
    let Some(packet) = event.packet() else {
        return;
    };
    let elapsed = time
        .0
        .map_or(0, |last| packet.game_time.saturating_sub(last));
    time.set_if_neq(ClientGameTime(Some(packet.game_time)));
    if elapsed != 0 {
        for (_, state) in clocks.iter_mut() {
            state.advance_by_game_ticks(elapsed);
        }
    }
    let count = clocks.len();
    for update in &packet.clocks {
        let Some(id) = u16::try_from(update.clock.0)
            .ok()
            .and_then(|number| Id::checked(number, count))
        else {
            continue;
        };
        let synced = clocks
            .bypass_change_detection()
            .get_mut(id)
            .is_some_and(|state| {
                state.sync(update.total_ticks.0, update.partial_tick, update.rate)
            });
        if synced {
            clocks.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::receive;
    use mcrs_minecraft_engine_registries::WorldClockPlugin;
    use mcrs_minecraft_environment::AdvanceTime;
    use mcrs_minecraft_environment::ClockTime;
    use mcrs_minecraft_environment_key::registry_keys::WorldClock;
    use mcrs_minecraft_protocol::{VarInt, VarLong};
    use mcrs_minecraft_protocol_clientbound::clientbound::ClockUpdate;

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

    fn clock_state(app: &App, clock: Id<WorldClock>) -> ClockTime {
        *app.world().resource::<WorldClocks>().get(clock).unwrap()
    }

    fn set_time(
        app: &mut App,
        connection: Entity,
        game_time: i64,
        clock: Option<(i32, i64, f32, f32)>,
    ) {
        let clocks = clock
            .into_iter()
            .map(|(id, total_ticks, partial_tick, rate)| ClockUpdate {
                clock: VarInt(id),
                total_ticks: VarLong(total_ticks),
                partial_tick,
                rate,
            })
            .collect();
        receive(app, connection, &ClientboundSetTime { game_time, clocks });
    }

    #[test]
    fn set_time_advances_clocks_for_stopped_fractional_and_negative_rates() {
        let (mut app, connection, clock) = test_app();
        set_time(&mut app, connection, 100, Some((0, 6000, 0.5, 0.0)));
        for _ in 0..20 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let state = clock_state(&app, clock);
        assert_eq!(state.total_ticks, 6000);
        assert_eq!(state.partial_tick, 0.5);

        set_time(&mut app, connection, 120, Some((0, 100, 0.0, 0.25)));
        for _ in 0..10 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let state = clock_state(&app, clock);
        assert_eq!(state.total_ticks, 102);
        assert_eq!(state.partial_tick, 0.5);

        set_time(&mut app, connection, 130, Some((0, 100, 0.0, -1.0)));
        for _ in 0..5 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let state = clock_state(&app, clock);
        assert_eq!(state.total_ticks, 95);
        assert_eq!(state.partial_tick, 0.0);
    }

    #[test]
    fn set_time_with_empty_entries_advances_existing_clocks_in_f64() {
        let (mut app, connection, clock) = test_app();
        let past_f32_exact = 16_777_217_i64;
        set_time(&mut app, connection, 100, Some((0, 0, 0.0, 1.0)));
        set_time(&mut app, connection, 100 + past_f32_exact, None);
        let state = clock_state(&app, clock);
        assert_eq!(state.total_ticks, past_f32_exact);
        assert_eq!(state.partial_tick, 0.0);
        assert_eq!(
            *app.world().resource::<ClientGameTime>(),
            ClientGameTime(Some(100 + past_f32_exact))
        );

        set_time(&mut app, connection, 115, Some((0, 100, 0.0, -1.0)));
        set_time(&mut app, connection, 120, None);
        let state = clock_state(&app, clock);
        assert_eq!(state.total_ticks, 95);
    }

    #[test]
    fn frozen_ticks_do_not_advance_game_time_or_rewind_clocks() {
        let (mut app, connection, clock) = test_app();
        set_time(&mut app, connection, 500, Some((0, 6000, 0.25, 1.0)));

        app.insert_resource(AdvanceTime(false));
        for _ in 0..10 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(
            *app.world().resource::<ClientGameTime>(),
            ClientGameTime(Some(500))
        );
        set_time(&mut app, connection, 500, None);
        assert_eq!(
            clock_state(&app, clock),
            ClockTime {
                total_ticks: 6000,
                partial_tick: 0.25,
                rate: 1.0,
                paused: false,
            }
        );
    }

    #[test]
    fn set_time_rejects_non_finite_without_touching_change_tick() {
        let (mut app, connection, clock) = test_app();
        let initial = ClockTime {
            total_ticks: 6000,
            partial_tick: 0.25,
            rate: 1.0,
            paused: false,
        };
        set_time(&mut app, connection, 500, Some((0, 6000, 0.25, 1.0)));

        for (partial_tick, rate) in [(f32::NAN, 1.0), (0.5, f32::INFINITY)] {
            let before_tick = app.world().resource_ref::<WorldClocks>().last_changed();
            app.world_mut().increment_change_tick();
            set_time(
                &mut app,
                connection,
                500,
                Some((0, 999, partial_tick, rate)),
            );
            let clocks = app.world().resource_ref::<WorldClocks>();
            assert_eq!(clocks.last_changed(), before_tick);
            assert_eq!(*clocks.get(clock).unwrap(), initial);
        }

        for _ in 0..3 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        let after_ticks = clock_state(&app, clock);
        assert_eq!(after_ticks.total_ticks, 6003);
        assert!(after_ticks.partial_tick.is_finite());
        assert!(after_ticks.rate.is_finite());
    }

    #[test]
    fn set_time_with_mixed_valid_and_invalid_entries_applies_only_valid() {
        let (mut app, connection) = app_with_clocks(2);
        let first = Id::<WorldClock>::checked(0, 2).unwrap();
        let second = Id::<WorldClock>::checked(1, 2).unwrap();

        set_time(&mut app, connection, 100, Some((0, 1000, 0.25, 1.0)));
        receive(
            &mut app,
            connection,
            &ClientboundSetTime {
                game_time: 100,
                clocks: vec![
                    ClockUpdate {
                        clock: VarInt(0),
                        total_ticks: VarLong(9999),
                        partial_tick: f32::NAN,
                        rate: 1.0,
                    },
                    ClockUpdate {
                        clock: VarInt(1),
                        total_ticks: VarLong(2000),
                        partial_tick: 0.5,
                        rate: 2.0,
                    },
                ],
            },
        );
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
        assert_eq!(clocks.get(first).unwrap().total_ticks, 1001);
        assert_eq!(clocks.get(second).unwrap().total_ticks, 2002);
        assert!(clocks.get(first).unwrap().partial_tick.is_finite());
        assert!(clocks.get(second).unwrap().partial_tick.is_finite());
    }
}
