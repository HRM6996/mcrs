use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_entity_attribute::AttributeInstances;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthState {
    pub health: f32,
    pub absorption: f32,
}

impl HealthState {
    #[must_use]
    pub const fn new(health: f32) -> Self {
        Self {
            health,
            absorption: 0.0,
        }
    }

    #[must_use]
    pub const fn has_health(&self) -> bool {
        self.health > 0.0
    }
}

#[must_use]
pub fn max_health(instances: &AttributeInstances) -> f32 {
    (instances.value(Attribute::MaxHealth).unwrap_or_default() as f32).max(0.0)
}
