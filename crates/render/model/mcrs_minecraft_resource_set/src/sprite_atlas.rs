use std::collections::BTreeMap;

use mcrs_minecraft_mesh_format::pack::MAX_SPRITE_ARRAYS;
use mcrs_minecraft_resource_pack::MISSING_SIZE;

pub const MISSING_SPRITE: &str = "minecraft:missingno";

pub(crate) const ARRAY_LAYERS: usize = 2048;
const MAX_ARRAY_SIDE: u32 = 4096;
const MAX_TEXELS: u64 = 1 << 28;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SpriteAtlas {
    Block,
    Item,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct SpriteLimits {
    pub side: u32,
    pub layers: usize,
}

impl Default for SpriteLimits {
    fn default() -> Self {
        Self {
            side: 2048,
            layers: ARRAY_LAYERS,
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub(crate) struct ArrayPlan {
    pub(crate) limits: SpriteLimits,
    pub(crate) sides: Vec<u32>,
}

impl SpriteLimits {
    pub(crate) fn plan(self, wanted: &BTreeMap<u32, usize>) -> ArrayPlan {
        let mut limits = Self {
            side: self.side.min(MAX_ARRAY_SIDE),
            layers: self.layers.clamp(1, ARRAY_LAYERS),
        };
        loop {
            let mut layers = BTreeMap::from([(MISSING_SIZE, 1)]);
            for (&side, &count) in wanted {
                *layers.entry(side.min(limits.side)).or_default() += count;
            }
            while limits.arrays(&layers) > MAX_SPRITE_ARRAYS && raise_cheapest(&mut layers) {}
            let texels: u64 = layers
                .iter()
                .map(|(&side, &count)| u64::from(side).pow(2) * count as u64)
                .sum();
            let largest = layers.keys().next_back().copied().unwrap_or(MISSING_SIZE);
            if texels <= MAX_TEXELS || largest <= MISSING_SIZE {
                return ArrayPlan {
                    sides: limits.sides(&layers),
                    limits,
                };
            }
            limits.side = (largest / 2).max(MISSING_SIZE);
        }
    }

    fn arrays(self, layers: &BTreeMap<u32, usize>) -> usize {
        let largest = layers.values().next_back().copied().unwrap_or(0);
        layers.len().saturating_sub(1) + self.arrays_of(largest)
    }

    fn arrays_of(self, layers: usize) -> usize {
        std::iter::successors(Some(layers), |left| left.checked_sub(self.layers))
            .take_while(|left| *left > 0)
            .count()
    }

    fn sides(self, layers: &BTreeMap<u32, usize>) -> Vec<u32> {
        let others = layers.keys().copied().filter(|side| *side != MISSING_SIZE);
        let mut sides: Vec<u32> = std::iter::once(MISSING_SIZE).chain(others).collect();
        let repeated = layers
            .iter()
            .rev()
            .flat_map(|(&side, &count)| std::iter::repeat_n(side, self.arrays_of(count) - 1));
        sides.extend(repeated.take(MAX_SPRITE_ARRAYS.saturating_sub(layers.len())));
        sides
    }
}

fn raise_cheapest(layers: &mut BTreeMap<u32, usize>) -> bool {
    let cheapest = layers
        .iter()
        .zip(layers.keys().skip(1))
        .filter(|((side, _), _)| **side != MISSING_SIZE)
        .map(|((&side, &count), &next)| {
            let growth = u64::from(next).pow(2) - u64::from(side).pow(2);
            (growth * count as u64, side, next, count)
        })
        .min();
    let Some((_, side, next, count)) = cheapest else {
        return false;
    };
    layers.remove(&side);
    *layers.entry(next).or_default() += count;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sides_of_the_arrays_cost_the_least_memory_within_the_limits() {
        let cases: [(&[(u32, usize)], u32, &[u32]); 8] = [
            (
                &[(16, 3000), (32, 60), (64, 90), (256, 1)],
                256,
                &[16, 32, 64, 256],
            ),
            (
                &[(16, 100), (32, 60), (48, 1), (64, 90), (256, 1)],
                256,
                &[16, 32, 64, 256],
            ),
            (&[(8, 1), (512, 1)], 512, &[16, 8, 512]),
            (&[(16, 9), (128, 3000)], 128, &[16, 128, 128]),
            (
                &[(16, 9), (32, 9), (64, 9), (128, 3000)],
                128,
                &[16, 64, 128, 128],
            ),
            (&[(16, 9), (512, 2100)], 256, &[16, 256, 256]),
            (&[(8192, 1)], 4096, &[16, 4096]),
            (&[], 4096, &[16]),
        ];
        let limits = SpriteLimits {
            side: 8192,
            layers: ARRAY_LAYERS,
        };
        for (wanted, largest, sides) in cases {
            let plan = limits.plan(&wanted.iter().copied().collect());
            assert_eq!(plan.sides, sides, "{wanted:?}");
            assert!(plan.limits.side >= largest, "{wanted:?}");
        }
    }
}
