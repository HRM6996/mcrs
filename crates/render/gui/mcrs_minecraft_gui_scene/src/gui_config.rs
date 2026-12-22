use bevy::math::IVec2;
use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Default, PartialEq)]
pub struct GuiConfig {
    pub scale: u32,
    pub cursor: Option<IVec2>,
    pub advanced_tooltips: bool,
}
