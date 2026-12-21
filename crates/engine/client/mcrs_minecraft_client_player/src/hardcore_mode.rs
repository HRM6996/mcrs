use bevy::prelude::*;
use mcrs_minecraft_client_session::JoinSettings;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HardcoreMode {
    #[default]
    Off,
    On,
}

impl HardcoreMode {
    #[must_use]
    pub(crate) fn from_settings(settings: &JoinSettings) -> Self {
        if settings.hardcore {
            Self::On
        } else {
            Self::Off
        }
    }
}
