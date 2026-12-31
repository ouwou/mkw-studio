//! Calls into mods that can be abandoned: the registers are written down first, the mod runs on a stack of its
//! own, and a panic, a fault or too long a run jumps back to where the call was made.
use crate::{base, report};
use mkw::abi::{self, ctl};

/// What a function must leave as it found it.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Saved { sp: u32, lr: u32, cr: u32, pad: u32, r: [u32; 19], pad2: u32, f: [f64; 18] }
const EMPTY: Saved = Saved { sp: 0, lr: 0, cr: 0, pad: 0, r: [0; 19], pad2: 0, f: [0.; 18] };

core::arch::global_asm!(
    ".section .text.mkw_guard, \"ax\"",
    ".globl mkw_guard_call",
    "mkw_guard_call:",
    "mflr 0",
    "stw 1, 0(3)",
    "stw 0, 4(3)",
    "mfcr 0",
    "stw 0, 8(3)",
    "stmw 13, 16(3)",
    "stfd 14, 96(3)", "stfd 15, 104(3)", "stfd 16, 112(3)", "stfd 17, 120(3)", "stfd 18, 128(3)", "stfd 19, 136(3)",
    "stfd 20, 144(3)", "stfd 21, 152(3)", "stfd 22, 160(3)", "stfd 23, 168(3)", "stfd 24, 176(3)", "stfd 25, 184(3)",
    "stfd 26, 192(3)", "stfd 27, 200(3)", "stfd 28, 208(3)", "stfd 29, 216(3)", "stfd 30, 224(3)", "stfd 31, 232(3)",
    // onto the other stack, with the old one as its back chain so traces go on
    "stw 1, 0(6)",
    "mr 1, 6",
    "stw 3, 8(1)",
    "mtctr 4",
    "mr 3, 5",
    "bctrl",
    "lwz 4, 8(1)",
    "lwz 0, 4(4)",
    "mtlr 0",
    "lwz 1, 0(4)",
    "li 3, 0",
    "blr",
    ".globl mkw_guard_fail",
    "mkw_guard_fail:",
    "lmw 13, 16(3)",
    "lfd 14, 96(3)", "lfd 15, 104(3)", "lfd 16, 112(3)", "lfd 17, 120(3)", "lfd 18, 128(3)", "lfd 19, 136(3)",
    "lfd 20, 144(3)", "lfd 21, 152(3)", "lfd 22, 160(3)", "lfd 23, 168(3)", "lfd 24, 176(3)", "lfd 25, 184(3)",
    "lfd 26, 192(3)", "lfd 27, 200(3)", "lfd 28, 208(3)", "lfd 29, 216(3)", "lfd 30, 224(3)", "lfd 31, 232(3)",
    "lwz 0, 8(3)",
    "mtcr 0",
    "lwz 0, 4(3)",
    "mtlr 0",
    "lwz 1, 0(3)",
    "li 3, 1",
    "blr",
);
unsafe extern "C" {
    fn mkw_guard_call(save: *mut Saved, f: extern "C" fn(*mut u8), arg: *mut u8, sp: u32) -> u32;
    pub fn mkw_guard_fail(save: *mut Saved) -> !;
}

const DEPTH: usize = 8;
static mut SAVED: [Saved; DEPTH] = [EMPTY; DEPTH];
static mut WHO: [u32; DEPTH] = [0; DEPTH];
static mut NOW: usize = 0;
/// One bit per mod that has failed and is no longer called.
static mut DEAD: u64 = 0;

/// The mod that's running and where to jump to give up on it.
pub fn current() -> Option<(u32, *mut Saved)> {
    unsafe { (NOW > 0).then(|| (WHO[NOW - 1], &raw mut SAVED[NOW - 1])) }
}
pub fn on_mod_stack(sp: u32) -> bool { sp >= base() + abi::STACK && sp < base() + abi::STACK_END }
pub fn revive() { unsafe { DEAD = 0 } }
fn stack_pointer() -> u32 {
    let sp: u32;
    unsafe { core::arch::asm!("mr {0}, 1", out(reg) sp) };
    sp
}
/// Runs `f` with interrupts off, so no other thread comes in between.
pub fn alone<T>(f: impl FnOnce() -> T) -> T {
    let msr: u32;
    unsafe { core::arch::asm!("mfmsr {0}", "rlwinm {1}, {0}, 0, 17, 15", "mtmsr {1}", out(reg) msr, out(reg) _) };
    let r = f();
    unsafe { core::arch::asm!("mtmsr {0}", in(reg) msr) };
    r
}

pub extern "C" fn guard(id: u32, f: extern "C" fn(*mut u8), arg: *mut u8) -> u32 {
    let here = stack_pointer();
    let slot = alone(|| unsafe {
        // the mods' stack belongs to one thread at a time
        if NOW >= DEPTH || id < ctl::MAX_MODS && DEAD & 1 << id != 0 || NOW > 0 && !on_mod_stack(here) { return None; }
        WHO[NOW] = id;
        NOW += 1;
        Some(NOW - 1)
    });
    let Some(slot) = slot else { return 1 };
    let sp = if on_mod_stack(here) { (here - 256) & !15 } else { base() + abi::STACK_END - 32 };
    report::arm();
    let failed = unsafe { mkw_guard_call(&raw mut SAVED[slot], f, arg, sp) };
    alone(|| unsafe {
        NOW = slot;
        if failed != 0 && id < ctl::MAX_MODS { DEAD |= 1 << id; }
    });
    if slot > 0 { report::arm(); } else { report::disarm(); }
    if failed != 0 {
        crate::hooks::remove_of(id);
        crate::mark_dead(id);
    }
    failed
}
/// The same for a closure of the loader's own.
pub fn run<F: FnMut()>(id: u32, mut f: F) -> bool {
    extern "C" fn call<F: FnMut()>(p: *mut u8) { unsafe { (*p.cast::<F>())() } }
    guard(id, call::<F>, (&raw mut f).cast()) == 0
}
pub fn init() { unsafe { NOW = 0; DEAD = 0 } }
