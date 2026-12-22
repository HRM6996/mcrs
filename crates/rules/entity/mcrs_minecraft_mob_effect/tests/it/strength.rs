use mcrs_minecraft_mob_effect::{EffectDuration, night_vision_strength};

const TOLERANCE: f32 = 1e-4;

#[test]
fn the_night_vision_strength_flickers_in_the_last_200_ticks() {
    for (duration, partial_tick, strength) in [
        (EffectDuration::Infinite, 0.0, 1.0),
        (EffectDuration::Ticks(201), 0.0, 1.0),
        (EffectDuration::Ticks(200), 0.0, 0.7),
        (EffectDuration::Ticks(199), 0.0, 0.5237),
        (EffectDuration::Ticks(198), 0.0, 0.4147),
        (EffectDuration::Ticks(197), 0.5, 0.4573),
        (EffectDuration::Ticks(194), 0.0, 0.8763),
        (EffectDuration::Ticks(193), 0.0, 0.9853),
        (EffectDuration::Ticks(0), 0.5, 0.6073),
    ] {
        let n = night_vision_strength(duration, partial_tick);
        assert!(
            (n - strength).abs() <= TOLERANCE,
            "CEFX-TEST-004 d={duration:?} pt={partial_tick}: N is {n}, the specification states {strength}"
        );
    }
}
