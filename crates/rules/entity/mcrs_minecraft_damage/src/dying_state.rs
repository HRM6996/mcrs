#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DyingState {
    pub death_time: u8,
}

impl DyingState {
    pub const fn advance(&mut self) {
        self.death_time = self.death_time.saturating_add(1);
    }
}
