use mcrs_minecraft_codec::is_default;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockTime {
    pub total_ticks: i64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub partial_tick: f32,
    #[serde(default = "default_rate", skip_serializing_if = "is_one")]
    pub rate: f32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub paused: bool,
}

fn default_rate() -> f32 {
    1.0
}

fn is_one(value: &f32) -> bool {
    *value == 1.0
}

impl Default for ClockTime {
    fn default() -> Self {
        ClockTime {
            total_ticks: 0,
            partial_tick: 0.0,
            rate: 1.0,
            paused: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClockEdit {
    SetTotalTicks(i64),
    AddTicks(i32),
    SetPaused(bool),
    SetRate(f32),
}

impl ClockTime {
    pub fn apply(&mut self, edit: ClockEdit) {
        match edit {
            ClockEdit::SetTotalTicks(ticks) => {
                self.total_ticks = ticks;
                self.partial_tick = 0.0;
            }
            ClockEdit::AddTicks(ticks) => {
                self.total_ticks = self.total_ticks.saturating_add(i64::from(ticks)).max(0);
            }
            ClockEdit::SetPaused(paused) => self.paused = paused,
            ClockEdit::SetRate(rate) => self.rate = rate,
        }
    }

    pub fn advance(&mut self) {
        if self.paused {
            return;
        }
        let partial = self.partial_tick + self.rate;
        let whole = partial.floor();
        self.partial_tick = partial - whole;
        self.total_ticks = self.total_ticks.saturating_add(whole as i64);
    }

    pub fn sync(&mut self, total_ticks: i64, partial_tick: f32, rate: f32) -> bool {
        if !partial_tick.is_finite() || !rate.is_finite() {
            return false;
        }
        self.total_ticks = total_ticks;
        self.partial_tick = if partial_tick == 0.0 {
            0.0
        } else {
            partial_tick
        };
        self.rate = if rate == 0.0 { 0.0 } else { rate };
        true
    }

    pub fn advance_by_game_ticks(&mut self, game_ticks: i64) {
        let reached = f64::from(self.partial_tick) + game_ticks as f64 * f64::from(self.rate);
        if !reached.is_finite() {
            return;
        }
        let whole = reached.floor();
        self.partial_tick = (reached - whole) as f32;
        self.total_ticks = self.total_ticks.saturating_add(whole as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_rejects_non_finite_and_normalizes_negative_zero() {
        let initial = ClockTime {
            total_ticks: 6000,
            partial_tick: 0.25,
            rate: 1.0,
            paused: true,
        };
        let invalid = [
            (f32::NAN, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NEG_INFINITY, 1.0),
            (0.5, f32::NAN),
            (0.5, f32::INFINITY),
            (0.5, f32::NEG_INFINITY),
        ];
        for (partial_tick, rate) in invalid {
            let mut clock = initial;
            assert!(!clock.sync(999, partial_tick, rate));
            assert_eq!(clock, initial);
        }

        let mut clock = initial;
        assert!(clock.sync(123, -0.0, -0.0));
        assert_eq!(clock.total_ticks, 123);
        assert_eq!(clock.partial_tick.to_bits(), 0.0_f32.to_bits());
        assert_eq!(clock.rate.to_bits(), 0.0_f32.to_bits());
        assert!(clock.paused);

        assert!(clock.sync(456, 0.75, 2.5));
        assert_eq!(
            clock,
            ClockTime {
                total_ticks: 456,
                partial_tick: 0.75,
                rate: 2.5,
                paused: true,
            }
        );
    }

    #[test]
    fn advance_by_game_ticks_leaves_partial_tick_finite_on_overflow() {
        for (rate, game_ticks) in [
            (f32::INFINITY, 1),
            (f32::INFINITY, 0),
            (f32::NEG_INFINITY, 1),
            (f32::NAN, 1),
        ] {
            let mut clock = ClockTime {
                total_ticks: 6000,
                partial_tick: 0.25,
                rate,
                paused: false,
            };
            let before = clock;
            clock.advance_by_game_ticks(game_ticks);
            assert!(clock.partial_tick.is_finite());
            assert_eq!(clock.total_ticks, before.total_ticks);
            assert_eq!(clock.partial_tick, before.partial_tick);
        }
    }
}
