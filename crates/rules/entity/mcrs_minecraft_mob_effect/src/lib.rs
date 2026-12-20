#![no_std]

extern crate alloc;

mod active_effects;
mod effect;
mod effect_change;
mod effect_duration;
mod effect_flags;
mod immunity;
mod saved_effect;

pub use active_effects::ActiveEffects;
pub use effect::Effect;
pub use effect_change::{EffectChange, EffectOutcome, EffectSnapshot};
pub use effect_duration::EffectDuration;
pub use effect_flags::EffectFlags;
pub use immunity::immune;
