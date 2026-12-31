//! Everything else: memory, the game's own functions, and hooks anywhere in its code.
//!
//! Addresses are those of the version the mod runs on. [`by_region`] picks one of three.
pub use crate::abi::{HookFn, Regs};

/// The address for the game that's running: `by_region(american, european, japanese)`.
pub fn by_region(american: u32, european: u32, japanese: u32) -> u32 { [american, european, japanese][crate::places::region()] }
/// 'E', 'P' or 'J'.
pub fn region() -> char { ['E', 'P', 'J'][crate::places::region()] }

/// Reads the word at an address. Panics, which ends only the mod, if it isn't an address.
pub fn read32(at: u32) -> u32 { crate::mem::read(at).unwrap_or_else(|| panic!("read32: {at:#010x} is not an address")) }
/// Writes a word.
///
/// # Safety
/// Anything can follow.
pub unsafe fn write32(at: u32, v: u32) { assert!(unsafe { crate::mem::write(at, v) }, "write32: {at:#010x} is not an address"); }
/// Changes one instruction of the game's code. Not undone by itself when the mod is swapped: prefer [`hook`].
///
/// # Safety
/// Anything can follow.
pub unsafe fn patch(at: u32, instruction: u32) {
    unsafe { write32(at, instruction) };
    crate::host::code_changed(at, 4);
}
/// A function of the game: `let f: extern "C" fn(u32) -> u32 = raw::function(at);`
///
/// # Safety
/// `at` must be a function with that signature.
pub unsafe fn function<F: Copy>(at: u32) -> F {
    assert!(size_of::<F>() == 4 && crate::mem::valid(at, 4) && at & 3 == 0, "function: {at:#010x} is not the address of code");
    unsafe { core::mem::transmute_copy(&at) }
}
/// Calls `f` each time the game reaches the instruction at `at`, before it runs. The handler sees and may change
/// all registers. It is taken out again when the mod's code is swapped or the mod fails.
/// The instruction must not be a conditional branch. There is room for about 30 hooks.
///
/// Returns false when the hook couldn't be placed; the log says why.
pub fn hook(at: u32, f: HookFn, user: u32) -> bool { crate::host::hook(at, f, user) }
/// Takes a hook out again.
pub fn unhook(at: u32) { crate::host::unhook(at) }
