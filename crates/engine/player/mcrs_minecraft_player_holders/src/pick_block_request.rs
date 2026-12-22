use bevy_ecs::entity::Entity;
use bevy_ecs::event::EntityEvent;
use mcrs_voxel::BlockPos;

#[derive(EntityEvent, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickBlockRequest {
    #[event_target]
    pub player: Entity,
    pub pos: BlockPos,
    pub include_data: bool,
}
