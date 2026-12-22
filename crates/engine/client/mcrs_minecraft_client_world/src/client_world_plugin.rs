use bevy::prelude::*;
use mcrs_minecraft_client_connection::ClientNetworkSystems;

use crate::frame_target::{FrameTarget, FrameTargetSystems, aim_frame};
use crate::hotbar_sync::ApplySelectedSlot;
use crate::player_killed::{self, PlayerKilled};
use crate::request_respawn::{self, RequestRespawn};
use crate::send_chat::{SendChat, send_chat};
use crate::wheel_input::{WheelInput, WheelInputSet};
use mcrs_minecraft_client_session::LocalPlayer;

pub struct ClientWorldPlugin;

impl Plugin for ClientWorldPlugin {
    fn build(&self, app: &mut App) {
        app.register_required_components::<LocalPlayer, FrameTarget>()
            .init_resource::<WheelInput>()
            .add_message::<PlayerKilled>()
            .add_message::<RequestRespawn>()
            .add_message::<SendChat>()
            .configure_sets(
                RunFixedMainLoop,
                (
                    WheelInputSet::Read,
                    WheelInputSet::InterceptInterface,
                    WheelInputSet::InterceptWorld,
                    WheelInputSet::Apply,
                )
                    .chain()
                    .before(ApplySelectedSlot)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_observer(player_killed::on_player_combat_kill)
            .add_systems(PostUpdate, aim_frame.in_set(FrameTargetSystems))
            .add_systems(
                Update,
                request_respawn::send_respawn_requests
                    .run_if(on_message::<RequestRespawn>)
                    .after(ClientNetworkSystems::Receive)
                    .before(ClientNetworkSystems::Flush),
            )
            .add_systems(
                Update,
                send_chat
                    .run_if(on_message::<SendChat>)
                    .after(ClientNetworkSystems::Receive)
                    .before(ClientNetworkSystems::Flush),
            );
    }
}
