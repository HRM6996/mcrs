use bevy::camera::CameraUpdateSystems;
use bevy::ecs::schedule::{LogLevel, ScheduleBuildSettings};
use bevy::math::DVec3;
use bevy::prelude::*;
use mcrs_minecraft_client_camera::{CameraPlugin, CameraSet, FovOptions, PlayerCamera};
use mcrs_minecraft_client_player::player_at;
use mcrs_minecraft_render_frame::CameraOrigin;

#[derive(Resource, Default, Clone, Copy)]
struct PoseOverride(Option<(DVec3, Quat, f32)>);

#[derive(Resource, Default)]
struct SeenFov(Option<f32>);

fn override_camera_pose(
    pose: Res<PoseOverride>,
    camera: Single<(&mut Transform, &mut Projection), With<PlayerCamera>>,
    mut origin: ResMut<CameraOrigin>,
) {
    let Some((position, rotation, fov)) = pose.0 else {
        return;
    };
    let (mut transform, mut projection) = camera.into_inner();
    *transform = Transform {
        translation: position.as_vec3(),
        rotation,
        ..Transform::IDENTITY
    };
    *origin = CameraOrigin::of(position);
    if let Projection::Perspective(perspective) = projection.as_mut() {
        perspective.fov = fov;
    }
}

fn record_seen_fov(projection: Single<&Projection, With<PlayerCamera>>, mut seen: ResMut<SeenFov>) {
    seen.0 = match projection.into_inner() {
        Projection::Perspective(perspective) => Some(perspective.fov),
        _ => None,
    };
}

fn post_update_ambiguity(world: &mut World) -> Option<String> {
    match world.try_schedule_scope(PostUpdate, |world, schedule| {
        if !schedule.is_changed() && schedule.systems_len() > 0 {
            return Some("PostUpdate was built before its ambiguity check".to_owned());
        }
        let settings = schedule.get_build_settings();
        schedule.set_build_settings(ScheduleBuildSettings {
            ambiguity_detection: LogLevel::Error,
            ..settings.clone()
        });
        let error = schedule
            .initialize(world)
            .err()
            .map(|err| err.to_string(schedule.graph(), world));
        schedule.set_build_settings(settings);
        let _ = schedule.initialize(world);
        error
    }) {
        Ok(report) => report,
        Err(err) => Some(format!("PostUpdate missing: {err:?}")),
    }
}

fn camera_state(app: &mut App) -> Option<(GlobalTransform, CameraOrigin, f32)> {
    let mut query = app
        .world_mut()
        .query_filtered::<(&GlobalTransform, &Projection), With<PlayerCamera>>();
    let (global, projection) = query.single(app.world()).ok()?;
    let Projection::Perspective(perspective) = projection else {
        return None;
    };
    Some((
        *global,
        *app.world().resource::<CameraOrigin>(),
        perspective.fov,
    ))
}

fn assert_camera_pose(app: &mut App, position: DVec3, rotation: Quat, fov: f32) {
    let state = camera_state(app);
    assert!(state.is_some(), "player camera has perspective projection");
    if let Some((global, origin, actual_fov)) = state {
        assert!(
            global.translation().distance(position.as_vec3()) < 1e-4,
            "translation {:?} != {:?}",
            global.translation(),
            position.as_vec3()
        );
        assert!(
            global.rotation().angle_between(rotation) < 1e-4,
            "rotation {:?} != {rotation:?}",
            global.rotation()
        );
        assert_eq!(origin, CameraOrigin::of(position));
        assert!((actual_fov - fov).abs() < 1e-6, "fov {actual_fov} != {fov}");
    }
    assert_eq!(app.world().resource::<SeenFov>().0, Some(fov));
}

#[test]
fn camera_override_runs_after_place_and_before_propagation() {
    let player_pos = DVec3::new(12.5, 64.0, -7.25);
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<CameraOrigin>()
        .init_resource::<PoseOverride>()
        .init_resource::<SeenFov>()
        .add_plugins((TransformPlugin, CameraPlugin))
        .add_systems(
            PostUpdate,
            (
                override_camera_pose.in_set(CameraSet::Override),
                record_seen_fov.in_set(CameraUpdateSystems),
            ),
        );
    app.world_mut().spawn(player_at(player_pos, 0.0, 0.0));

    let ambiguity = post_update_ambiguity(app.world_mut());
    assert!(ambiguity.is_none(), "{ambiguity:?}");

    let pose1 = (
        DVec3::new(100.25, 80.5, -40.75),
        Quat::from_euler(EulerRot::YXZ, 0.7, -0.3, 0.1),
        52.0_f32.to_radians(),
    );
    app.insert_resource(PoseOverride(Some(pose1)));
    app.update();
    assert_camera_pose(&mut app, pose1.0, pose1.1, pose1.2);

    let pose2 = (
        DVec3::new(200.5, 95.25, 18.0),
        Quat::from_euler(EulerRot::YXZ, -1.2, 0.4, -0.2),
        90.0_f32.to_radians(),
    );
    app.insert_resource(PoseOverride(Some(pose2)));
    app.update();
    assert_camera_pose(&mut app, pose2.0, pose2.1, pose2.2);

    app.insert_resource(PoseOverride(None));
    app.update();
    let restored = camera_state(&mut app);
    assert!(
        restored.is_some(),
        "player camera has perspective projection"
    );
    if let Some((global, origin, fov)) = restored {
        let translation = global.translation();
        assert!(translation.distance(pose2.0.as_vec3()) > 1.0);
        assert!((translation.x - player_pos.x as f32).abs() < 1e-4);
        assert!((translation.z - player_pos.z as f32).abs() < 1e-4);
        assert!(translation.y > player_pos.y as f32);
        let placed_origin = CameraOrigin::of(DVec3::new(
            f64::from(translation.x),
            f64::from(translation.y),
            f64::from(translation.z),
        ));
        assert_ne!(origin, CameraOrigin::of(pose2.0));
        assert_eq!(origin.section, placed_origin.section);
        assert!(origin.offset.distance(placed_origin.offset) < 1e-5);
        assert!((fov - f32::from(FovOptions::default().fov).to_radians()).abs() < 1e-6);
        assert_eq!(app.world().resource::<SeenFov>().0, Some(fov));
    }
}
