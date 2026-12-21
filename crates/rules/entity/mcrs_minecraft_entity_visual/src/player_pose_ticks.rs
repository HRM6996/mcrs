use mcrs_minecraft_numeric::Ticked;
use mcrs_minecraft_pose::Pose;

use crate::synced_data::SyncedData;

const SWIM_AMOUNT_STEP: f32 = 0.09;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPoseTicks {
    pub swim_amount: Ticked<f32>,
    pub fall_flying_ticks: u32,
}

impl PlayerPoseTicks {
    pub fn advance(&mut self, data: &SyncedData) {
        let current = self.swim_amount.current;
        self.swim_amount.advance(if data.pose == Pose::Swimming {
            (current + SWIM_AMOUNT_STEP).min(1.0)
        } else {
            (current - SWIM_AMOUNT_STEP).max(0.0)
        });
        self.fall_flying_ticks = if data.is_fall_flying() {
            self.fall_flying_ticks.saturating_add(1)
        } else {
            0
        };
    }

    #[must_use]
    pub fn frame_swim_amount(&self, partial_tick: f32) -> f32 {
        self.swim_amount.at(partial_tick)
    }
}
