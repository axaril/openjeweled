//! The random numbers of the simulation.

use super::COLORS;
use serde::{Deserialize, Serialize};

/// SplitMix64. Small, and identical on every platform.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn color(&mut self) -> usize {
        (self.next() % COLORS as u64) as usize
    }
}
