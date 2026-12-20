use core::f32::consts::PI;

use mcrs_minecraft_mob_effect::EffectDuration;

const FLICKER_START: u32 = 200;
const FLICKER_CENTRE: f32 = 0.7;
const FLICKER_AMPLITUDE: f32 = 0.3;
const FLICKER_RATE: f32 = 0.2;

#[must_use]
pub fn night_vision_strength(duration: EffectDuration, partial_tick: f32) -> f32 {
    match duration {
        EffectDuration::Ticks(ticks) if ticks <= FLICKER_START => {
            FLICKER_CENTRE
                + FLICKER_AMPLITUDE * ((ticks as f32 - partial_tick) * PI * FLICKER_RATE).sin()
        }
        EffectDuration::Ticks(_) | EffectDuration::Infinite => 1.0,
    }
}
