use core::f32::consts::PI;

use crate::EffectDuration;

const FLICKER_START: u32 = 200;
const FLICKER_CENTRE: f32 = 0.7;
const FLICKER_AMPLITUDE: f32 = 0.3;
const FLICKER_RATE: f32 = 0.2;
const BLINDNESS_FADE_TICKS: f32 = 20.0;

#[must_use]
pub fn night_vision_strength(duration: EffectDuration, partial_tick: f32) -> f32 {
    match duration {
        EffectDuration::Ticks(ticks) if ticks <= FLICKER_START => {
            FLICKER_CENTRE
                + FLICKER_AMPLITUDE * libm::sinf((ticks as f32 - partial_tick) * PI * FLICKER_RATE)
        }
        EffectDuration::Ticks(_) | EffectDuration::Infinite => 1.0,
    }
}

#[must_use]
pub fn blindness_strength(duration: EffectDuration) -> f32 {
    match duration {
        EffectDuration::Ticks(ticks) => (ticks as f32 / BLINDNESS_FADE_TICKS).min(1.0),
        EffectDuration::Infinite => 1.0,
    }
}
