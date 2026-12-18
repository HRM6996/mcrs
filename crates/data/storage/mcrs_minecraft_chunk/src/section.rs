use crate::{Bits, PackedArray};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Blocks;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Biomes;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NoiseBiomes;

impl SectionKind for Blocks {
    const AXIS_BITS: u32 = 4;
    const MIN_INDIRECT_BITS: u32 = 4;
    const MAX_INDIRECT_BITS: u32 = 8;
}

impl SectionKind for Biomes {
    const AXIS_BITS: u32 = 4;
    const MIN_INDIRECT_BITS: u32 = 1;
    const MAX_INDIRECT_BITS: u32 = 8;
}

impl SectionKind for NoiseBiomes {
    const AXIS_BITS: u32 = 2;
    const MIN_INDIRECT_BITS: u32 = 1;
    const MAX_INDIRECT_BITS: u32 = 3;
}

pub trait SectionKind {
    const AXIS_BITS: u32;
    const MIN_INDIRECT_BITS: u32;
    const MAX_INDIRECT_BITS: u32;

    const SIZE: usize = 1 << Self::AXIS_BITS;
    const ENTRY_COUNT: usize = 1 << (3 * Self::AXIS_BITS);

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        (y << Self::AXIS_BITS | z) << Self::AXIS_BITS | x
    }

    #[inline]
    fn storage_bits(palette_len: usize) -> Option<Bits> {
        match PackedArray::bits_for(palette_len) {
            0 => None,
            bits => Bits::new(bits.max(Self::MIN_INDIRECT_BITS)),
        }
    }
}
