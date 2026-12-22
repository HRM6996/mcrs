use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;

#[must_use]
pub const fn is_ageable(entity_type: EntityType) -> bool {
    matches!(
        entity_type,
        EntityType::Armadillo
            | EntityType::Axolotl
            | EntityType::Bee
            | EntityType::Camel
            | EntityType::CamelHusk
            | EntityType::Cat
            | EntityType::Chicken
            | EntityType::Cow
            | EntityType::Dolphin
            | EntityType::Donkey
            | EntityType::Fox
            | EntityType::Frog
            | EntityType::GlowSquid
            | EntityType::Goat
            | EntityType::HappyGhast
            | EntityType::Hoglin
            | EntityType::Horse
            | EntityType::Llama
            | EntityType::Mooshroom
            | EntityType::Mule
            | EntityType::Nautilus
            | EntityType::Ocelot
            | EntityType::Panda
            | EntityType::Parrot
            | EntityType::Pig
            | EntityType::PolarBear
            | EntityType::Rabbit
            | EntityType::Sheep
            | EntityType::SkeletonHorse
            | EntityType::Sniffer
            | EntityType::Squid
            | EntityType::Strider
            | EntityType::TraderLlama
            | EntityType::Turtle
            | EntityType::Villager
            | EntityType::WanderingTrader
            | EntityType::Wolf
            | EntityType::ZombieHorse
            | EntityType::ZombieNautilus
    )
}
