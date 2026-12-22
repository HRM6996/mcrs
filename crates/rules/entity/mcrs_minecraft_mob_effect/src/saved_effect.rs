use alloc::boxed::Box;
use alloc::vec::Vec;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::active_effects::ActiveEffects;
use crate::effect::{Effect, EffectLevel};
use crate::effect_duration::EffectDuration;
use crate::effect_flags::EffectFlags;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEffect {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<MobEffect>,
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
    hidden_effect: Option<Box<SavedEffect>>,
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

impl SavedEffect {
    fn of(id: Option<MobEffect>, level: &EffectLevel) -> Self {
        Self {
            id,
            amplifier: level.amplifier,
            duration: level.duration.to_raw(),
            ambient: level.flags.ambient,
            show_particles: level.flags.visible,
            show_icon: saved_icon(level.flags),
            hidden_effect: level
                .hidden()
                .map(|hidden| Box::new(Self::of(None, hidden))),
        }
    }

    fn into_level(self) -> Result<EffectLevel, &'static str> {
        let hidden = match self.hidden_effect {
            Some(hidden) if hidden.id.is_some() => {
                return Err("a hidden effect must not have an id");
            }
            Some(hidden) => Some(hidden.into_level()?),
            None => None,
        };
        Ok(EffectLevel::new(
            self.amplifier,
            EffectDuration::from_raw(self.duration),
            flags(self.ambient, self.show_particles, self.show_icon),
        )
        .with_hidden(hidden))
    }

    fn into_effect(self) -> Result<Effect, &'static str> {
        let kind = self.id.ok_or("an effect must have an id")?;
        Ok(Effect {
            kind,
            level: self.into_level()?,
        })
    }
}

impl Serialize for ActiveEffects {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(
            self.iter()
                .map(|effect| SavedEffect::of(Some(effect.kind), &effect.level)),
        )
    }
}

impl<'de> Deserialize<'de> for ActiveEffects {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved = Vec::<SavedEffect>::deserialize(deserializer)?;
        let mut effects = ActiveEffects::default();
        for entry in saved {
            effects.replace(entry.into_effect().map_err(D::Error::custom)?);
        }
        Ok(effects)
    }
}
