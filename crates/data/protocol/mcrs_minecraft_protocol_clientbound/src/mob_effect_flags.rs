use bitfield_struct::bitfield;
use mcrs_minecraft_wire::{Decode, Encode};

#[bitfield(u8)]
#[derive(PartialEq, Eq, Encode, Decode)]
pub struct MobEffectFlags {
    pub ambient: bool,
    pub visible: bool,
    pub icon: bool,
    pub blend: bool,
    #[bits(4)]
    __: u8,
}
