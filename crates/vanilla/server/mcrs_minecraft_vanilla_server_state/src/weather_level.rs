use bevy_app::{FixedUpdate, SubApp};
use bevy_ecs::prelude::*;
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_engine_dimension::Dimension;
use mcrs_minecraft_engine_shared::Weather;
use mcrs_minecraft_engine_tick::{GameTickSystems, tick_runs_normally};
use mcrs_minecraft_engine_world::DimensionBuild;

pub(crate) fn add_weather_level(_: &World, _: &DimensionBuild<'_>, sub_app: &mut SubApp) {
    sub_app.add_systems(
        FixedUpdate,
        approach_weather
            .run_if(tick_runs_normally)
            .in_set(GameTickSystems),
    );
}

fn approach_weather(weather: Res<Weather>, mut level: Single<&mut WeatherLevel, With<Dimension>>) {
    let next = level.step_toward(weather.target_level());
    level.set_if_neq(next);
}
