use bevy::prelude::*;

pub const DEBUG_MODIFIER: KeyCode = KeyCode::F3;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct DebugOverlay(pub bool);

#[derive(Resource, Default, PartialEq)]
pub struct DebugModifier {
    pub used: bool,
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DebugOverlayToggle;

#[must_use]
pub fn debug_chord(keys: &ButtonInput<KeyCode>, key: KeyCode) -> bool {
    keys.pressed(DEBUG_MODIFIER) && keys.just_pressed(key)
}
