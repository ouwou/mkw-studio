//! Numbers to turn while the game runs. Made with [`tune!`](crate::tune!).
use crate::{Item, Sound, draw::Color};
use core::{cell::Cell, marker::PhantomData};

/// Types a slider or a switch can be made for: `f32`, `u32`, `i32`, `bool`, `Color`, `Item` and `Sound`.
#[diagnostic::on_unimplemented(message = "there's no slider for `{Self}`", label = "use f32, u32, i32, bool, Color, Item or Sound")]
pub trait Tunable: Copy + 'static { #[doc(hidden)] fn from_bits(b: u32) -> Self; }
/// The bits of a number and what they mean. The studio reads this out of the compiled code.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct Number { kind: u32, bits: u32 }
#[doc(hidden)]
#[allow(non_snake_case, non_camel_case_types)]
impl Number {
    pub const fn f32(v: f32) -> Self { Number { kind: 0, bits: v.to_bits() } }
    pub const fn u32(v: u32) -> Self { Number { kind: 1, bits: v } }
    pub const fn i32(v: i32) -> Self { Number { kind: 2, bits: v as u32 } }
    pub const fn bool(v: bool) -> Self { Number { kind: 3, bits: v as u32 } }
    pub const fn Color(v: Color) -> Self { Number { kind: 4, bits: v.0 } }
    pub const fn Item(v: Item) -> Self { Number { kind: 5, bits: v.0 } }
    pub const fn Sound(v: Sound) -> Self { Number { kind: 6, bits: v.0 } }
}
impl Tunable for f32 { fn from_bits(b: u32) -> f32 { let v = f32::from_bits(b); if v.is_finite() { v } else { 0. } } }
impl Tunable for u32 { fn from_bits(b: u32) -> u32 { b } }
impl Tunable for i32 { fn from_bits(b: u32) -> i32 { b as i32 } }
impl Tunable for bool { fn from_bits(b: u32) -> bool { b != 0 } }
impl Tunable for Color { fn from_bits(b: u32) -> Color { Color(b) } }
impl Tunable for Item { fn from_bits(b: u32) -> Item { Item(b) } }
impl Tunable for Sound { fn from_bits(b: u32) -> Sound { Sound(b) } }

/// A number to turn.
#[repr(C)]
pub struct Tune<T: Tunable> { owner: &'static str, name: &'static str, about: &'static str, kind: u32, start: u32, low: u32, high: u32, ranged: u32, now: Cell<u32>, of: PhantomData<T> }
// one thread runs the mods, and the studio writes whole words
unsafe impl<T: Tunable> Sync for Tune<T> {}
impl<T: Tunable> Tune<T> {
    #[doc(hidden)]
    pub const fn new(owner: &'static str, name: &'static str, about: &'static str, start: Number, range: Option<(Number, Number)>) -> Self {
        let (low, high, ranged) = match range { Some((a, b)) => (a.bits, b.bits, 1), None => (0, 0, 0) };
        Tune { owner, name, about, kind: start.kind, start: start.bits, low, high, ranged, now: Cell::new(start.bits), of: PhantomData }
    }
    /// What it is now.
    pub fn get(&self) -> T { T::from_bits(unsafe { self.now.as_ptr().read_volatile() }) }
}
/// Every number of every mod, whatever its type: they all look the same in memory.
#[allow(improper_ctypes)]
pub(crate) fn all() -> &'static [Tune<u32>] {
    unsafe extern "C" { static mkw_tunes: Tune<u32>; static mkw_tunes_end: Tune<u32>; }
    unsafe { core::slice::from_raw_parts(&raw const mkw_tunes, (&raw const mkw_tunes_end as usize - &raw const mkw_tunes as usize) / size_of::<Tune<u32>>()) }
}
impl Tune<u32> {
    fn key(&self) -> (u32, u32) { (crate::host::fingerprint(self.name, 0) ^ crate::host::fingerprint(self.owner, 1), self.kind ^ self.start) }
    /// What it was turned to, if it was: which one, what it started with, what it is.
    pub(crate) fn turned(&self) -> Option<[u32; 3]> { let (a, b) = self.key(); (self.get() != self.start).then_some([a, b, self.get()]) }
    /// Turned as before, unless the source has another value to start with since then.
    pub(crate) fn turn_back(&self, k: [u32; 3]) { if self.key() == (k[0], k[1]) { self.now.set(k[2]); } }
}
