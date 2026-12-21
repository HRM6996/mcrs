pub const NORMAL_TICK_RATE: f32 = 20.0;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServerTicking {
    pub tick_rate: f32,
    pub frozen: bool,
    pub steps: u64,
    runs_normally: bool,
}

impl Default for ServerTicking {
    fn default() -> Self {
        Self::new(NORMAL_TICK_RATE)
    }
}

impl ServerTicking {
    #[must_use]
    pub fn new(tick_rate: f32) -> Self {
        Self {
            tick_rate,
            frozen: false,
            steps: 0,
            runs_normally: true,
        }
    }

    #[must_use]
    pub fn runs(&self) -> bool {
        self.runs_normally
    }

    pub fn decide(&mut self) {
        self.runs_normally = !self.frozen || self.steps > 0;
        self.steps = self.steps.saturating_sub(1);
    }

    #[must_use]
    pub fn tick_speed(&self) -> f32 {
        if self.tick_rate > NORMAL_TICK_RATE {
            self.tick_rate / NORMAL_TICK_RATE
        } else {
            1.0
        }
    }

    #[must_use]
    pub fn partial_tick(&self, overstep_fraction: f32) -> f32 {
        if self.runs_normally {
            overstep_fraction
        } else {
            1.0
        }
    }
}
