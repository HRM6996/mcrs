use bevy_ecs::prelude::*;
use mcrs_command_graph::{ArgumentHandle, BuildError, NodeId};
use mcrs_minecraft_command::{CommandLevel, PermissionCheck};
use mcrs_minecraft_command_argument::TimeArgument;
use mcrs_minecraft_command_context::CommandResult;
use mcrs_minecraft_command_effects::{
    Call, CommandOutput, CommandRegistrar, EffectQueue, Feedback, Worlds,
};
use mcrs_minecraft_engine_shared::ServerEdit;
use mcrs_minecraft_text::Text;
use mcrs_minecraft_vanilla_command_set::{VanillaCommands, VanillaContext};

use crate::weather_cycle::{
    CLEAR_MAX_TICKS, CLEAR_MIN_TICKS, RAIN_MAX_TICKS, RAIN_MIN_TICKS, THUNDER_MAX_TICKS,
    THUNDER_MIN_TICKS, WeatherCycle, WeatherPhase,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherCommandEffect {
    pub phase: WeatherPhase,
    pub duration_ticks: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct WeatherCommand {
    clear_duration: ArgumentHandle<TimeArgument>,
    rain_duration: ArgumentHandle<TimeArgument>,
    thunder_duration: ArgumentHandle<TimeArgument>,
}

pub(crate) fn build(
    registrar: &mut CommandRegistrar<'_, VanillaCommands, WeatherPhase>,
) -> Result<WeatherCommand, BuildError> {
    let weather = registrar
        .literal(NodeId::ROOT, "weather")
        .requires(PermissionCheck::Require(CommandLevel::Gamemasters))
        .id()?;

    let duration_arg = TimeArgument {
        min: 1,
        max: i32::MAX,
    };

    let clear = registrar
        .literal(weather, "clear")
        .runs(WeatherPhase::Clear)
        .in_any_world()
        .id()?;
    let clear_duration = registrar
        .arg(clear, "duration", duration_arg)
        .runs(WeatherPhase::Clear)
        .in_any_world()
        .id()?;

    let rain = registrar
        .literal(weather, "rain")
        .runs(WeatherPhase::Rain)
        .in_any_world()
        .id()?;
    let rain_duration = registrar
        .arg(rain, "duration", duration_arg)
        .runs(WeatherPhase::Rain)
        .in_any_world()
        .id()?;

    let thunder = registrar
        .literal(weather, "thunder")
        .runs(WeatherPhase::Thunder)
        .in_any_world()
        .id()?;
    let thunder_duration = registrar
        .arg(thunder, "duration", duration_arg)
        .runs(WeatherPhase::Thunder)
        .in_any_world()
        .id()?;

    Ok(WeatherCommand {
        clear_duration,
        rain_duration,
        thunder_duration,
    })
}

pub(crate) fn run(
    In(call): In<Call<WeatherPhase, WeatherCommand>>,
    context: VanillaContext,
    mut output: CommandOutput,
    mut effects: ResMut<EffectQueue<WeatherCommandEffect>>,
) -> CommandResult {
    let handle = match call.branch {
        WeatherPhase::Clear => call.command.clear_duration,
        WeatherPhase::Rain => call.command.rain_duration,
        WeatherPhase::Thunder => call.command.thunder_duration,
    };
    let duration = context.opt(&call.invocation, handle)?;
    let duration_ticks = match duration {
        Some(ticks) => u32::try_from(ticks).unwrap_or(1),
        None => match call.branch {
            WeatherPhase::Clear => rand::random_range(CLEAR_MIN_TICKS..=CLEAR_MAX_TICKS),
            WeatherPhase::Rain => rand::random_range(RAIN_MIN_TICKS..=RAIN_MAX_TICKS),
            WeatherPhase::Thunder => rand::random_range(THUNDER_MIN_TICKS..=THUNDER_MAX_TICKS),
        },
    };
    output.effect(
        &mut effects,
        WeatherCommandEffect {
            phase: call.branch,
            duration_ticks,
        },
    );
    let key = match call.branch {
        WeatherPhase::Clear => "commands.weather.set.clear",
        WeatherPhase::Rain => "commands.weather.set.rain",
        WeatherPhase::Thunder => "commands.weather.set.thunder",
    };
    output.success(
        &call.invocation,
        Text::translate(key, vec![]),
        Feedback::SourceAndOperators,
    );
    Ok(duration.unwrap_or(-1))
}

pub(crate) fn apply_weather_edit(worlds: &mut Worlds<'_>, edit: WeatherCommandEffect) {
    if let Some(mut cycle) = worlds.world_mut().get_resource_mut::<WeatherCycle>() {
        match edit.phase {
            WeatherPhase::Clear => cycle.set_clear(edit.duration_ticks),
            WeatherPhase::Rain => cycle.set_rain(edit.duration_ticks),
            WeatherPhase::Thunder => cycle.set_thunder(edit.duration_ticks),
        }
    }
    if edit.phase == WeatherPhase::Clear {
        worlds.edit_server(ServerEdit::ClearWeather {
            ticks: edit.duration_ticks,
        });
    }
}
