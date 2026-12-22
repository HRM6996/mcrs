use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use mcrs_minecraft_client::input::ClientInputPlugin;
use mcrs_minecraft_client_camera::CursorFocus;
use mcrs_minecraft_client_options::ClientOptions;
use mcrs_minecraft_client_player::MovementInput;
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_world::hotbar_sync::SelectSlot;
use mcrs_minecraft_client_world::wheel_input::{WheelInput, WheelInputSet, WheelNotches};
use mcrs_minecraft_game_mode::{Abilities, GameMode, PlayerGameMode};
use mcrs_minecraft_gui_screen::{GuiScreenPlugin, ScreenEntry};
use mcrs_schedule_fixtures::ambiguous_schedule;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ClaimBy {
    #[default]
    Nobody,
    Interface,
    World,
    LateSystem,
}

#[derive(Resource, Default)]
struct Interceptors {
    claim_by: ClaimBy,
    seen_by_world: Vec<WheelNotches>,
}

fn intercept_interface(interceptors: Res<Interceptors>, mut wheel: ResMut<WheelInput>) {
    if interceptors.claim_by == ClaimBy::Interface {
        wheel.claim();
    }
}

fn intercept_world(mut interceptors: ResMut<Interceptors>, mut wheel: ResMut<WheelInput>) {
    interceptors.seen_by_world = wheel.notches().to_vec();
    if interceptors.claim_by == ClaimBy::World {
        wheel.claim();
    }
}

fn claim_late(interceptors: Res<Interceptors>, mut wheel: ResMut<WheelInput>) {
    if interceptors.claim_by == ClaimBy::LateSystem {
        wheel.claim();
    }
}

struct WheelSession {
    app: App,
    window: Entity,
    player: Entity,
}

impl WheelSession {
    fn new() -> Self {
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
        .init_resource::<Interceptors>()
        .add_systems(
            RunFixedMainLoop,
            (
                intercept_interface.in_set(WheelInputSet::InterceptInterface),
                intercept_world.in_set(WheelInputSet::InterceptWorld),
            ),
        )
        .add_systems(Update, claim_late);
        app.finish();
        app.cleanup();
        assert_eq!(
            ambiguous_schedule("client input", app.world_mut(), RunFixedMainLoop),
            None
        );
        let window = app
            .world_mut()
            .spawn((
                PrimaryWindow,
                Window::default(),
                CursorOptions {
                    grab_mode: CursorGrabMode::Locked,
                    ..default()
                },
            ))
            .id();
        let player = app
            .world_mut()
            .spawn((LocalPlayer, Abilities::new(GameMode::Survival)))
            .id();
        Self {
            app,
            window,
            player,
        }
    }

    fn scroll(&mut self, y: f32, claim_by: ClaimBy) -> Vec<SelectSlot> {
        self.app.world_mut().resource_mut::<Interceptors>().claim_by = claim_by;
        self.app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
        self.app.update();
        self.app
            .world_mut()
            .resource_mut::<Messages<SelectSlot>>()
            .drain()
            .collect()
    }

    fn seen_by_world(&self) -> &[WheelNotches] {
        &self.app.world().resource::<Interceptors>().seen_by_world
    }

    fn set_grab_mode(&mut self, grab_mode: CursorGrabMode) {
        self.app
            .world_mut()
            .get_mut::<CursorOptions>(self.window)
            .unwrap()
            .grab_mode = grab_mode;
    }

    fn flying_speed(&self) -> f32 {
        self.app
            .world()
            .get::<Abilities>(self.player)
            .unwrap()
            .flying_speed
    }
}

const ONE_NOTCH: WheelNotches = WheelNotches {
    horizontal: 0,
    vertical: 1,
};

#[test]
fn a_wheel_event_under_an_interface_has_no_result_and_keeps_the_partial_notch() {
    let mut session = WheelSession::new();
    assert_eq!(session.scroll(0.6, ClaimBy::Nobody), []);

    let screen = session.app.world_mut().spawn(ScreenEntry::default()).id();
    assert_eq!(session.scroll(1.0, ClaimBy::Nobody), [], "a screen is open");
    assert_eq!(session.seen_by_world(), []);
    session.app.world_mut().despawn(screen);

    session.set_grab_mode(CursorGrabMode::None);
    assert_eq!(
        session.scroll(1.0, ClaimBy::Nobody),
        [],
        "the cursor is free"
    );
    assert_eq!(session.seen_by_world(), []);
    session.set_grab_mode(CursorGrabMode::Locked);

    assert_eq!(
        session.scroll(0.4, ClaimBy::Nobody),
        [SelectSlot::Scroll(1)]
    );
    assert_eq!(session.seen_by_world(), [ONE_NOTCH]);
}

#[test]
fn a_claim_takes_the_notches_of_its_own_frame_only() {
    let mut session = WheelSession::new();
    for (claim_by, seen_by_world, selected) in [
        (ClaimBy::Interface, &[][..], &[][..]),
        (ClaimBy::World, &[ONE_NOTCH], &[]),
        (ClaimBy::LateSystem, &[ONE_NOTCH], &[SelectSlot::Scroll(1)]),
    ] {
        assert_eq!(session.scroll(1.0, claim_by), selected, "{claim_by:?}");
        assert_eq!(session.seen_by_world(), seen_by_world, "{claim_by:?}");
        assert_eq!(
            session.scroll(1.0, ClaimBy::Nobody),
            [SelectSlot::Scroll(1)],
            "the frame after {claim_by:?}"
        );
    }

    session.app.world_mut().despawn(session.window);
    session.scroll(1.0, ClaimBy::Nobody);
    assert_eq!(session.seen_by_world(), [], "no window");
}

#[test]
fn a_claim_keeps_the_flying_speed_of_a_spectator() {
    let mut session = WheelSession::new();
    session
        .app
        .world_mut()
        .entity_mut(session.player)
        .insert(PlayerGameMode(GameMode::Spectator));
    let initial = session.flying_speed();
    assert_eq!(session.scroll(2.0, ClaimBy::World), []);
    assert_eq!(session.flying_speed(), initial);
    assert_eq!(session.scroll(1.0, ClaimBy::Nobody), []);
    assert_eq!(session.flying_speed(), initial + 0.005);
}
