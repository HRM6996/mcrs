use bevy::prelude::*;
use glam::{DVec3, Vec3};
use mcrs_minecraft_client_entity_view::{
    LocalPlayerBodyPlugin, ViewmodelSyncPlugin, posed_hand_item_transform,
};
use mcrs_minecraft_client_local_player::SwingTrigger;
use mcrs_minecraft_client_options::ClientOptions;
use mcrs_minecraft_client_player::{LocalPlayerBody, player_at};
use mcrs_minecraft_engine_entity_visual::{CameraMode, host_living_entity};
use mcrs_minecraft_entity_animation::{
    EntityAnimation, EntityQuery, Pose, PoseBinding, QuerySource,
};
use mcrs_minecraft_entity_library::EntityPack;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_view::EntityViews;
use mcrs_minecraft_entity_visual::{Living, Placement, SyncedData};
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_gui_hud::HudVisibility;
use mcrs_minecraft_protocol::uuid::Uuid;
use mcrs_minecraft_protocol_field::Hand;
use mcrs_minecraft_render_viewmodel::{HandSide, HeldItemRender, ViewmodelState, WorldHeldItems};
use mcrs_molang::Value;
use mcrs_molang_vm::ScalarVm;

struct SwingInputs {
    attack_time: f32,
    swing_offhand: bool,
}

impl QuerySource for SwingInputs {
    fn query(&self, query: EntityQuery) -> Option<Value> {
        match query {
            EntityQuery::AttackTime => Some(Value::Number(self.attack_time)),
            EntityQuery::SwingOffhand => {
                Some(Value::Number(if self.swing_offhand { 1.0 } else { 0.0 }))
            }
            EntityQuery::IsAlive | EntityQuery::ModelScale => Some(Value::Number(1.0)),
            _ => Some(Value::Number(0.0)),
        }
    }
}

#[test]
fn third_person_held_item_transform_tracks_posed_arm_bone() {
    let pack = EntityPack::repository();
    let player = pack
        .entities
        .iter()
        .find(|entity| entity.rig.identifier == "minecraft:player")
        .unwrap();
    let geometry = player.geometries[0].as_ref().unwrap();
    let binding = PoseBinding::new(&player.rig, geometry);

    let eval_hand = |attack_time: f32, swing_offhand: bool, side: HandSide| {
        let mut animation = EntityAnimation::new(&player.rig);
        let mut vm = ScalarVm::new();
        animation.update(
            &player.rig,
            &mut vm,
            1.0,
            &SwingInputs {
                attack_time,
                swing_offhand,
            },
        );
        let mut pose = Pose::new(&player.rig);
        animation.pose(&player.rig, &mut vm, &binding, &mut pose);
        posed_hand_item_transform(
            geometry,
            &binding,
            &pose,
            side,
            DVec3::new(10.25, 64.0, -3.5),
            0.0,
            1.0,
        )
        .unwrap()
    };

    let (rest_block, rest_right) = eval_hand(0.0, false, HandSide::Right);
    let (swing_block, swing_right) = eval_hand(0.35, false, HandSide::Right);
    assert_eq!(rest_block, [10, 64, -4]);
    assert_eq!(swing_block, rest_block);

    let rest_origin = rest_right.transform_point3(Vec3::ZERO);
    let swing_origin = swing_right.transform_point3(Vec3::ZERO);
    assert!(
        (swing_origin - rest_origin).length() > 0.25,
        "swinging right arm should translate right hand item: rest={rest_origin}, swing={swing_origin}"
    );
    assert!(
        swing_origin.y > rest_origin.y + 0.1,
        "swinging arm should lift hand upward: rest={rest_origin}, swing={swing_origin}"
    );

    let rest_tip = rest_right.transform_vector3(Vec3::Y);
    let swing_tip = swing_right.transform_vector3(Vec3::Y);
    assert!(
        rest_tip.dot(swing_tip) < 0.7,
        "swinging arm should rotate held item orientation: rest={rest_tip}, swing={swing_tip}"
    );

    let (_, rest_left) = eval_hand(0.0, false, HandSide::Left);
    let (_, swing_left_main) = eval_hand(0.35, false, HandSide::Left);
    assert!(
        (rest_left.transform_point3(Vec3::ZERO) - swing_left_main.transform_point3(Vec3::ZERO))
            .length()
            < 1e-3,
        "left hand should stay still during main-hand swing"
    );

    let (_, swing_left_off) = eval_hand(0.35, true, HandSide::Left);
    assert!(
        (rest_left.transform_point3(Vec3::ZERO) - swing_left_off.transform_point3(Vec3::ZERO))
            .length()
            > 0.25,
        "offhand swing should move left hand item"
    );
}

#[test]
fn viewmodel_sync_gates_visibility_and_drives_swing_and_bobbing() {
    let mut app = App::new();
    app.init_resource::<Time<Fixed>>()
        .init_resource::<CameraMode>()
        .init_resource::<HudVisibility>()
        .init_resource::<ClientOptions>()
        .init_resource::<ViewmodelState>()
        .init_resource::<WorldHeldItems>()
        .add_plugins((LocalPlayerBodyPlugin, ViewmodelSyncPlugin));

    let player = app
        .world_mut()
        .spawn((
            player_at(DVec3::new(0.0, 64.0, 0.0), 0.0, 0.0),
            SyncedData::default(),
            PlayerGameMode(GameMode::Survival),
        ))
        .id();
    let body = app
        .world_mut()
        .spawn((
            host_living_entity(EntityType::Player, Uuid::default(), Placement::default()).unwrap(),
            LocalPlayerBody,
            EntityViews(0),
        ))
        .id();

    app.update();
    let state = app.world().resource::<ViewmodelState>();
    assert!(state.visible);
    assert_eq!(state.main_hand.render, HeldItemRender::BareArm);
    assert_eq!(state.off_hand.render, HeldItemRender::Empty);

    *app.world_mut().resource_mut::<HudVisibility>() = HudVisibility::Hidden;
    app.update();
    assert!(!app.world().resource::<ViewmodelState>().visible);

    *app.world_mut().resource_mut::<HudVisibility>() = HudVisibility::Shown;
    *app.world_mut().resource_mut::<CameraMode>() = CameraMode::ThirdPersonBack;
    app.update();
    assert!(!app.world().resource::<ViewmodelState>().visible);

    *app.world_mut().resource_mut::<CameraMode>() = CameraMode::FirstPerson;
    app.world_mut()
        .entity_mut(player)
        .insert(PlayerGameMode(GameMode::Spectator));
    app.update();
    assert!(!app.world().resource::<ViewmodelState>().visible);

    app.world_mut()
        .entity_mut(player)
        .insert(PlayerGameMode(GameMode::Survival));
    app.world_mut()
        .write_message(SwingTrigger { hand: Hand::Main });
    app.world_mut().run_schedule(FixedUpdate);
    app.world_mut().run_schedule(FixedUpdate);
    app.update();

    let state = app.world().resource::<ViewmodelState>();
    assert!(state.visible);
    assert!(
        state.animation.main_swing_progress > 0.0,
        "swing trigger should advance viewmodel swing progress"
    );
    let body_living = app.world().get::<Living>(body).unwrap();
    assert!(
        body_living.swinging,
        "swing trigger should also start third-person swing on LocalPlayerBody"
    );

    for _ in 0..6 {
        app.world_mut().run_schedule(FixedUpdate);
    }
    app.update();
    assert_eq!(
        app.world()
            .resource::<ViewmodelState>()
            .animation
            .main_swing_progress,
        0.0
    );

    app.world_mut().resource_mut::<ClientOptions>().view_bobbing = false;
    app.update();
    assert!(
        !app.world()
            .resource::<ViewmodelState>()
            .animation
            .view_bobbing
    );
    assert_eq!(
        app.world()
            .resource::<ViewmodelState>()
            .animation
            .bob_strength,
        0.0
    );
}
