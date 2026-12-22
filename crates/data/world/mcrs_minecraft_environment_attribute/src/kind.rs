#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttributeType {
    Boolean,
    TriState,
    Float,
    AngleDegrees,
    Integer,
    RgbColor,
    ArgbColor,
    MoonPhase,
    Activity,
    BedRule,
    Particle,
    BackgroundMusic,
    AmbientSounds,
    MobSpawnSettings,
    AmbientParticles,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: f32,
    pub max: f32,
}

impl Bounds {
    pub(crate) const UNIT: Bounds = Bounds { min: 0.0, max: 1.0 };
    pub(crate) const NON_NEGATIVE: Bounds = Bounds {
        min: 0.0,
        max: f32::INFINITY,
    };

    #[must_use]
    pub fn contains(self, value: f32) -> bool {
        self.min <= value && value <= self.max
    }

    #[must_use]
    pub fn clamp(self, value: f32) -> f32 {
        if value < self.min {
            self.min
        } else if value > self.max {
            self.max
        } else {
            value
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttributeInfo {
    pub kind: AttributeType,
    pub range: Option<Bounds>,
    pub syncable: bool,
    pub positional: bool,
    pub spatially_interpolated: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum Scope {
    ServerOnly,
    Global,
    Positional,
    Blended,
}

pub(crate) const fn row(kind: AttributeType, range: Option<Bounds>, scope: Scope) -> AttributeInfo {
    AttributeInfo {
        kind,
        range,
        syncable: !matches!(scope, Scope::ServerOnly),
        positional: !matches!(scope, Scope::Global),
        spatially_interpolated: matches!(scope, Scope::Blended),
    }
}
