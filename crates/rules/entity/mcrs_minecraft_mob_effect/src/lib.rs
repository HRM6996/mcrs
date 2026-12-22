#![no_std]

extern crate alloc;

mod active_effects;
mod darkness_blend;
mod effect;
mod effect_change;
mod effect_duration;
mod effect_flags;
mod effect_strength;
mod immunity;
mod saved_effect;

pub use active_effects::ActiveEffects;
pub use darkness_blend::{BlendStart, DarknessBlend};
pub use effect::{Effect, EffectLevel};
pub use effect_change::{EffectChange, EffectOutcome, EffectSnapshot};
pub use effect_duration::EffectDuration;
pub use effect_flags::EffectFlags;
pub use effect_strength::{blindness_strength, night_vision_strength};
pub use immunity::immune;
