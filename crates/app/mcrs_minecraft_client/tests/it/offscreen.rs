use std::time::Duration;

use bevy::app::{AppExit, RunMode, ScheduleRunnerPlugin};
use bevy::prelude::*;
use mcrs_minecraft_client::config::Knobs;
use mcrs_minecraft_client_capture::{OFFSCREEN_FRAME, OffscreenPlugin};

#[test]
fn offscreen_frame_parses_positive_rates_and_falls_back_on_invalid_values() {
    let cases = [
        (None, OFFSCREEN_FRAME),
        (
            Some("30"),
            Duration::try_from_secs_f64(1.0 / 30.0).expect("30 fps converts to a duration"),
        ),
        (
            Some(" 30 "),
            Duration::try_from_secs_f64(1.0 / 30.0).expect("30 fps converts to a duration"),
        ),
        (
            Some("144"),
            Duration::try_from_secs_f64(1.0 / 144.0).expect("144 fps converts to a duration"),
        ),
        (Some("0.5"), Duration::from_secs(2)),
        (Some("0"), OFFSCREEN_FRAME),
        (Some("-10"), OFFSCREEN_FRAME),
        (Some("NaN"), OFFSCREEN_FRAME),
        (Some("inf"), OFFSCREEN_FRAME),
        (Some("fast"), OFFSCREEN_FRAME),
        (Some("1e-308"), OFFSCREEN_FRAME),
        (Some("1e308"), OFFSCREEN_FRAME),
    ];

    for (value, expected) in cases {
        let values = value
            .into_iter()
            .map(|spec| ("OFFSCREEN_FPS".to_owned(), spec.to_owned()));
        let knobs = Knobs::new(values, false, None);
        assert_eq!(knobs.offscreen_frame(), expected, "{value:?}");
    }
}

#[test]
fn offscreen_plugin_default_installs_the_default_frame_loop() {
    let mut app = App::new();
    app.add_plugins(OffscreenPlugin::default());

    let runners = app.get_added_plugins::<ScheduleRunnerPlugin>();
    assert_eq!(runners.len(), 1);
    assert!(matches!(
        runners[0].run_mode,
        RunMode::Loop {
            wait: Some(period)
        } if period == OFFSCREEN_FRAME
    ));
}

#[test]
fn offscreen_plugin_runs_with_a_custom_frame_period() {
    let custom = Duration::from_millis(25);
    let mut app = App::new();
    app.init_resource::<Assets<Image>>()
        .add_plugins(OffscreenPlugin {
            frame_period: custom,
        })
        .add_systems(Update, |mut exit: MessageWriter<AppExit>| {
            exit.write(AppExit::Success);
        });

    let runners = app.get_added_plugins::<ScheduleRunnerPlugin>();
    assert_eq!(runners.len(), 1);
    assert!(matches!(
        runners[0].run_mode,
        RunMode::Loop {
            wait: Some(period)
        } if period == custom
    ));

    assert_eq!(app.run(), AppExit::Success);
}
