use bevy::input::common_conditions::input_just_pressed;
use bevy::prelude::*;
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_gui_screen::ScreenStack;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudVisibility {
    #[default]
    Shown,
    Hidden,
}

impl HudVisibility {
    fn toggle(&mut self) {
        *self = match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        };
    }
}

pub struct HudVisibilityPlugin;

impl Plugin for HudVisibilityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudVisibility>().add_systems(
            Update,
            toggle_hud
                .run_if(input_just_pressed(KeyCode::F1).and_then(any_with_component::<Player>)),
        );
    }
}

pub(crate) fn hud_hidden(hud: Option<&HudVisibility>) -> bool {
    hud == Some(&HudVisibility::Hidden)
}

fn toggle_hud(stack: Option<Res<ScreenStack>>, mut hud: ResMut<HudVisibility>) {
    if stack.as_deref().is_none_or(ScreenStack::is_empty) {
        hud.toggle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::Key;
    use mcrs_minecraft_gui_fixtures::gui_test_app::press;
    use mcrs_minecraft_gui_screen::{GuiScreenPlugin, ScreenEntry};

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            bevy::input::InputPlugin,
            GuiScreenPlugin,
            HudVisibilityPlugin,
        ));
        app
    }

    #[test]
    fn f1_toggles_only_in_world_without_an_open_screen() {
        let mut app = test_app();
        press(&mut app, KeyCode::F1, Key::F1, None);
        assert_eq!(
            *app.world().resource::<HudVisibility>(),
            HudVisibility::Shown
        );

        app.world_mut().spawn(Player);
        press(&mut app, KeyCode::F1, Key::F1, None);
        assert_eq!(
            *app.world().resource::<HudVisibility>(),
            HudVisibility::Hidden
        );

        let screen = app.world_mut().spawn(ScreenEntry::default()).id();
        app.update();
        press(&mut app, KeyCode::F1, Key::F1, None);
        assert_eq!(
            *app.world().resource::<HudVisibility>(),
            HudVisibility::Hidden
        );

        app.world_mut().despawn(screen);
        app.update();
        press(&mut app, KeyCode::F1, Key::F1, None);
        assert_eq!(
            *app.world().resource::<HudVisibility>(),
            HudVisibility::Shown
        );
    }
}
