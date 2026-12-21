use bitfield_struct::bitfield;
use mcrs_minecraft_wire::{Decode, Encode};

#[bitfield(u8)]
#[derive(PartialEq, Eq, Encode, Decode)]
pub struct KeptPlayerData {
    pub attribute_modifiers: bool,
    pub entity_data: bool,
    #[bits(6)]
    __: u8,
}
