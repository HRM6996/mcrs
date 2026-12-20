use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

use crate::effect_duration::EffectDuration;
use crate::effect_flags::EffectFlags;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectSnapshot {
    pub kind: MobEffect,
    pub amplifier: u8,
    pub duration: EffectDuration,
    pub flags: EffectFlags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectChange {
    Added(EffectSnapshot),
    Updated(EffectSnapshot),
    Refreshed(EffectSnapshot),
    Removed(MobEffect),
}

impl EffectChange {
    #[must_use]
    pub const fn kind(self) -> MobEffect {
        match self {
            Self::Added(effect) | Self::Updated(effect) | Self::Refreshed(effect) => effect.kind,
            Self::Removed(kind) => kind,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub enum EffectOutcome {
    Changed,
    Unchanged,
}
