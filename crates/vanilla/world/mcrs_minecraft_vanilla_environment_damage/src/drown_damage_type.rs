use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use mcrs_minecraft_entity_data_key::{damage_type_keys::DROWN, registry_keys::DAMAGE_TYPE};
use mcrs_minecraft_registries::CurrentRegistries;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DrownDamageType(pub(crate) Option<u32>);

pub(crate) fn find_drown_damage_type(
    registries: Res<CurrentRegistries>,
    mut drown: ResMut<DrownDamageType>,
) {
    drown.set_if_neq(DrownDamageType(
        registries
            .id_of(DAMAGE_TYPE.location(), DROWN.location())
            .map(u32::from),
    ));
}
