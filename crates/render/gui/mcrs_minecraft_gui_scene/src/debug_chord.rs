use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

pub const DEBUG_MODIFIER: KeyCode = KeyCode::F3;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct DebugOverlay(pub bool);

#[derive(Resource, Default, PartialEq)]
pub struct DebugModifier {
    used: bool,
}

impl DebugModifier {
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct DebugOverlayToggle;

#[derive(SystemParam)]
pub struct DebugChord<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    modifier: Option<ResMut<'w, DebugModifier>>,
}

impl DebugChord<'_> {
    pub fn claim(&mut self) -> bool {
        let held = self.keys.pressed(DEBUG_MODIFIER);
        if held && let Some(modifier) = &mut self.modifier {
            modifier.set_if_neq(DebugModifier { used: true });
        }
        held
    }
}
