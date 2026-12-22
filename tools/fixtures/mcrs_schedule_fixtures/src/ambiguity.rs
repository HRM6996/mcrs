use bevy_ecs::schedule::{
    AmbiguousSystemConflictsWarning, ConflictingSystems, LogLevel, ScheduleBuildError,
    ScheduleBuildSettings, ScheduleBuildWarning, ScheduleGraph, ScheduleLabel, Schedules,
    SystemKey,
};
use bevy_ecs::system::System;
use bevy_ecs::world::World;

fn is_bevy_state_system(graph: &ScheduleGraph, key: SystemKey) -> bool {
    graph.systems.get(key).is_some_and(|system| {
        let name = system.name().to_string();
        let parts = name
            .strip_prefix("Pipe(")
            .and_then(|piped| piped.strip_suffix(')'))
            .map_or_else(|| vec![name.as_str()], |piped| piped.split(", ").collect());
        parts.iter().all(|part| part.starts_with("bevy_state::"))
    })
}

fn without_bevy_state_pairs(
    error: ScheduleBuildError,
    graph: &ScheduleGraph,
) -> Option<ScheduleBuildError> {
    let ScheduleBuildError::Elevated(ScheduleBuildWarning::Ambiguity(
        AmbiguousSystemConflictsWarning(ConflictingSystems(pairs)),
    )) = error
    else {
        return Some(error);
    };
    let ours: Vec<_> = pairs
        .into_iter()
        .filter(|(a, b, _)| !(is_bevy_state_system(graph, *a) && is_bevy_state_system(graph, *b)))
        .collect();
    (!ours.is_empty()).then_some(ScheduleBuildError::Elevated(
        ScheduleBuildWarning::Ambiguity(AmbiguousSystemConflictsWarning(ConflictingSystems(ours))),
    ))
}

pub fn ambiguous_schedule(
    app: &str,
    world: &mut World,
    label: impl ScheduleLabel,
) -> Option<String> {
    let label = label.intern();
    world
        .try_schedule_scope(label, |world, schedule| {
            if !schedule.is_changed() && schedule.systems_len() > 0 {
                return Some(format!(
                    "{app} {label:?}: built before its ambiguity check, so it is not checked"
                ));
            }
            let settings = schedule.get_build_settings();
            schedule.set_build_settings(ScheduleBuildSettings {
                ambiguity_detection: LogLevel::Error,
                ..settings.clone()
            });
            let error = schedule.initialize(world).err();
            let report = error
                .and_then(|error| without_bevy_state_pairs(error, schedule.graph()))
                .map(|error| {
                    format!(
                        "{app} {label:?}: {}",
                        error.to_string(schedule.graph(), world)
                    )
                });
            schedule.set_build_settings(settings);
            schedule.initialize(world).ok();
            report
        })
        .unwrap_or_else(|error| Some(format!("{app} {label:?}: {error}")))
}

pub fn ambiguous_schedules(app: &str, world: &mut World) -> Vec<String> {
    let labels: Vec<_> = world
        .resource::<Schedules>()
        .iter()
        .map(|(_, schedule)| schedule.label())
        .collect();
    labels
        .into_iter()
        .filter_map(|label| ambiguous_schedule(app, world, label))
        .collect()
}
