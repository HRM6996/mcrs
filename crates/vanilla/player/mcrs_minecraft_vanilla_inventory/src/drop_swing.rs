use bevy_ecs::message::MessageWriter;
use bevy_ecs::observer::On;
use bevy_ecs::system::Res;
use mcrs_minecraft_engine_item_commit::InventoryRequests;
use mcrs_minecraft_engine_item_commit::RequestResult;
use mcrs_minecraft_engine_item_request::RequestPurpose;
use mcrs_minecraft_engine_player_swing::{SwingPlayer, SwingSource};

pub(crate) fn swing_on_hand_drop(
    result: On<RequestResult>,
    requests: Option<Res<InventoryRequests>>,
    mut swings: MessageWriter<SwingPlayer>,
) {
    let from_inventory = requests.is_some_and(|requests| result.id.source == requests.source);
    if from_inventory
        && result.id.serial == RequestPurpose::HandDrop.serial()
        && result.outcome.is_ok()
    {
        swings.write(SwingPlayer::default_main(result.holder, SwingSource::Drop));
    }
}
