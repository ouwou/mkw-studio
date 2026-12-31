//! Random numbers. [`shared`] gives the same numbers to everyone who plays the same race, because it only
//! depends on the race's frame; [`Rng`] is a generator of your own.

/// A small random number generator.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u32);
impl Default for Rng { fn default() -> Self { Rng(0x2545_F491) } }
impl Rng {
    pub fn new(seed: u32) -> Self { Rng(mix(seed) | 1) }
    pub fn next(&mut self) -> u32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 }
    /// From 0 up to but not including `n`.
    pub fn below(&mut self, n: u32) -> u32 { if n == 0 { 0 } else { self.next() % n } }
    /// From 0 to 1.
    pub fn float(&mut self) -> f32 { (self.next() >> 8) as f32 / (1 << 24) as f32 }
}
fn mix(mut x: u32) -> u32 { x = (x ^ (x >> 16)).wrapping_mul(0x7FEB_352D); x = (x ^ (x >> 15)).wrapping_mul(0x846C_A68B); x ^ (x >> 16) }
/// A number that is the same for every player at this frame of this race. `salt` tells uses apart.
pub fn shared(salt: u32) -> u32 { mix(mix(crate::race::frames() ^ salt.wrapping_mul(0x9E37_79B9)) ^ crate::race::course()) }
