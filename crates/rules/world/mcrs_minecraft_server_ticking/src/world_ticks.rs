#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTicks;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTickDecision;
