use core::ops::{Add, Div, Mul, Sub};

pub trait Float:
    Copy
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
{
    const ZERO: Self;
    const ONE: Self;
}

impl Float for f32 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
}

impl Float for f64 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;
}

#[inline]
#[must_use]
pub fn lerp<F: Float>(factor: F, start: F, end: F) -> F {
    start + factor * (end - start)
}

#[inline]
#[must_use]
pub fn remap_clamped<F: Float>(value: F, from_start: F, from_end: F, to_start: F, to_end: F) -> F {
    let progress = (value - from_start) / (from_end - from_start);
    if progress < F::ZERO {
        to_start
    } else if progress > F::ONE {
        to_end
    } else {
        lerp(progress, to_start, to_end)
    }
}

#[inline]
#[must_use]
pub fn remap<F: Float>(value: F, from_start: F, from_end: F, to_start: F, to_end: F) -> F {
    lerp(
        (value - from_start) / (from_end - from_start),
        to_start,
        to_end,
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ticked<F: Float> {
    pub previous: F,
    pub current: F,
}

impl<F: Float> Ticked<F> {
    #[inline]
    #[must_use]
    pub fn new(value: F) -> Self {
        Self {
            previous: value,
            current: value,
        }
    }

    #[inline]
    pub fn advance(&mut self, next: F) {
        self.previous = self.current;
        self.current = next;
    }

    #[inline]
    #[must_use]
    pub fn at(self, partial_tick: F) -> F {
        lerp(partial_tick, self.previous, self.current)
    }
}
