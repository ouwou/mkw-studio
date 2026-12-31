//! Hooks of mods on any instruction of the game. Each gets a stepping stone in low memory, near enough for a
//! plain branch, which saves the registers, calls the mod and runs the instruction that was there.
use crate::{flush, guard};
use mkw::abi::{HookFn, Regs};
use mkw::{mem, places};

const COUNT: usize = 28;
const STONES: u32 = 0x8000_1C00;
const STONE: u32 = 128;
/// Where the stone goes on when the mod says to leave the function at once.
const SKIP: u32 = 36;

#[derive(Clone, Copy)]
struct Hook { at: u32, was: u32, now: u32, f: Option<HookFn>, user: u32, owner: u32 }
const FREE: Hook = Hook { at: 0, was: 0, now: 0, f: None, user: 0, owner: 0 };
static mut HOOKS: [Hook; COUNT] = [FREE; COUNT];

core::arch::global_asm!(
    ".section .text.mkw_hook, \"ax\"",
    ".globl mkw_hook_common",
    // r0 is the hook's number, r1 the stone's frame of 0x2B0 bytes with the registers to be filled in at 0x10
    "mkw_hook_common:",
    "stw 2, 0x18(1)",
    "stmw 3, 0x1C(1)",
    "mr 31, 0",
    "mflr 30",
    "lwz 0, 8(1)", "stw 0, 0x10(1)",
    "addi 0, 1, 0x2B0", "stw 0, 0x14(1)",
    "lwz 0, 12(1)", "stw 0, 0x90(1)",
    "mfcr 0", "stw 0, 0x94(1)",
    "mfctr 0", "stw 0, 0x98(1)",
    "mfxer 0", "stw 0, 0x9C(1)",
    // psq_st of both halves of all of them, then the whole doubles
    ".long 0xF0010118", ".long 0xF0210120", ".long 0xF0410128", ".long 0xF0610130", ".long 0xF0810138", ".long 0xF0A10140", ".long 0xF0C10148", ".long 0xF0E10150", ".long 0xF1010158", ".long 0xF1210160", ".long 0xF1410168", ".long 0xF1610170", ".long 0xF1810178", ".long 0xF1A10180", ".long 0xF1C10188", ".long 0xF1E10190", ".long 0xF2010198", ".long 0xF22101A0", ".long 0xF24101A8", ".long 0xF26101B0", ".long 0xF28101B8", ".long 0xF2A101C0", ".long 0xF2C101C8", ".long 0xF2E101D0", ".long 0xF30101D8", ".long 0xF32101E0", ".long 0xF34101E8", ".long 0xF36101F0", ".long 0xF38101F8", ".long 0xF3A10200", ".long 0xF3C10208", ".long 0xF3E10210",
    "stfd 14, 536(1)", "stfd 15, 544(1)", "stfd 16, 552(1)", "stfd 17, 560(1)", "stfd 18, 568(1)", "stfd 19, 576(1)", "stfd 20, 584(1)", "stfd 21, 592(1)", "stfd 22, 600(1)", "stfd 23, 608(1)", "stfd 24, 616(1)", "stfd 25, 624(1)", "stfd 26, 632(1)", "stfd 27, 640(1)", "stfd 28, 648(1)", "stfd 29, 656(1)", "stfd 30, 664(1)", "stfd 31, 672(1)",
    "stfd 0, 0xA0(1)", "stfd 1, 0xA8(1)", "stfd 2, 0xB0(1)", "stfd 3, 0xB8(1)", "stfd 4, 0xC0(1)", "stfd 5, 0xC8(1)", "stfd 6, 0xD0(1)",
    "stfd 7, 0xD8(1)", "stfd 8, 0xE0(1)", "stfd 9, 0xE8(1)", "stfd 10, 0xF0(1)", "stfd 11, 0xF8(1)", "stfd 12, 0x100(1)", "stfd 13, 0x108(1)",
    "li 0, 0", "stw 0, 0x110(1)",
    "mr 3, 31",
    "addi 4, 1, 0x10",
    "bl mkw_hook_dispatch",
    "lwz 0, 0x110(1)",
    "cmpwi 0, 0",
    "beq 1f",
    "addi 30, 30, 36",
    "1:",
    "mtlr 30",
    "lwz 0, 0x90(1)", "stw 0, 12(1)",
    ".long 0xE0010118", ".long 0xE0210120", ".long 0xE0410128", ".long 0xE0610130", ".long 0xE0810138", ".long 0xE0A10140", ".long 0xE0C10148", ".long 0xE0E10150", ".long 0xE1010158", ".long 0xE1210160", ".long 0xE1410168", ".long 0xE1610170", ".long 0xE1810178", ".long 0xE1A10180", ".long 0xE1C10188", ".long 0xE1E10190", ".long 0xE2010198", ".long 0xE22101A0", ".long 0xE24101A8", ".long 0xE26101B0", ".long 0xE28101B8", ".long 0xE2A101C0", ".long 0xE2C101C8", ".long 0xE2E101D0", ".long 0xE30101D8", ".long 0xE32101E0", ".long 0xE34101E8", ".long 0xE36101F0", ".long 0xE38101F8", ".long 0xE3A10200", ".long 0xE3C10208", ".long 0xE3E10210",
    "lfd 14, 536(1)", "lfd 15, 544(1)", "lfd 16, 552(1)", "lfd 17, 560(1)", "lfd 18, 568(1)", "lfd 19, 576(1)", "lfd 20, 584(1)", "lfd 21, 592(1)", "lfd 22, 600(1)", "lfd 23, 608(1)", "lfd 24, 616(1)", "lfd 25, 624(1)", "lfd 26, 632(1)", "lfd 27, 640(1)", "lfd 28, 648(1)", "lfd 29, 656(1)", "lfd 30, 664(1)", "lfd 31, 672(1)",
    "lfd 0, 0xA0(1)", "lfd 1, 0xA8(1)", "lfd 2, 0xB0(1)", "lfd 3, 0xB8(1)", "lfd 4, 0xC0(1)", "lfd 5, 0xC8(1)", "lfd 6, 0xD0(1)",
    "lfd 7, 0xD8(1)", "lfd 8, 0xE0(1)", "lfd 9, 0xE8(1)", "lfd 10, 0xF0(1)", "lfd 11, 0xF8(1)", "lfd 12, 0x100(1)", "lfd 13, 0x108(1)",
    "lwz 0, 0x9C(1)", "mtxer 0",
    "lwz 0, 0x98(1)", "mtctr 0",
    "lwz 0, 0x94(1)", "mtcr 0",
    "lwz 0, 0x10(1)", "stw 0, 8(1)",
    "lwz 2, 0x18(1)",
    "lmw 3, 0x1C(1)",
    "blr",
);
unsafe extern "C" { fn mkw_hook_common(); }

#[unsafe(no_mangle)]
extern "C" fn mkw_hook_dispatch(i: u32, regs: *mut Regs) {
    let h = unsafe { HOOKS[(i as usize).min(COUNT - 1)] };
    let Some(f) = h.f else { return };
    guard::run(h.owner, || f(regs, h.user));
}

fn poke(at: u32, v: u32) { unsafe { (at as *mut u32).write_volatile(v) } }
fn branch(from: u32, to: u32) -> u32 { 0x4800_0000 | (to.wrapping_sub(from) & 0x03FF_FFFC) }
fn say(text: &str) -> u32 { crate::report::log_bytes(text.as_ptr(), text.len() as u32); 0 }

pub extern "C" fn hook(at: u32, f: HookFn, user: u32) -> u32 {
    let owner = guard::current().map_or(mkw::host::LIBRARY, |x| x.0);
    if !(0x8000_4000..0x8180_0000).contains(&at) || at & 3 != 0 || (places::copy_display()..places::copy_display() + 4).contains(&at) { return say("hook: not a place in the game's code that can be hooked"); }
    if unsafe { HOOKS.iter().any(|h| h.f.is_some() && h.at == at) } { return say("hook: that instruction is hooked already"); }
    let Some(i) = (unsafe { HOOKS.iter().position(|h| h.f.is_none()) }) else { return say("hook: there is no room for more hooks") };
    let Some(was) = mem::read::<u32>(at).filter(|w| *w != 0) else { return say("hook: there is no code there") };
    let stone = STONES + i as u32 * STONE;
    let common = mkw_hook_common as *const () as u32;
    let restore = [0x8001_000C, 0x7C08_03A6, 0x8001_0008, 0x3821_02B0];
    let mut code = [0x6000_0000u32; 23];
    code[..9].copy_from_slice(&[0x9421_FD50, 0x9001_0008, 0x7C08_02A6, 0x9001_000C, 0x3C00_0000 | common >> 16, 0x6000_0000 | common & 0xFFFF, 0x7C08_03A6, 0x3800_0000 | i as u32, 0x4E80_0021]);
    code[9..13].copy_from_slice(&restore);
    // the instruction that was there
    match was >> 26 {
        18 => {
            let offset = ((was & 0x03FF_FFFC) << 6) as i32 >> 6;
            let to = if was & 2 != 0 { offset as u32 } else { at.wrapping_add(offset as u32) };
            code[13..17].copy_from_slice(&[0x3D80_0000 | to >> 16, 0x618C_0000 | to & 0xFFFF, 0x7D89_03A6, 0x4E80_0420 | was & 1]);
        }
        16 => return say("hook: that's a conditional branch; hook the instruction before or after it"),
        _ => code[13] = was,
    }
    code[17] = branch(stone + 17 * 4, at + 4);
    code[18..22].copy_from_slice(&restore);
    code[22] = 0x4E80_0020;
    debug_assert!(9 * 4 + SKIP == 18 * 4);
    for (k, w) in code.iter().enumerate() { poke(stone + 4 * k as u32, *w); }
    flush(stone, STONE);
    let now = branch(at, stone);
    unsafe { HOOKS[i] = Hook { at, was, now, f: Some(f), user, owner } };
    poke(at, now);
    flush(at, 4);
    1
}
fn remove(i: usize) {
    let h = unsafe { HOOKS[i] };
    if h.f.is_none() { return; }
    // if something else has been put there since, it isn't ours to undo
    if mem::read(h.at) == Some(h.now) {
        poke(h.at, h.was);
        flush(h.at, 4);
    }
    unsafe { HOOKS[i] = FREE };
}
pub extern "C" fn unhook(at: u32) { for i in 0..COUNT { if unsafe { HOOKS[i].at } == at { remove(i); } } }
pub fn remove_of(owner: u32) { for i in 0..COUNT { if unsafe { HOOKS[i].owner } == owner { remove(i); } } }
pub fn remove_all() { for i in 0..COUNT { remove(i); } }
