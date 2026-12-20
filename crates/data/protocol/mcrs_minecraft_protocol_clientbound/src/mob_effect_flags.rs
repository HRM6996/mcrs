use bitfield_struct::bitfield;
use mcrs_minecraft_protocol::Result;
use mcrs_minecraft_wire::{Decode, Encode};
use std::io::Write;

#[bitfield(u8)]
#[derive(PartialEq, Eq)]
pub struct MobEffectFlags {
    pub ambient: bool,
    pub visible: bool,
    pub icon: bool,
    pub blend: bool,
    #[bits(4)]
    __: u8,
}

impl Encode for MobEffectFlags {
    fn encode(&self, w: impl Write) -> Result<()> {
        self.into_bits().encode(w)
    }
}

impl Decode<'_> for MobEffectFlags {
    fn decode(r: &mut &[u8]) -> Result<Self> {
        u8::decode(r).map(Self::from_bits)
    }
}
