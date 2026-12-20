use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::prelude::*;

pub const DEBUG_MODIFIER: KeyCode = KeyCode::F3;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct DebugOverlay(pub bool);

#[derive(Resource, Default, PartialEq, Eq)]
pub struct DebugModifier {
    down: bool,
    used: bool,
    suppressed: [Option<KeyCode>; 8],
}

impl DebugModifier {
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }

    pub fn is_suppressed(&self, key: KeyCode) -> bool {
        self.suppressed.contains(&Some(key))
    }

    fn suppress(&mut self, key: KeyCode) {
        if self.is_suppressed(key) {
            return;
        }
        if let Some(slot) = self.suppressed.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(key);
        }
    }

    fn release_suppressed(&mut self, key: KeyCode) {
        for slot in &mut self.suppressed {
            if *slot == Some(key) {
                *slot = None;
            }
        }
    }

    fn clear_suppressed(&mut self) {
        self.suppressed = [None; 8];
    }
}

#[derive(Resource, Default)]
pub struct DebugChordKeys(Vec<KeyCode>);

impl DebugChordKeys {
    pub fn register(&mut self, key: KeyCode) {
        if !self.0.contains(&key) {
            self.0.push(key);
        }
    }

    pub fn contains(&self, key: KeyCode) -> bool {
        self.0.contains(&key)
    }
}

#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DebugChordPressed(pub KeyCode);

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DebugChordSystems {
    Track,
    Handle,
    Toggle,
}

pub struct DebugChordPlugin;

impl Plugin for DebugChordPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugModifier>()
            .init_resource::<DebugChordKeys>()
            .add_message::<DebugChordPressed>()
            .configure_sets(PreUpdate, DebugChordSystems::Track.after(InputSystems))
            .configure_sets(
                Update,
                (DebugChordSystems::Handle, DebugChordSystems::Toggle).chain(),
            )
            .add_systems(
                PreUpdate,
                track_debug_chords
                    .run_if(keyboard_changed)
                    .in_set(DebugChordSystems::Track),
            );
    }
}

#[cfg_attr(mcrs_lint, mcrs::event_condition)]
fn keyboard_changed(
    mut keys: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
) -> bool {
    let keys = keys.read().count() > 0;
    let lost = lost.read().count() > 0;
    keys || lost
}

fn track_debug_chords(
    mut keys: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    chord_keys: Res<DebugChordKeys>,
    mut modifier: ResMut<DebugModifier>,
    mut chords: MessageWriter<DebugChordPressed>,
) {
    let focus_lost = lost.read().count() > 0;
    let mut down = modifier.down && !focus_lost;
    let mut next = DebugModifier {
        down,
        used: modifier.used,
        suppressed: modifier.suppressed,
    };
    if focus_lost {
        next.clear_suppressed();
    }
    for event in keys.read().filter(|event| !event.repeat) {
        if event.key_code == DEBUG_MODIFIER {
            down = event.state.is_pressed();
        } else if event.state.is_pressed() {
            if down {
                chords.write(DebugChordPressed(event.key_code));
                if chord_keys.contains(event.key_code) {
                    next.suppress(event.key_code);
                }
            }
        } else {
            next.release_suppressed(event.key_code);
        }
    }
    if modifier.down != down || modifier.suppressed != next.suppressed {
        modifier.down = down;
        modifier.suppressed = next.suppressed;
    }
}

#[derive(SystemParam)]
pub struct DebugChord<'w, 's> {
    modifier: ResMut<'w, DebugModifier>,
    chords: MessageReader<'w, 's, DebugChordPressed>,
}

impl DebugChord<'_, '_> {
    pub fn claim(&mut self) -> bool {
        let down = self.modifier.down;
        if down {
            self.mark_used();
        }
        down
    }

    pub fn presses(&mut self, key: KeyCode) -> usize {
        let presses = self.chords.read().filter(|chord| chord.0 == key).count();
        if presses > 0 {
            self.mark_used();
        }
        presses
    }

    fn mark_used(&mut self) {
        self.modifier
            .reborrow()
            .map_unchanged(|modifier| &mut modifier.used)
            .set_if_neq(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::ButtonState;
    use bevy::input::InputPlugin;
    use bevy::input::keyboard::Key;

    fn key_event(key_code: KeyCode, logical_key: Key, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((InputPlugin, DebugChordPlugin));
        app.world_mut()
            .resource_mut::<DebugChordKeys>()
            .register(KeyCode::KeyA);
        app
    }

    fn send(app: &mut App, event: KeyboardInput) {
        app.world_mut().write_message(event);
        app.update();
    }

    #[test]
    fn suppresses_registered_chord_key_until_release_even_after_modifier_release() {
        let mut app = test_app();
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Pressed),
        );
        send(
            &mut app,
            key_event(
                KeyCode::KeyA,
                Key::Character("a".into()),
                ButtonState::Pressed,
            ),
        );
        assert!(
            app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyA)
        );
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Released),
        );
        assert!(
            app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyA)
        );
        send(
            &mut app,
            key_event(
                KeyCode::KeyA,
                Key::Character("a".into()),
                ButtonState::Released,
            ),
        );
        assert!(
            !app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyA)
        );
    }

    #[test]
    fn leaves_unregistered_and_preheld_keys_unsuppressed() {
        let mut app = test_app();
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Pressed),
        );
        send(
            &mut app,
            key_event(
                KeyCode::KeyW,
                Key::Character("w".into()),
                ButtonState::Pressed,
            ),
        );
        assert!(
            !app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyW)
        );
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Released),
        );

        send(
            &mut app,
            key_event(
                KeyCode::KeyA,
                Key::Character("a".into()),
                ButtonState::Pressed,
            ),
        );
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Pressed),
        );
        assert!(
            !app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyA)
        );
    }

    #[test]
    fn focus_loss_clears_modifier_and_suppressed_keys() {
        let mut app = test_app();
        send(
            &mut app,
            key_event(DEBUG_MODIFIER, Key::F3, ButtonState::Pressed),
        );
        send(
            &mut app,
            key_event(
                KeyCode::KeyA,
                Key::Character("a".into()),
                ButtonState::Pressed,
            ),
        );
        assert!(
            app.world()
                .resource::<DebugModifier>()
                .is_suppressed(KeyCode::KeyA)
        );
        app.world_mut().write_message(KeyboardFocusLost);
        app.update();
        let modifier = app.world().resource::<DebugModifier>();
        assert!(!modifier.down);
        assert!(!modifier.is_suppressed(KeyCode::KeyA));
    }
}
