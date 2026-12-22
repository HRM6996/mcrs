use core::ops::Range;

use bevy_ecs::entity::Entity;
use bevy_ecs::message::Message;
use mcrs_minecraft_container_click::Click;
use mcrs_minecraft_item::inventory::slots;
use mcrs_minecraft_item_stack::ItemStack;

#[derive(Message, Clone, Debug)]
pub struct MenuInput {
    pub viewer: Entity,
    pub action: MenuAction,
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum MenuAction {
    Click(Click),
    Creative(CreativeClick),
    Close,
}

#[derive(Clone, Debug)]
pub struct CreativeClick {
    pub area: CreativeArea,
    pub click: Click,
}

#[derive(Clone, Debug)]
pub enum CreativeArea {
    Grid(Option<ItemStack>),
    Hotbar,
    Inventory,
    Destroy,
}

impl CreativeArea {
    #[must_use]
    pub fn shown_entries(&self) -> Option<Range<u16>> {
        match self {
            Self::Hotbar => Some(slots::HOTBAR),
            Self::Grid(_) | Self::Inventory | Self::Destroy => None,
        }
    }
}
