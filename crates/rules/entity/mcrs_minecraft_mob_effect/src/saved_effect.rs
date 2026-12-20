use alloc::boxed::Box;
use alloc::vec::Vec;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::active_effects::ActiveEffects;
use crate::effect::Effect;
use crate::effect_duration::EffectDuration;
use crate::effect_flags::EffectFlags;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEffect {
    id: MobEffect,
    #[serde(default)]
    amplifier: u8,
    #[serde(default)]
    duration: i32,
    #[serde(default)]
    ambient: bool,
    #[serde(default = "shown")]
    show_particles: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show_icon: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden_effect: Option<Box<SavedHiddenEffect>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedHiddenEffect {
    #[serde(default)]
    amplifier: u8,
    #[serde(default)]
    duration: i32,
    #[serde(default)]
    ambient: bool,
    #[serde(default = "shown")]
    show_particles: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show_icon: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden_effect: Option<Box<SavedHiddenEffect>>,
}

fn shown() -> bool {
    true
}

fn flags(ambient: bool, show_particles: bool, show_icon: Option<bool>) -> EffectFlags {
    EffectFlags {
        ambient,
        visible: show_particles,
        icon: show_icon.unwrap_or(show_particles),
    }
}

fn saved_icon(flags: EffectFlags) -> Option<bool> {
    (flags.icon != flags.visible).then_some(flags.icon)
}

impl SavedHiddenEffect {
    fn of(effect: &Effect) -> Self {
        Self {
            amplifier: effect.amplifier,
            duration: effect.duration.to_raw(),
            ambient: effect.flags.ambient,
            show_particles: effect.flags.visible,
            show_icon: saved_icon(effect.flags),
            hidden_effect: effect.hidden().map(|hidden| Box::new(Self::of(hidden))),
        }
    }

    fn into_effect(self, kind: MobEffect) -> Effect {
        let hidden = self.hidden_effect.map(|hidden| hidden.into_effect(kind));
        Effect::new(
            kind,
            self.amplifier,
            EffectDuration::from_raw(self.duration),
            flags(self.ambient, self.show_particles, self.show_icon),
        )
        .with_hidden(hidden)
    }
}

impl SavedEffect {
    fn of(effect: &Effect) -> Self {
        Self {
            id: effect.kind,
            amplifier: effect.amplifier,
            duration: effect.duration.to_raw(),
            ambient: effect.flags.ambient,
            show_particles: effect.flags.visible,
            show_icon: saved_icon(effect.flags),
            hidden_effect: effect
                .hidden()
                .map(|hidden| Box::new(SavedHiddenEffect::of(hidden))),
        }
    }

    fn into_effect(self) -> Effect {
        let hidden = self.hidden_effect.map(|hidden| hidden.into_effect(self.id));
        Effect::new(
            self.id,
            self.amplifier,
            EffectDuration::from_raw(self.duration),
            flags(self.ambient, self.show_particles, self.show_icon),
        )
        .with_hidden(hidden)
    }
}

impl Serialize for ActiveEffects {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter().map(SavedEffect::of))
    }
}

impl<'de> Deserialize<'de> for ActiveEffects {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = Vec::<SavedEffect>::deserialize(deserializer)?;
        let mut effects = ActiveEffects::default();
        for entry in saved {
            effects.replace(entry.into_effect());
        }
        Ok(effects)
    }
}
