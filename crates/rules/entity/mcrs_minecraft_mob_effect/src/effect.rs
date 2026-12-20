use alloc::boxed::Box;
use alloc::vec::Vec;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

use crate::effect_change::{EffectChange, EffectOutcome, EffectSnapshot};
use crate::effect_duration::EffectDuration;
use crate::effect_flags::EffectFlags;

const REFRESH_PERIOD: u32 = 600;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Effect {
    pub kind: MobEffect,
    pub amplifier: u8,
    pub duration: EffectDuration,
    pub flags: EffectFlags,
    hidden: Option<Box<Effect>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Stays,
    Ends,
}

impl Effect {
    #[must_use]
    pub const fn new(
        kind: MobEffect,
        amplifier: u8,
        duration: EffectDuration,
        flags: EffectFlags,
    ) -> Self {
        Self {
            kind,
            amplifier,
            duration,
            flags,
            hidden: None,
        }
    }

    #[must_use]
    pub fn hidden(&self) -> Option<&Effect> {
        self.hidden.as_deref()
    }

    #[must_use]
    pub const fn snapshot(&self) -> EffectSnapshot {
        EffectSnapshot {
            kind: self.kind,
            amplifier: self.amplifier,
            duration: self.duration,
            flags: self.flags,
        }
    }

    pub(crate) fn with_hidden(mut self, hidden: Option<Effect>) -> Self {
        self.hidden = hidden.map(Box::new);
        self
    }

    pub(crate) fn merge(&mut self, added: &Effect) -> EffectOutcome {
        let mut outcome = EffectOutcome::Unchanged;
        if added.amplifier > self.amplifier {
            if added.duration.is_shorter_than(self.duration) {
                let previous = Effect {
                    kind: self.kind,
                    amplifier: self.amplifier,
                    duration: self.duration,
                    flags: self.flags,
                    hidden: self.hidden.take(),
                };
                self.hidden = Some(Box::new(previous));
            }
            self.amplifier = added.amplifier;
            self.duration = added.duration;
            outcome = EffectOutcome::Changed;
        } else if self.duration.is_shorter_than(added.duration) {
            if added.amplifier == self.amplifier {
                self.duration = added.duration;
                outcome = EffectOutcome::Changed;
            } else {
                match self.hidden.as_deref_mut() {
                    None => self.hidden = Some(Box::new(added.clone())),
                    Some(hidden) => {
                        let _ = hidden.merge(added);
                    }
                }
            }
        }
        if (!added.flags.ambient && self.flags.ambient) || outcome == EffectOutcome::Changed {
            self.flags.ambient = added.flags.ambient;
            outcome = EffectOutcome::Changed;
        }
        if added.flags.visible != self.flags.visible {
            self.flags.visible = added.flags.visible;
            outcome = EffectOutcome::Changed;
        }
        if added.flags.icon != self.flags.icon {
            self.flags.icon = added.flags.icon;
            outcome = EffectOutcome::Changed;
        }
        outcome
    }

    pub(crate) fn tick(&mut self, changes: &mut Vec<EffectChange>) -> Fate {
        if self.duration == EffectDuration::Ticks(0) {
            changes.push(EffectChange::Removed(self.kind));
            return Fate::Ends;
        }
        if let EffectDuration::Ticks(ticks) = &mut self.duration {
            *ticks = ticks.saturating_sub(1);
        }
        let mut below = self.hidden.as_deref_mut();
        while let Some(hidden) = below {
            if let EffectDuration::Ticks(ticks) = &mut hidden.duration {
                *ticks = ticks.saturating_sub(1);
            }
            below = hidden.hidden.as_deref_mut();
        }
        if self.duration == EffectDuration::Ticks(0)
            && let Some(hidden) = self.hidden.take()
        {
            let hidden = *hidden;
            self.amplifier = hidden.amplifier;
            self.duration = hidden.duration;
            self.flags = hidden.flags;
            self.hidden = hidden.hidden;
            changes.push(EffectChange::Updated(self.snapshot()));
        }
        match self.duration {
            EffectDuration::Ticks(0) => {
                changes.push(EffectChange::Removed(self.kind));
                Fate::Ends
            }
            EffectDuration::Ticks(ticks) if ticks % REFRESH_PERIOD == 0 => {
                changes.push(EffectChange::Refreshed(self.snapshot()));
                Fate::Stays
            }
            EffectDuration::Ticks(_) | EffectDuration::Infinite => Fate::Stays,
        }
    }
}
