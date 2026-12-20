use bevy_ecs::component::Component;
use mcrs_minecraft_mob_effect::EffectDuration;
use mcrs_minecraft_numeric::lerp;

const BLEND_TICKS: f32 = 22.0;
const TARGET_LIMIT: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlendStart {
    FadeIn,
    Settled,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct DarknessBlend {
    pub current: f32,
    pub previous: f32,
}

impl DarknessBlend {
    #[must_use]
    pub(crate) fn start(duration: EffectDuration, start: BlendStart) -> Self {
        let value = match start {
            BlendStart::FadeIn => 0.0,
            BlendStart::Settled => target(duration),
        };
        Self {
            current: value,
            previous: value,
        }
    }

    #[must_use]
    pub(crate) fn stepped(self, duration: EffectDuration) -> Self {
        let step = 1.0 / BLEND_TICKS;
        Self {
            current: self.current + (target(duration) - self.current).clamp(-step, step),
            previous: self.current,
        }
    }

    #[must_use]
    pub fn at(self, partial_tick: f32) -> f32 {
        lerp(partial_tick, self.previous, self.current)
    }
}

fn target(duration: EffectDuration) -> f32 {
    match duration {
        EffectDuration::Ticks(ticks) if ticks <= TARGET_LIMIT => 0.0,
        EffectDuration::Ticks(_) | EffectDuration::Infinite => 1.0,
    }
}
