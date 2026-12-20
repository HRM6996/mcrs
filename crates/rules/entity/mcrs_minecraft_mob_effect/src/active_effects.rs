use alloc::vec::Vec;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

use crate::effect::{Effect, Fate};
use crate::effect_change::{EffectChange, EffectOutcome};
use crate::effect_duration::EffectDuration;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub struct ActiveEffects {
    effects: Vec<Effect>,
}

impl ActiveEffects {
    #[must_use]
    pub fn get(&self, kind: MobEffect) -> Option<&Effect> {
        let index = self.position(kind).ok()?;
        self.effects.get(index)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Effect> {
        self.effects.iter()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.effects.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.effects.is_empty()
    }

    pub fn add(
        &mut self,
        effect: Effect,
        admits: impl Fn(MobEffect) -> bool,
        changes: &mut Vec<EffectChange>,
    ) -> EffectOutcome {
        if !admits(effect.kind) {
            return EffectOutcome::Unchanged;
        }
        match self.position(effect.kind) {
            Err(index) => {
                changes.push(EffectChange::Added(effect.snapshot()));
                self.insert_at(index, effect);
                EffectOutcome::Changed
            }
            Ok(index) => {
                let Some(existing) = self.effects.get_mut(index) else {
                    return EffectOutcome::Unchanged;
                };
                let outcome = existing.merge(&effect);
                if outcome == EffectOutcome::Changed {
                    changes.push(EffectChange::Updated(existing.snapshot()));
                }
                outcome
            }
        }
    }

    pub fn tick(&mut self, changes: &mut Vec<EffectChange>) {
        self.effects
            .retain_mut(|effect| effect.tick(changes) == Fate::Stays);
    }

    pub fn remove(&mut self, kind: MobEffect, changes: &mut Vec<EffectChange>) -> EffectOutcome {
        if self.position(kind).is_err() {
            return EffectOutcome::Unchanged;
        }
        self.effects.retain(|effect| effect.kind != kind);
        changes.push(EffectChange::Removed(kind));
        EffectOutcome::Changed
    }

    pub fn clear(&mut self, changes: &mut Vec<EffectChange>) -> EffectOutcome {
        if self.effects.is_empty() {
            return EffectOutcome::Unchanged;
        }
        changes.extend(
            self.effects
                .drain(..)
                .map(|effect| EffectChange::Removed(effect.kind)),
        );
        EffectOutcome::Changed
    }

    pub fn count_down(&mut self) {
        for effect in &mut self.effects {
            if let EffectDuration::Ticks(ticks) = &mut effect.duration {
                *ticks = ticks.saturating_sub(1);
            }
        }
    }

    pub fn replace(&mut self, effect: Effect) {
        match self.position(effect.kind) {
            Ok(index) => {
                if let Some(slot) = self.effects.get_mut(index) {
                    *slot = effect;
                }
            }
            Err(index) => self.insert_at(index, effect),
        }
    }

    fn insert_at(&mut self, index: usize, effect: Effect) {
        self.effects.push(effect);
        if let Some(tail) = self.effects.get_mut(index..) {
            tail.rotate_right(1);
        }
    }

    fn position(&self, kind: MobEffect) -> Result<usize, usize> {
        self.effects
            .binary_search_by_key(&kind, |effect| effect.kind)
    }
}
