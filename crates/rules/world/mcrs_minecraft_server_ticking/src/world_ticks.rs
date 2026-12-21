#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTicks;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTickDecision;

#[cfg(feature = "bevy")]
#[must_use]
pub fn world_runs(ticking: Option<bevy_ecs::system::Res<crate::ServerTicking>>) -> bool {
    ticking.is_none_or(|ticking| ticking.runs())
}
