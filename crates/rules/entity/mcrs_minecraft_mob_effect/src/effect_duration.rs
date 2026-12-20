#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectDuration {
    Ticks(u32),
    Infinite,
}

impl EffectDuration {
    #[must_use]
    pub fn from_raw(raw: i32) -> Self {
        match raw {
            -1 => Self::Infinite,
            ..0 => Self::Ticks(0),
            ticks => Self::Ticks(ticks.unsigned_abs()),
        }
    }

    #[must_use]
    pub fn to_raw(self) -> i32 {
        match self {
            Self::Ticks(ticks) => i32::try_from(ticks).unwrap_or(i32::MAX),
            Self::Infinite => -1,
        }
    }

    pub(crate) fn count_down(&mut self) {
        if let Self::Ticks(ticks) = self {
            *ticks = ticks.saturating_sub(1);
        }
    }

    pub(crate) const fn is_shorter_than(self, other: Self) -> bool {
        match (self, other) {
            (Self::Ticks(left), Self::Ticks(right)) => left < right,
            (Self::Ticks(_), Self::Infinite) => true,
            (Self::Infinite, _) => false,
        }
    }
}
