use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;

pub const DEBUG_MODIFIER: KeyCode = KeyCode::F3;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct DebugOverlay(pub bool);

#[derive(Resource, Default)]
pub struct DebugModifier {
    used: bool,
}

impl DebugModifier {
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }
}

pub struct DebugChordPlugin;

impl Plugin for DebugChordPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugModifier>();
    }
}

#[derive(SystemParam)]
pub struct DebugChord<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    modifier: ResMut<'w, DebugModifier>,
}

impl DebugChord<'_> {
    pub fn claim(&mut self) -> bool {
        let held = self.keys.pressed(DEBUG_MODIFIER);
        if held {
            self.modifier
                .reborrow()
                .map_unchanged(|modifier| &mut modifier.used)
                .set_if_neq(true);
        }
        held
    }
}

pub fn chord_key_pressed(key: KeyCode) -> impl FnMut(MessageReader<KeyboardInput>) -> bool + Clone {
    move |mut events: MessageReader<KeyboardInput>| {
        events
            .read()
            .any(|event| event.key_code == key && event.state.is_pressed() && !event.repeat)
    }
}
