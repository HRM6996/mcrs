use bevy_ecs::component::Component;
use mcrs_minecraft_mob_effect::EffectDuration;
use mcrs_minecraft_numeric::Ticked;

const BLEND_TICKS: f32 = 22.0;
const TARGET_LIMIT: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlendStart {
    FadeIn,
    Settled,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct DarknessBlend(pub Ticked<f32>);

impl DarknessBlend {
    #[must_use]
    pub(crate) fn start(duration: EffectDuration, start: BlendStart) -> Self {
        let value = match start {
            BlendStart::FadeIn => 0.0,
            BlendStart::Settled => target(duration),
        };
        Self(Ticked::new(value))
    }

    #[must_use]
    pub(crate) fn stepped(mut self, duration: EffectDuration) -> Self {
        let step = 1.0 / BLEND_TICKS;
        let current = self.0.current;
        self.0
            .advance(current + (target(duration) - current).clamp(-step, step));
        self
    }
}

fn target(duration: EffectDuration) -> f32 {
    match duration {
        EffectDuration::Ticks(ticks) if ticks <= TARGET_LIMIT => 0.0,
        EffectDuration::Ticks(_) | EffectDuration::Infinite => 1.0,
    }
}
