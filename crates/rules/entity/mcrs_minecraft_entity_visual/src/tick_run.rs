#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TickRun {
    #[default]
    Ticks,
    Stopped,
}

impl TickRun {
    #[must_use]
    pub fn partial_tick(self, residual: f32) -> f32 {
        match self {
            Self::Ticks => residual,
            Self::Stopped => 1.0,
        }
    }
}
