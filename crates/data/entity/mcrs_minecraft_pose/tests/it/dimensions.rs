use glam::DVec3;
use mcrs_minecraft_pose::Pose;

#[test]
fn the_eye_of_a_crouching_player_is_at_its_f32_eye_height() {
    assert_eq!(
        Pose::Crouching
            .player_dimensions()
            .eye(DVec3::new(1.0, 2.0, 3.0)),
        DVec3::new(1.0, 2.0 + f64::from(1.27_f32), 3.0)
    );
}
