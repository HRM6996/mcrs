use bevy_app::FixedUpdate;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::Messages;
use bevy_ecs::schedule::IntoScheduleConfigs;
use glam::DVec3;
use mcrs_minecraft_engine_damage::{Died, Dying, Health, HurtTimers, InitialHealth};
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_tick::GameTickSystems;
use mcrs_minecraft_entity_key::{EntityUuid, WriterKey};

use crate::scene;
use crate::scene::Executor;

fn counters(app: &bevy_app::App, entity: Entity) -> (u8, u8, Option<u8>) {
    let world = app.world();
    let timers = world
        .get::<HurtTimers>(entity)
        .expect("a living entity")
        .state();
    let dying = world
        .get::<Dying>(entity)
        .map(|dying| dying.state().death_time);
    (timers.hurt_time, timers.damage_cooldown, dying)
}

#[test]
fn a_lethal_hit_dies_once_and_the_counters_run_down_on_the_hit_mob_only() {
    let mut app = scene::app(Executor::Single);
    let doomed = scene::living(&mut app, 1, 10.0);
    let idle = scene::living(&mut app, 2, 10.0);
    let idle_changed = |app: &bevy_app::App| {
        let entity = app.world().entity(idle);
        [
            entity.get_change_ticks::<Health>(),
            entity.get_change_ticks::<HurtTimers>(),
        ]
        .map(|ticks| ticks.expect("a living entity").changed)
    };
    let idle_before = idle_changed(&app);
    scene::push(
        &mut app,
        scene::request(doomed, 100.0, 0, WriterKey::Command { sequence: 0 }),
    );
    for _ in 0..6 {
        scene::tick(&mut app);
    }
    let deaths: Vec<_> = app
        .world()
        .resource::<Messages<Died>>()
        .iter_current_update_messages()
        .map(|died| died.target)
        .collect();
    assert_eq!(deaths, [doomed], "one death for one lethal hit");
    assert_eq!(
        counters(&app, doomed),
        (4, 14, Some(6)),
        "the hit tick and five ticks after it count down"
    );
    assert_eq!(
        idle_changed(&app),
        idle_before,
        "an untouched mob is never written"
    );
}

#[test]
fn a_spawn_with_a_running_timer_or_a_death_time_enters_the_work_list() {
    let mut app = scene::app(Executor::Single);
    let hurt = scene::living(&mut app, 1, 10.0);
    let dead = scene::living(&mut app, 2, 10.0);
    scene::with_initial_health(
        &mut app,
        hurt,
        InitialHealth {
            hurt_time: 3,
            ..InitialHealth::new(10.0)
        },
    );
    scene::with_initial_health(
        &mut app,
        dead,
        InitialHealth {
            death_time: 5,
            ..InitialHealth::new(0.0)
        },
    );
    scene::tick(&mut app);
    assert_eq!(
        [counters(&app, hurt), counters(&app, dead)],
        [(2, 0, None), (0, 0, Some(6))],
        "the first tick after the spawn counts each initial timer once"
    );
}

#[test]
fn a_player_counts_in_a_frozen_tick_and_a_mob_does_not() {
    let mut app = scene::app(Executor::Single);
    app.configure_sets(FixedUpdate, GameTickSystems.run_if(|| false));
    let mob = scene::living(&mut app, 1, 10.0);
    let player = app
        .world_mut()
        .spawn((Player, EntityUuid::from_u128(2), Transform::default()))
        .id();
    scene::with_health(&mut app, player, 10.0);
    let writer = WriterKey::Command { sequence: 0 };
    for target in [mob, player] {
        scene::push(&mut app, scene::request(target, 100.0, 0, writer));
    }
    for _ in 0..3 {
        scene::tick(&mut app);
    }
    assert_eq!(
        [counters(&app, mob), counters(&app, player)],
        [(10, 20, Some(0)), (7, 17, Some(3))],
        "the frozen game stops the counters of a mob and not those of a player"
    );
}

#[test]
fn an_entity_without_motion_state_takes_hits_and_dies_at_the_position_of_the_hit_entry() {
    let mut app = scene::app(Executor::Single);
    let transform = Transform::from_xyz(3.5, 70.0, -2.5);
    let player = app
        .world_mut()
        .spawn((EntityUuid::from_u128(7), transform))
        .id();
    scene::with_health(&mut app, player, 20.0);
    let writer = WriterKey::Command { sequence: 0 };
    scene::push(&mut app, scene::request(player, 4.0, 0, writer));
    scene::tick(&mut app);
    let health = app
        .world()
        .get::<Health>(player)
        .map(|health| health.state().health);
    assert_eq!(health, Some(16.0), "a hit of 4 lowers 20 health to 16");
    for _ in 0..10 {
        scene::tick(&mut app);
    }
    let entry = DVec3::new(-8.5, 71.0, 12.5);
    scene::push(
        &mut app,
        scene::Request {
            position: Some(entry),
            ..scene::request(player, 100.0, 0, writer)
        },
    );
    scene::tick(&mut app);
    let deaths: Vec<_> = app
        .world()
        .resource::<Messages<Died>>()
        .iter_current_update_messages()
        .map(|died| (died.target, died.position))
        .collect();
    assert_eq!(
        deaths,
        [(player, entry)],
        "a lethal hit reports the death at the position of its entry, not at the transform"
    );
}

#[test]
fn only_a_death_sets_the_dying_pose_and_a_spawn_at_no_health_is_still_removed() {
    for (case, health, hits, deaths, died) in [
        ("spawned at no health", 0.0, 0, 0, false),
        ("killed by a hit", 10.0, 1, 1, true),
    ] {
        let mut app = scene::app(Executor::Single);
        let entity = scene::living(&mut app, 1, health);
        let writer = WriterKey::Command { sequence: 0 };
        scene::push(&mut app, scene::request(entity, 100.0, 0, writer));
        for _ in 0..20 {
            scene::tick(&mut app);
        }
        let died_count = app
            .world()
            .resource::<Messages<Died>>()
            .iter_current_update_messages()
            .count();
        let dying = app
            .world()
            .get::<Dying>(entity)
            .map(|dying| (dying.died(), dying.state().death_time));
        assert_eq!(
            (scene::damaged(&app).len(), died_count, dying),
            (hits, deaths, Some((died, 20))),
            "{case}"
        );
    }
}
