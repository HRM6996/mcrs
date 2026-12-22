use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use mcrs_minecraft_client::input::{ClaimedWheel, ClientInputPlugin, WheelInputSet};
use mcrs_minecraft_client_camera::CursorFocus;
use mcrs_minecraft_client_options::ClientOptions;
use mcrs_minecraft_client_player::MovementInput;
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_world::hotbar_sync::SelectSlot;
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_gui_screen::{GuiScreenPlugin, ScreenEntry};

#[derive(Resource, Default)]
struct InterceptConfig {
    claim_next: bool,
    saw_claimed: Option<bool>,
}

fn test_interceptor(mut config: ResMut<InterceptConfig>, mut claimed: ResMut<ClaimedWheel>) {
    config.saw_claimed = Some(claimed.is_claimed());
    if config.claim_next {
        config.claim_next = false;
        claimed.claim();
    }
}

fn fixed_main_loop_ambiguity(world: &mut World) -> Option<String> {
    match world.try_schedule_scope(RunFixedMainLoop, |world, schedule| {
        if !schedule.is_changed() && schedule.systems_len() > 0 {
            return Some("RunFixedMainLoop was built before its ambiguity check".to_owned());
        }
        let settings = schedule.get_build_settings();
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..settings.clone()
        });
        let error = schedule
            .initialize(world)
            .err()
            .map(|err| err.to_string(schedule.graph(), world));
        schedule.set_build_settings(settings);
        let _ = schedule.initialize(world);
        error
    }) {
        Ok(report) => report,
        Err(err) => Some(format!("RunFixedMainLoop missing: {err:?}")),
    }
}

fn scroll(app: &mut App, y: f32) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Moved,
    });
}

fn drain_scrolls(app: &mut App) -> Vec<SelectSlot> {
    let slots = app.world().resource::<Messages<SelectSlot>>();
    let mut reader = slots.get_cursor();
    let events = reader.read(slots).copied().collect();
    app.world_mut()
        .resource_mut::<Messages<SelectSlot>>()
        .clear();
    events
}

#[test]
fn wheel_input_set_claims_for_ui_and_external_interceptors() {
    let mut app = App::new();
    app.add_plugins((
        bevy::time::TimePlugin,
        bevy::input::InputPlugin,
        GuiScreenPlugin,
        ClientInputPlugin,
    ))
    .init_resource::<AccumulatedMouseMotion>()
    .init_resource::<ClientOptions>()
    .init_resource::<CursorFocus>()
    .init_resource::<MovementInput>()
    .init_resource::<InterceptConfig>()
    .add_systems(
        RunFixedMainLoop,
        test_interceptor
            .in_set(WheelInputSet::Intercept)
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
    );
    app.finish();
    app.cleanup();

    let ambiguity = fixed_main_loop_ambiguity(app.world_mut());
    assert!(ambiguity.is_none(), "{ambiguity:?}");

    let window = app
        .world_mut()
        .spawn((
            PrimaryWindow,
            Window::default(),
            CursorOptions {
                grab_mode: CursorGrabMode::None,
                ..default()
            },
        ))
        .id();
    let player = app
        .world_mut()
        .spawn((LocalPlayer, Abilities::new(GameMode::Survival)))
        .id();

    scroll(&mut app, 1.0);
    app.update();
    assert_eq!(
        app.world().resource::<InterceptConfig>().saw_claimed,
        Some(true)
    );
    assert!(!app.world().resource::<ClaimedWheel>().is_claimed());
    assert!(drain_scrolls(&mut app).is_empty());

    app.world_mut()
        .get_mut::<CursorOptions>(window)
        .unwrap()
        .grab_mode = CursorGrabMode::Locked;
    let screen = app.world_mut().spawn(ScreenEntry::default()).id();
    scroll(&mut app, 1.0);
    app.update();
    assert_eq!(
        app.world().resource::<InterceptConfig>().saw_claimed,
        Some(true)
    );
    assert!(drain_scrolls(&mut app).is_empty());

    app.world_mut().despawn(screen);
    scroll(&mut app, 0.6);
    app.update();
    assert_eq!(
        app.world().resource::<InterceptConfig>().saw_claimed,
        Some(false)
    );
    assert!(drain_scrolls(&mut app).is_empty());

    app.world_mut().resource_mut::<InterceptConfig>().claim_next = true;
    scroll(&mut app, 1.0);
    app.update();
    assert!(!app.world().resource::<ClaimedWheel>().is_claimed());
    assert!(drain_scrolls(&mut app).is_empty());

    scroll(&mut app, 0.4);
    app.update();
    assert!(drain_scrolls(&mut app).is_empty());

    scroll(&mut app, 1.0);
    app.update();
    assert_eq!(drain_scrolls(&mut app), [SelectSlot::Scroll(1)]);

    app.world_mut()
        .entity_mut(player)
        .insert(PlayerGameMode(GameMode::Spectator));
    let initial_speed = app.world().get::<Abilities>(player).unwrap().flying_speed;
    app.world_mut().resource_mut::<InterceptConfig>().claim_next = true;
    scroll(&mut app, 2.0);
    app.update();
    assert_eq!(
        app.world().get::<Abilities>(player).unwrap().flying_speed,
        initial_speed
    );

    scroll(&mut app, 1.0);
    app.update();
    assert!(
        app.world().get::<Abilities>(player).unwrap().flying_speed > initial_speed,
        "the next unclaimed scroll adjusts spectator flying speed"
    );
}
