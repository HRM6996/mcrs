use bevy::input::common_conditions::input_just_released;
use bevy::prelude::*;
use mcrs_minecraft_client_chat::DebugFeedback;
use mcrs_minecraft_gui_scene::{
    DEBUG_MODIFIER, DebugModifier, DebugOverlay, DebugOverlayToggle, GuiConfig, debug_chord,
};

const ADVANCED_TOOLTIPS: KeyCode = KeyCode::KeyH;

pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugOverlay>()
            .init_resource::<DebugModifier>()
            .add_message::<DebugFeedback>()
            .add_systems(
                Update,
                (
                    toggle_advanced_tooltips
                        .run_if(resource_exists::<GuiConfig>.and_then(advanced_tooltips_chord))
                        .before(DebugOverlayToggle),
                    toggle_overlay
                        .run_if(input_just_released(DEBUG_MODIFIER))
                        .in_set(DebugOverlayToggle),
                ),
            );
    }
}

fn advanced_tooltips_chord(keys: Res<ButtonInput<KeyCode>>) -> bool {
    debug_chord(&keys, ADVANCED_TOOLTIPS)
}

fn toggle_overlay(mut modifier: ResMut<DebugModifier>, mut overlay: ResMut<DebugOverlay>) {
    if !std::mem::take(&mut modifier.used) {
        **overlay = !**overlay;
    }
}

fn toggle_advanced_tooltips(
    mut config: ResMut<GuiConfig>,
    mut modifier: ResMut<DebugModifier>,
    mut feedback: MessageWriter<DebugFeedback>,
) {
    config.advanced_tooltips = !config.advanced_tooltips;
    modifier.set_if_neq(DebugModifier { used: true });
    feedback.write(DebugFeedback(if config.advanced_tooltips {
        "debug.advanced_tooltips.on"
    } else {
        "debug.advanced_tooltips.off"
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::input::keyboard::Key;
    use mcrs_minecraft_gui_primitives::gui_test_app::{drained, hold, release};

    fn key_app() -> App {
        let mut app = App::new();
        app.add_plugins((InputPlugin, DebugOverlayPlugin))
            .insert_resource(GuiConfig {
                scale: 1,
                cursor: None,
                frozen_ticks: None,
                advanced_tooltips: false,
            });
        app
    }

    fn h() -> Key {
        Key::Character("h".into())
    }

    fn advanced_tooltips(app: &App) -> bool {
        app.world().resource::<GuiConfig>().advanced_tooltips
    }

    #[test]
    fn f3_h_toggles_advanced_tooltips_and_suppresses_overlay() {
        let mut app = key_app();
        for (on, key) in [
            (true, "debug.advanced_tooltips.on"),
            (false, "debug.advanced_tooltips.off"),
        ] {
            hold(&mut app, DEBUG_MODIFIER, Key::F3);
            hold(&mut app, ADVANCED_TOOLTIPS, h());
            assert_eq!(advanced_tooltips(&app), on);
            assert_eq!(drained::<DebugFeedback>(&mut app), vec![DebugFeedback(key)]);
            release(&mut app, ADVANCED_TOOLTIPS, h());
            release(&mut app, DEBUG_MODIFIER, Key::F3);
            assert!(!**app.world().resource::<DebugOverlay>());
        }
    }

    #[test]
    fn bare_h_leaves_advanced_tooltips_unchanged() {
        let mut app = key_app();
        hold(&mut app, ADVANCED_TOOLTIPS, h());
        assert!(!advanced_tooltips(&app));
        assert!(!app.world().resource::<DebugModifier>().used);
        assert!(drained::<DebugFeedback>(&mut app).is_empty());
    }
}
