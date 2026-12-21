use bevy_ecs::message::{Message, Messages};
use bevy_ecs::system::Res;

#[cfg_attr(mcrs_lint, mcrs::event_condition)]
pub fn messages_pending<M: Message>(messages: Res<Messages<M>>) -> bool {
    !messages.is_empty()
}
