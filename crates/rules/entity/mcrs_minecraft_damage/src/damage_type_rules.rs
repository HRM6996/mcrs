use alloc::vec::Vec;

use mcrs_minecraft_game_rule_key::game_rule_keys::GameRule;

const SWITCHES: [(GameRule, DamageTags); 4] = [
    (GameRule::FallDamage, DamageTags::IS_FALL),
    (GameRule::FireDamage, DamageTags::IS_FIRE),
    (GameRule::DrowningDamage, DamageTags::IS_DROWNING),
    (GameRule::FreezeDamage, DamageTags::IS_FREEZING),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DamageTags(u16);

impl DamageTags {
    pub const BYPASSES_ARMOR: Self = Self(1 << 0);
    pub const BYPASSES_COOLDOWN: Self = Self(1 << 1);
    pub const BYPASSES_EFFECTS: Self = Self(1 << 2);
    pub const BYPASSES_RESISTANCE: Self = Self(1 << 3);
    pub const IS_FIRE: Self = Self(1 << 4);
    pub const IS_FALL: Self = Self(1 << 5);
    pub const NO_KNOCKBACK: Self = Self(1 << 6);
    pub const BYPASSES_INVULNERABILITY: Self = Self(1 << 7);
    pub const IS_DROWNING: Self = Self(1 << 8);
    pub const IS_FREEZING: Self = Self(1 << 9);

    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[must_use]
    pub(crate) const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub fn switched_off(is_on: impl Fn(GameRule) -> bool) -> Self {
        SWITCHES
            .into_iter()
            .filter(|&(rule, _)| !is_on(rule))
            .fold(Self::empty(), |tags, (_, tag)| tags.union(tag))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bevy", derive(bevy_ecs::resource::Resource))]
pub struct DamageTypeRules {
    rows: Vec<DamageTags>,
}

impl DamageTypeRules {
    #[must_use]
    pub fn new(rows: impl IntoIterator<Item = DamageTags>) -> Self {
        Self {
            rows: rows.into_iter().collect(),
        }
    }

    #[must_use]
    pub fn tags(&self, damage_type: u32) -> DamageTags {
        usize::try_from(damage_type)
            .ok()
            .and_then(|index| self.rows.get(index))
            .copied()
            .unwrap_or_default()
    }
}
