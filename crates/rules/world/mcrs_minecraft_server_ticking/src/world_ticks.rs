#[cfg(feature = "bevy")]
use bevy_ecs::schedule::IntoScheduleConfigs;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTicks;

#[cfg_attr(feature = "bevy", derive(bevy_ecs::schedule::SystemSet))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldTickDecision;

#[cfg(feature = "bevy")]
pub struct WorldTicksPlugin;

#[cfg(feature = "bevy")]
impl bevy_app::Plugin for WorldTicksPlugin {
    fn build(&self, app: &mut bevy_app::App) {
        app.configure_sets(
            bevy_app::FixedUpdate,
            (
                WorldTickDecision.before(WorldTicks),
                WorldTicks.run_if(world_runs),
            ),
        );
    }
}

#[cfg(feature = "bevy")]
fn world_runs(ticking: Option<bevy_ecs::system::Res<crate::ServerTicking>>) -> bool {
    ticking.is_none_or(|ticking| ticking.runs())
}
