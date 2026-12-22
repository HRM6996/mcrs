#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub struct Experience {
    pub progress: f32,
    pub level: i32,
    pub total: i32,
}

#[must_use]
pub const fn points_for_level(level: i32) -> i32 {
    if level >= 30 {
        level.saturating_mul(9).saturating_sub(158)
    } else if level >= 15 {
        level.saturating_mul(5).saturating_sub(38)
    } else {
        level.saturating_mul(2).saturating_add(7)
    }
}
