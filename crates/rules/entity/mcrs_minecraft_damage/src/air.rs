use mcrs_minecraft_entity_key::KeyedStream;

const MAX_AIR: i16 = 300;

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

    pub fn breathe(&mut self, _breath: Breath, _stream: &KeyedStream) -> AirStep {
        AirStep::Breathes
    }
}
