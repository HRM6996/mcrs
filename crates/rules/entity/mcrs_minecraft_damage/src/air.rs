use mcrs_minecraft_entity_key::KeyedStream;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

const MAX_AIR: i16 = 300;
const REFILL_STEP: i16 = 4;
const DROWN_THRESHOLD: i16 = -20;
const OXYGEN_BONUS_DRAW: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub struct Air(i16);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Breath {
    Drain { oxygen_bonus: f64 },
    Hold,
    Refill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum AirStep {
    Breathes,
    Drowns,
}

impl Breath {
    #[must_use]
    pub fn under_water(
        has_effect: impl Fn(MobEffect) -> bool,
        cannot_drown: bool,
        oxygen_bonus: f64,
    ) -> Self {
        if has_effect(MobEffect::WaterBreathing) || has_effect(MobEffect::ConduitPower) {
            Self::Refill
        } else if has_effect(MobEffect::BreathOfTheNautilus) {
            Self::Hold
        } else if cannot_drown {
            Self::Refill
        } else {
            Self::Drain { oxygen_bonus }
        }
    }
}

impl Default for Air {
    fn default() -> Self {
        Self(MAX_AIR)
    }
}

impl Air {
    #[must_use]
    pub const fn new(ticks: i16) -> Self {
        Self(ticks)
    }

    #[must_use]
    pub const fn ticks(self) -> i16 {
        self.0
    }

    pub fn breathe(&mut self, breath: Breath, stream: &KeyedStream) -> AirStep {
        match breath {
            Breath::Hold => {}
            Breath::Refill => {
                if self.0 < MAX_AIR {
                    self.0 = self.0.saturating_add(REFILL_STEP).min(MAX_AIR);
                }
            }
            Breath::Drain { oxygen_bonus } => {
                if !spared_by_bonus(oxygen_bonus, stream) {
                    self.0 = self.0.saturating_sub(1);
                }
                if self.0 <= DROWN_THRESHOLD {
                    self.0 = 0;
                    return AirStep::Drowns;
                }
            }
        }
        AirStep::Breathes
    }
}

fn spared_by_bonus(bonus: f64, stream: &KeyedStream) -> bool {
    bonus > 0.0 && stream.unit(OXYGEN_BONUS_DRAW) >= 1.0 / (bonus + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcrs_minecraft_entity_key::EntityUuid;

    #[test]
    fn oxygen_bonus_drains_with_the_inverse_probability() {
        let uuid = EntityUuid::from_u128(1);
        let drained = |oxygen_bonus| {
            (0..10_000)
                .filter(|&tick| {
                    let mut air = Air::default();
                    let step = air.breathe(
                        Breath::Drain { oxygen_bonus },
                        &KeyedStream::new(&uuid, tick),
                    );
                    assert_eq!(step, AirStep::Breathes);
                    air != Air::default()
                })
                .count()
        };
        assert_eq!(drained(0.0), 10_000);
        let quarter = drained(3.0);
        assert!((2300..=2700).contains(&quarter), "drained={quarter}");
        let rare = drained(1024.0);
        assert!(rare < 50, "drained={rare}");
    }
}
