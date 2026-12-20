use bevy::input::common_conditions::{input_just_pressed, input_just_released, input_pressed};
use bevy::prelude::*;
use mcrs_minecraft_client_chat::ChatMessage;
use mcrs_minecraft_gui_scene::{DebugModifier, DebugOverlay, DebugOverlayToggle, GuiConfig};

const MODIFIER: KeyCode = KeyCode::F3;
const ADVANCED_TOOLTIPS: KeyCode = KeyCode::KeyH;

pub struct DebugOverlayPlugin;

impl Plugin for DebugOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugOverlay>()
            .init_resource::<DebugModifier>()
            .add_message::<ChatMessage>()
            .add_systems(
                Update,
                (
                    toggle_advanced_tooltips
                        .run_if(
                            resource_exists::<GuiConfig>
                                .and_then(input_pressed(MODIFIER))
                                .and_then(input_just_pressed(ADVANCED_TOOLTIPS)),
                        )
                        .before(DebugOverlayToggle),
                    toggle_overlay
                        .run_if(input_just_released(MODIFIER))
                        .in_set(DebugOverlayToggle),
                ),
            );
    }
}

fn toggle_overlay(
    keys: Res<ButtonInput<KeyCode>>,
    mut modifier: ResMut<DebugModifier>,
    mut overlay: ResMut<DebugOverlay>,
) {
    if keys.just_released(MODIFIER) && !std::mem::take(&mut modifier.used) {
        **overlay = !**overlay;
    }
}

fn toggle_advanced_tooltips(
    mut config: ResMut<GuiConfig>,
    mut modifier: ResMut<DebugModifier>,
    mut chat: MessageWriter<ChatMessage>,
) {
    config.advanced_tooltips = !config.advanced_tooltips;
    modifier.set_if_neq(DebugModifier { used: true });
    chat.write(ChatMessage::debug(if config.advanced_tooltips {
        "debug.advanced_tooltips.on"
    } else {
        "debug.advanced_tooltips.off"
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_text::TextContent;

    fn key_app() -> App {
        let mut app = App::new();
        app.add_plugins(DebugOverlayPlugin)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(GuiConfig {
                scale: 1,
                cursor: None,
                frozen_ticks: None,
                advanced_tooltips: false,
            });
        app
    }

    fn input(app: &mut App, key: KeyCode, pressed: bool) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if pressed {
            keys.press(key);
        } else {
            keys.release(key);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn advanced_tooltips(app: &App) -> bool {
        app.world().resource::<GuiConfig>().advanced_tooltips
    }

    fn feedback_keys(app: &mut App) -> Vec<String> {
        let messages = app.world_mut().resource_mut::<Messages<ChatMessage>>();
        let mut cursor = messages.get_cursor();
        cursor
            .read(&messages)
            .filter_map(|message| match message.text.extra.last()?.content {
                TextContent::Translate { ref translate, .. } => Some(translate.to_string()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn f3_h_toggles_advanced_tooltips_and_suppresses_overlay() {
        let mut app = key_app();
        for (on, key) in [
            (true, "debug.advanced_tooltips.on"),
            (false, "debug.advanced_tooltips.off"),
        ] {
            input(&mut app, MODIFIER, true);
            input(&mut app, ADVANCED_TOOLTIPS, true);
            assert_eq!(advanced_tooltips(&app), on);
            assert_eq!(feedback_keys(&mut app), vec![key]);
            input(&mut app, ADVANCED_TOOLTIPS, false);
            input(&mut app, MODIFIER, false);
            assert!(!**app.world().resource::<DebugOverlay>());
        }
    }

    #[test]
    fn bare_h_leaves_advanced_tooltips_unchanged() {
        let mut app = key_app();
        input(&mut app, ADVANCED_TOOLTIPS, true);
        assert!(!advanced_tooltips(&app));
        assert!(!app.world().resource::<DebugModifier>().used);
        assert!(feedback_keys(&mut app).is_empty());
    }
}
