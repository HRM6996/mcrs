use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::prelude::*;

pub const DEBUG_MODIFIER: KeyCode = KeyCode::F3;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct DebugOverlay(pub bool);

#[derive(Resource, Default)]
pub struct DebugModifier {
    down: bool,
    used: bool,
}

impl DebugModifier {
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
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
    modifier: ResMut<DebugModifier>,
    mut chords: MessageWriter<DebugChordPressed>,
) {
    let mut down = modifier.down && lost.read().count() == 0;
    for event in keys.read().filter(|event| !event.repeat) {
        if event.key_code == DEBUG_MODIFIER {
            down = event.state.is_pressed();
        } else if down && event.state.is_pressed() {
            chords.write(DebugChordPressed(event.key_code));
        }
    }
    modifier
        .map_unchanged(|modifier| &mut modifier.down)
        .set_if_neq(down);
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
