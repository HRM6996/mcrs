use crate::GameMode;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub struct Abilities {
    pub invulnerable: bool,
    pub may_fly: bool,
    pub instant_build: bool,
    pub may_build: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::component::Component))]
pub struct AbilitySpeeds {
    pub flying: f32,
    pub walking: f32,
}

impl Default for AbilitySpeeds {
    fn default() -> Self {
        Self {
            flying: 0.05,
            walking: 0.1,
        }
    }
}

impl Abilities {
    #[must_use]
    pub const fn new(mode: GameMode) -> Self {
        let (invulnerable, may_fly, instant_build, may_build) = match mode {
            GameMode::Survival => (false, false, false, true),
            GameMode::Creative => (true, true, true, true),
            GameMode::Adventure => (false, false, false, false),
            GameMode::Spectator => (true, true, false, false),
        };
        Self {
            invulnerable,
            may_fly,
            instant_build,
            may_build,
        }
    }
}
