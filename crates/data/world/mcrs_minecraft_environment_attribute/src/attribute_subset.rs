use mcrs_minecraft_environment_key::environment_attribute_keys::EnvironmentAttribute;

macro_rules! subset {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $($variant,)+
        }

        impl $name {
            pub const COUNT: usize = [$($name::$variant,)+].len();
            pub const ALL: [$name; $name::COUNT] = [$($name::$variant,)+];

            #[must_use]
            pub const fn index(self) -> usize {
                self as usize
            }

            #[must_use]
            pub fn select<T>(self, table: &[T; $name::COUNT]) -> &T {
                match self {
                    $($name::$variant => {
                        const INDEX: usize = $name::$variant as usize;
                        &table[INDEX]
                    })+
                }
            }

            #[must_use]
            pub fn select_mut<T>(self, table: &mut [T; $name::COUNT]) -> &mut T {
                match self {
                    $($name::$variant => {
                        const INDEX: usize = $name::$variant as usize;
                        &mut table[INDEX]
                    })+
                }
            }
        }

        impl From<$name> for EnvironmentAttribute {
            fn from(attribute: $name) -> Self {
                match attribute {
                    $($name::$variant => EnvironmentAttribute::$variant,)+
                }
            }
        }
    };
}

macro_rules! partition {
    (plain { $($plain:ident),+ $(,)? } heap { $($heap:ident),+ $(,)? }) => {
        subset!(PlainAttribute { $($plain),+ });
        subset!(HeapAttribute { $($heap),+ });

        impl TryFrom<EnvironmentAttribute> for PlainAttribute {
            type Error = HeapAttribute;

            fn try_from(attribute: EnvironmentAttribute) -> Result<Self, HeapAttribute> {
                match attribute {
                    $(EnvironmentAttribute::$plain => Ok(PlainAttribute::$plain),)+
                    $(EnvironmentAttribute::$heap => Err(HeapAttribute::$heap),)+
                }
            }
        }
    };
}

partition! {
    plain {
        VisualFogColor,
        VisualFogStartDistance,
        VisualFogEndDistance,
        VisualSkyFogEndDistance,
        VisualCloudFogEndDistance,
        VisualWaterFogColor,
        VisualWaterFogStartDistance,
        VisualWaterFogEndDistance,
        VisualSkyColor,
        VisualSunriseSunsetColor,
        VisualCloudColor,
        VisualCloudHeight,
        VisualSunAngle,
        VisualMoonAngle,
        VisualStarAngle,
        VisualMoonPhase,
        VisualStarBrightness,
        VisualHasSkyOccluder,
        VisualBlockLightTint,
        VisualSkyLightColor,
        VisualSkyLightFactor,
        VisualNightVisionColor,
        VisualAmbientLightColor,
        AudioMusicVolume,
        AudioFireflyBushSounds,
        GameplaySkyLightLevel,
        GameplayCanStartRaid,
        GameplayWaterEvaporates,
        GameplayRespawnAnchorWorks,
        GameplayNetherPortalSpawnsPiglin,
        GameplayFastLava,
        GameplayIncreasedFireBurnout,
        GameplayEyeblossomOpen,
        GameplayTurtleEggHatchChance,
        GameplayPiglinsZombify,
        GameplaySnowGolemMelts,
        GameplayCreakingActive,
        GameplaySurfaceSlimeSpawnChance,
        GameplayCatWakingUpGiftChance,
        GameplayBeesStayInHive,
        GameplayMonstersBurn,
        GameplayCanPillagerPatrolSpawn,
        GameplayCreatureWorldGenSpawnProbability,
        GameplayVillagerActivity,
        GameplayBabyVillagerActivity,
    }
    heap {
        VisualDefaultDripstoneParticle,
        VisualAmbientParticles,
        AudioBackgroundMusic,
        AudioAmbientSounds,
        GameplayBedRule,
        GameplayStrawBedRule,
        GameplayNaturalMobSpawns,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute_value::{AttributeValue, default_value};

    #[test]
    fn the_plain_attributes_are_those_with_a_plain_default() {
        for attribute in EnvironmentAttribute::ALL {
            assert_eq!(
                matches!(default_value(*attribute), AttributeValue::Plain(_)),
                PlainAttribute::try_from(*attribute).is_ok(),
                "{attribute:?}"
            );
        }
    }
}
