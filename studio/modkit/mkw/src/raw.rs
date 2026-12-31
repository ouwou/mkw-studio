//! Everything else: the game's own functions, and hooks anywhere in its code. [`mem`](crate::mem) reads and writes its memory.
//!
//! Addresses are those of the version the mod runs on. [`by_region`] picks one of three.
use crate::{Mod, boxed::Box, host};
pub use crate::abi::Regs;

/// The address for the game that's running: `by_region(american, european, japanese)`.
pub fn by_region(american: u32, european: u32, japanese: u32) -> u32 { [american, european, japanese][crate::places::region()] }
/// 'E', 'P' or 'J'.
pub fn region() -> char { ['E', 'P', 'J'][crate::places::region()] }

/// A function of the game: `let f: extern "C" fn(u32) -> u32 = raw::function(at);`
///
/// # Safety
/// `at` must be a function with that signature.
pub unsafe fn function<F: Copy>(at: u32) -> F {
    assert!(size_of::<F>() == 4 && crate::mem::valid(at, 4) && at & 3 == 0, "function: {at:#010x} is not the address of code");
    unsafe { core::mem::transmute_copy(&at) }
}
/// Calls `f` each time the game reaches the instruction at `at`, before it runs. `f` sees and may change all registers:
///
/// ```ignore
/// raw::hook(at, |r| log!("called with {} and {}", r.arg(0), r.float(0)));
/// ```
///
/// Several hooks may share a place, and it is taken out by itself when the mod's code is swapped or the mod fails. Returns false
/// when it couldn't be placed; the log says why.
pub fn hook(at: u32, f: impl FnMut(&mut Regs) + 'static) -> bool { hook_boxed(at, Box::new(f)) }
fn hook_boxed(at: u32, f: Box<dyn FnMut(&mut Regs)>) -> bool {
    extern "C" fn call(r: *mut Regs, user: u32) { unsafe { (*(user as *mut Box<dyn FnMut(&mut Regs)>))(&mut *r) } }
    // stays until the code is swapped, when the whole heap goes
    host::hook(at, call, Box::into_raw(Box::new(f)) as u32)
}
/// The same with the mod itself: `raw::hook_with(at, |me: &mut MyMod, r| me.calls += 1)`. Left out while the mod is in the middle
/// of something else, such as when a function it calls leads here.
pub fn hook_with<T: Mod>(at: u32, mut f: impl FnMut(&mut T, &mut Regs) + 'static) -> bool { hook(at, move |r| host::with_mod(|me: &mut T| f(me, r))) }
/// Takes this mod's hooks at `at` out again.
pub fn unhook(at: u32) { host::unhook(at) }
/// Changes one instruction of the game's code. Not undone by itself when the mod is swapped: undo it in `unload`, or use [`hook`].
///
/// # Safety
/// Anything can follow.
pub unsafe fn patch(at: u32, instruction: u32) {
    assert!(unsafe { crate::mem::write(at, instruction) }, "patch: {at:#010x} is not an address");
    host::code_changed(at, 4);
}
impl Regs {
    /// A whole number or an address given to the function, counted from 0. Only at its first instruction.
    pub fn arg(&self, n: usize) -> u32 { self.r[3 + n] }
    pub fn set_arg(&mut self, n: usize, v: u32) { self.r[3 + n] = v; }
    /// A number with a point given to the function, counted from 0 on its own.
    pub fn float(&self, n: usize) -> f32 { self.f[1 + n] as f32 }
    pub fn set_float(&mut self, n: usize, v: f32) { self.f[1 + n] = v as f64; }
    /// Leaves the function at once with this answer, without running it. Only at its first instruction.
    pub fn leave(&mut self, answer: u32) { self.r[3] = answer; self.skip = 1; }
}
