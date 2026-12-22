use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_entity_type_key::entity_type_tag_keys;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_resource::TagKey;

#[must_use]
pub fn immune(registries: &Registries, entity_type: EntityType, kind: MobEffect) -> bool {
    immunity_tag(kind).is_some_and(|tag| registries.is_tagged(entity_type.location(), tag))
}

fn immunity_tag(kind: MobEffect) -> Option<TagKey<'static, EntityType>> {
    match kind {
        MobEffect::Poison => Some(entity_type_tag_keys::IMMUNE_TO_POISON),
        MobEffect::Wither => Some(entity_type_tag_keys::IMMUNE_TO_WITHER),
        MobEffect::Regeneration => Some(entity_type_tag_keys::IMMUNE_TO_REGENERATION),
        MobEffect::Weakness => Some(entity_type_tag_keys::IMMUNE_TO_WEAKNESS),
        MobEffect::Freezing => Some(entity_type_tag_keys::IMMUNE_TO_FREEZING),
        MobEffect::Infested => Some(entity_type_tag_keys::IMMUNE_TO_INFESTED),
        MobEffect::Oozing => Some(entity_type_tag_keys::IMMUNE_TO_OOZING),
        _ => None,
    }
}
