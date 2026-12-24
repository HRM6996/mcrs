use bevy::prelude::*;
use mcrs_minecraft_resource::ResourceLocation;

const NAMESPACE: &str = "minecraft";
const TEXTURE_FOLDER: &str = "textures/gui/";
const TEXTURE_SUFFIX: &str = ".png";

#[derive(Clone, Copy)]
pub enum StitchRequest {
    Sprite {
        region: &'static str,
    },
    Background {
        texture: ResourceLocation<'static>,
        region: &'static str,
    },
}

impl StitchRequest {
    pub fn sprite(location: ResourceLocation<'static>) -> Option<Self> {
        (location.namespace() == NAMESPACE).then(|| Self::Sprite {
            region: location.path(),
        })
    }

    pub fn background(texture: ResourceLocation<'static>) -> Option<Self> {
        let region = background_region(texture)?;
        Some(Self::Background { texture, region })
    }

    pub const fn region(self) -> &'static str {
        match self {
            Self::Sprite { region } | Self::Background { region, .. } => region,
        }
    }

    pub fn texture_path(self) -> String {
        match self {
            Self::Sprite { region } => {
                format!("{NAMESPACE}/{TEXTURE_FOLDER}sprites/{region}{TEXTURE_SUFFIX}")
            }
            Self::Background { texture, .. } => {
                format!("{}/{}", texture.namespace(), texture.path())
            }
        }
    }
}

pub fn background_region(texture: ResourceLocation<'static>) -> Option<&'static str> {
    if texture.namespace() != NAMESPACE {
        return None;
    }
    texture
        .path()
        .strip_prefix(TEXTURE_FOLDER)?
        .strip_suffix(TEXTURE_SUFFIX)
}

#[derive(Resource, Default)]
pub struct StitchRequests(Vec<StitchRequest>);

impl StitchRequests {
    pub fn iter(&self) -> impl Iterator<Item = StitchRequest> + '_ {
        self.0.iter().copied()
    }

    fn insert(&mut self, request: StitchRequest) {
        let region = request.region();
        if !self.0.iter().any(|known| known.region() == region) {
            self.0.push(request);
        }
    }
}

impl Extend<StitchRequest> for StitchRequests {
    fn extend<T: IntoIterator<Item = StitchRequest>>(&mut self, requests: T) {
        for request in requests {
            self.insert(request);
        }
    }
}

impl Extend<&'static str> for StitchRequests {
    fn extend<T: IntoIterator<Item = &'static str>>(&mut self, sprites: T) {
        for region in sprites {
            self.insert(StitchRequest::Sprite { region });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprite_request_outside_the_minecraft_namespace_is_refused() {
        for (namespace, region) in [("minecraft", Some("hud/heart/full")), ("mymod", None)] {
            let location = ResourceLocation::new(namespace, "hud/heart/full").unwrap();
            assert_eq!(
                StitchRequest::sprite(location).map(StitchRequest::region),
                region,
                "{namespace}"
            );
        }
    }
}
