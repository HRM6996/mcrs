use bevy_ecs::resource::Resource;
use mcrs_minecraft_datapack::KnownPack;
use mcrs_minecraft_resource::ResourceLocationBuf;

#[derive(Resource, Clone, Debug, Default)]
pub struct KnownPacks(pub Vec<KnownPack>);

#[derive(Resource, Clone, Debug, Default)]
pub struct EnabledFeatures(pub Vec<ResourceLocationBuf>);
