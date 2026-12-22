use mcrs_molang::math::{self, RandomFn};
use rand_xoshiro::Xoroshiro128PlusPlus;
use rand_xoshiro::rand_core::{Rng, SeedableRng};

const DRAW_LIMIT: f32 = 1024.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RandomStream(Xoroshiro128PlusPlus);

impl RandomStream {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(Xoroshiro128PlusPlus::seed_from_u64(seed))
    }

    pub(crate) fn sum(&mut self, function: RandomFn, count: f32, a: f32, b: f32) -> f32 {
        let (low, high) = (math::min(a, b), math::max(a, b));
        let count = math::min(math::max(count, 0.0), DRAW_LIMIT) as u32;
        let mut sum = 0.0;
        for _ in 0..count {
            sum += self.draw(function, low, high);
        }
        sum
    }

    fn draw(&mut self, function: RandomFn, low: f32, high: f32) -> f32 {
        match function {
            RandomFn::Uniform => {
                let steps = self.0.next_u32() >> 8;
                let t = steps as f32 / (u32::MAX >> 8) as f32;
                bounded(low * (1.0 - t) + high * t, low, high)
            }
            RandomFn::Integer => {
                let (low, high) = (libm::truncf(low), libm::truncf(high));
                let t = (self.0.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                let values = f64::from(high) - f64::from(low) + 1.0;
                let value = f64::from(low) + libm::floor(t * values);
                bounded(value as f32, low, high)
            }
        }
    }
}

fn bounded(value: f32, low: f32, high: f32) -> f32 {
    math::min(math::max(value, low), high)
}
