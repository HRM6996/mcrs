use bevy_ecs::prelude::*;
use mcrs_minecraft_engine_dimension::{GameRules, RunningDimensions};
use mcrs_minecraft_engine_shared::Weather;
use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;

pub(crate) fn weather_moves(
    weather: Res<Weather>,
    dimensions: Option<Res<RunningDimensions>>,
) -> bool {
    let weather_dimension = dimensions
        .is_some_and(|dimensions| dimensions.iter().any(|dimension| dimension.has_weather));
    weather_dimension && (weather.clear_ticks > 0 || weather.level != weather.target_level())
}

pub(crate) fn advance_weather(rules: Res<GameRules>, mut weather: ResMut<Weather>) {
    let advanced = if rules.is_on(GameRule::AdvanceWeather) {
        Weather {
            clear_ticks: weather.clear_ticks.saturating_sub(1),
            ..*weather
        }
    } else {
        *weather
    };
    weather.set_if_neq(Weather {
        level: advanced.level.step_toward(advanced.target_level()),
        ..advanced
    });
}
