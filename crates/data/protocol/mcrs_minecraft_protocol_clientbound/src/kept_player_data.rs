use std::io::Write;

use mcrs_minecraft_protocol::{Decode, Encode, Result};

const ATTRIBUTE_MODIFIERS: u8 = 0x01;
const ENTITY_DATA: u8 = 0x02;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeptPlayerData {
    #[default]
    Nothing,
    AttributeModifiers,
    EntityData,
    AttributesAndEntityData,
}

impl KeptPlayerData {
    #[must_use]
    pub const fn keeps_attribute_modifiers(self) -> bool {
        self.bits() & ATTRIBUTE_MODIFIERS != 0
    }

    #[must_use]
    pub const fn keeps_entity_data(self) -> bool {
        self.bits() & ENTITY_DATA != 0
    }

    const fn bits(self) -> u8 {
        match self {
            Self::Nothing => 0x00,
            Self::AttributeModifiers => ATTRIBUTE_MODIFIERS,
            Self::EntityData => ENTITY_DATA,
            Self::AttributesAndEntityData => ATTRIBUTE_MODIFIERS | ENTITY_DATA,
        }
    }
}

impl Encode for KeptPlayerData {
    fn encode(&self, w: impl Write) -> Result<()> {
        self.bits().encode(w)
    }
}

impl Decode<'_> for KeptPlayerData {
    fn decode(r: &mut &[u8]) -> Result<Self> {
        Ok(match u8::decode(r)? & (ATTRIBUTE_MODIFIERS | ENTITY_DATA) {
            0x00 => Self::Nothing,
            0x01 => Self::AttributeModifiers,
            0x02 => Self::EntityData,
            _ => Self::AttributesAndEntityData,
        })
    }
}
