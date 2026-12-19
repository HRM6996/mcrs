use mcrs_minecraft_motion_state::CORPSE_REMOVAL_TICKS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DyingState {
    pub death_time: u8,
}

impl DyingState {
    #[must_use]
    pub const fn corpse_removed(&self) -> bool {
        self.death_time >= CORPSE_REMOVAL_TICKS
    }

    pub const fn advance(&mut self) {
        self.death_time = self.death_time.saturating_add(1);
    }
}
