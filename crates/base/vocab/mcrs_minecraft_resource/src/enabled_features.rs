use alloc::{boxed::Box, vec::Vec};

use serde::{Deserialize, Deserializer, Serialize};

use crate::{ResourceLocation, ResourceLocationBuf, rl};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct EnabledFeatures(Box<[ResourceLocationBuf]>);

impl EnabledFeatures {
    pub const VANILLA: ResourceLocation<'static> = rl!("minecraft:vanilla");

    pub fn flags(&self) -> impl ExactSizeIterator<Item = ResourceLocation<'_>> {
        self.0.iter().map(ResourceLocationBuf::as_location)
    }

    pub fn allows<'r>(&self, required: impl IntoIterator<Item = ResourceLocation<'r>>) -> bool {
        required
            .into_iter()
            .all(|flag| self.0.iter().any(|enabled| *enabled == flag))
    }
}

impl Default for EnabledFeatures {
    fn default() -> Self {
        Self(Box::from([Self::VANILLA.to_buf()]))
    }
}

impl From<Vec<ResourceLocationBuf>> for EnabledFeatures {
    fn from(mut flags: Vec<ResourceLocationBuf>) -> Self {
        flags.sort_unstable();
        flags.dedup();
        Self(flags.into_boxed_slice())
    }
}

impl<'de> Deserialize<'de> for EnabledFeatures {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::deserialize(deserializer).map(Self::from)
    }
}
