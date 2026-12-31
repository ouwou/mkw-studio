//! Hooks of mods on any instruction of the game. Each place gets a stepping stone in low memory, near enough for a
//! plain branch, which saves the registers, calls the mods and runs the instruction that was there.
use crate::{flush, guard};
use mkw::abi::{HookFn, Regs};
use mkw::{mem, places};

/// The room in low memory: what all stones share, then the stones.
const ROOM: u32 = 0x8000_1C00;
const SKIP: u32 = ROOM + 0x20;
const STONES: u32 = ROOM + 0x40;
const STONE: u32 = 44;
const PLACES: usize = ((0x8000_2A00 - STONES) / STONE) as usize;
const HOOKS_MOST: usize = 256;

/// A place that is hooked: where, the instruction that was there, and the one that leads to the stone.
#[derive(Clone, Copy)]
struct Place { at: u32, was: u32, now: u32 }
static mut PLACE: [Place; PLACES] = [Place { at: 0, was: 0, now: 0 }; PLACES];
/// Who wants to be called there. Several can share a place; they are called in this order.
#[derive(Clone, Copy)]
struct Hook { place: usize, f: HookFn, user: u32, owner: u32 }
static mut HOOKS: [Option<Hook>; HOOKS_MOST] = [None; HOOKS_MOST];
static mut SHARED: bool = false;

core::arch::global_asm!(
    ".section .text.mkw_hook, \"ax\"",
    ".globl mkw_hook_common",
    // r1 is the stone's frame of 0x2B0 bytes, with r0 and lr in it, the way back at 0x2A8, and the registers to be filled in at 0x10
    "mkw_hook_common:",
    "stw 2, 0x18(1)",
    "stmw 3, 0x1C(1)",
    "lwz 30, 0x2A8(1)",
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
    "mr 3, 30",
    "addi 4, 1, 0x10",
    "bl mkw_hook_dispatch",
    "lwz 0, 0x110(1)",
    "cmpwi 0, 0",
    "beq 1f",
    "lis 30, 0x8000",
    "ori 30, 30, 0x1C20",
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
extern "C" fn mkw_hook_dispatch(back: u32, regs: *mut Regs) {
    let place = (back.wrapping_sub(STONES) / STONE) as usize;
    for i in 0..HOOKS_MOST {
        // read again each time: a hook may take itself or others out
        let Some(h) = (unsafe { HOOKS[i] }).filter(|h| h.place == place) else { continue };
        guard::run(h.owner, || (h.f)(regs, h.user));
        if unsafe { (*regs).skip } != 0 { return; }
    }
}

fn poke(at: u32, v: u32) { unsafe { (at as *mut u32).write_volatile(v) } }
fn poke_all(at: u32, code: &[u32]) { for (k, w) in code.iter().enumerate() { poke(at + 4 * k as u32, *w); } flush(at, 4 * code.len() as u32); }
fn branch(from: u32, to: u32) -> u32 { 0x4800_0000 | (to.wrapping_sub(from) & 0x03FF_FFFC) }
fn say(text: &str) -> u32 { crate::report::log_bytes(text.as_ptr(), text.len() as u32); 0 }
/// Gives r0 and lr back and lets go of the frame.
const RESTORE: [u32; 4] = [0x8001_000C, 0x7C08_03A6, 0x8001_0008, 0x3821_02B0];

pub extern "C" fn hook(at: u32, f: HookFn, user: u32) -> u32 {
    let owner = guard::current().map_or(mkw::host::LIBRARY, |x| x.0);
    if !(0x8000_4000..0x8180_0000).contains(&at) || at & 3 != 0 || at == places::copy_display() { return say("hook: not a place in the game's code that can be hooked"); }
    // after the last one, so that the order at a place is the order they came in
    let last = unsafe { HOOKS.iter().rposition(Option::is_some) }.map_or(0, |i| i + 1);
    if last == HOOKS_MOST { tidy(); }
    let Some(i) = (unsafe { HOOKS.iter().rposition(Option::is_some) }).map_or(Some(0), |i| (i + 1 < HOOKS_MOST).then_some(i + 1)) else { return say("hook: there is no room for more hooks") };
    let place = match unsafe { PLACE.iter().position(|p| p.at == at) } {
        Some(p) => p,
        None => match lay(at) { Ok(p) => p, Err(why) => return say(why) },
    };
    unsafe { HOOKS[i] = Some(Hook { place, f, user, owner }) };
    1
}
/// Closes the gaps between hooks.
fn tidy() {
    let mut to = 0;
    for i in 0..HOOKS_MOST { if let Some(h) = unsafe { HOOKS[i].take() } { unsafe { HOOKS[to] = Some(h) }; to += 1; } }
}
/// Makes a stone for a place and leads the game over it.
fn lay(at: u32) -> Result<usize, &'static str> {
    let free = unsafe { PLACE.iter().position(|p| p.at == 0) }.ok_or("hook: there is no room for more hooks in other places")?;
    let was = mem::read::<u32>(at).filter(|w| *w != 0).ok_or("hook: there is no code there")?;
    let common = mkw_hook_common as *const () as u32;
    if unsafe { !SHARED } {
        unsafe { SHARED = true }
        // lr, which leads back to the stone, is kept in the frame; then on to the part that is too far for a branch
        poke_all(ROOM, &[0x9001_000C, 0x7C08_02A6, 0x9001_02A8, 0x3C00_0000 | common >> 16, 0x6000_0000 | common & 0xFFFF, 0x7C08_03A6, 0x4E80_0020]);
        poke_all(SKIP, &[RESTORE[0], RESTORE[1], RESTORE[2], RESTORE[3], 0x4E80_0020]);
    }
    let stone = STONES + free as u32 * STONE;
    let here = stone + 8 * 4;
    let near = |from: u32, to: u32| (to.wrapping_sub(from) as i32).unsigned_abs() < 0x1F0_0000;
    let mut code = [0x6000_0000u32; 11];
    code[..4].copy_from_slice(&[0x9421_FD50, 0x9001_0008, 0x7C08_02A6, 0x4800_0001 | (ROOM.wrapping_sub(stone + 12) & 0x03FF_FFFC)]);
    code[4..8].copy_from_slice(&RESTORE);
    // the instruction that was there, and back
    let target = |bits: u32, sign: u32| { let o = ((was & bits) ^ sign).wrapping_sub(sign); if was & 2 != 0 { o } else { at.wrapping_add(o) } };
    match was >> 26 {
        18 => {
            let to = target(0x03FF_FFFC, 0x0200_0000);
            if !near(here, to) { return Err("hook: that instruction jumps too far away"); }
            code[8] = branch(here, to) | was & 1;
            code[9] = branch(here + 4, at + 4);
        }
        16 if was & 1 != 0 => return Err("hook: that's a conditional call; hook the instruction before or after it"),
        16 => {
            // to the third instruction from here if it jumps, else on to the next
            code[8] = was & 0xFFFF_0000 | 8;
            code[9] = branch(here + 4, at + 4);
            code[10] = branch(here + 8, target(0xFFFC, 0x8000));
        }
        _ => { code[8] = was; code[9] = branch(here + 4, at + 4); }
    }
    poke_all(stone, &code);
    let now = branch(at, stone);
    unsafe { PLACE[free] = Place { at, was, now } };
    poke_all(at, &[now]);
    Ok(free)
}
fn remove(i: usize) {
    let Some(h) = (unsafe { HOOKS[i].take() }) else { return };
    if unsafe { HOOKS.iter().flatten().any(|o| o.place == h.place) } { return; }
    let p = unsafe { PLACE[h.place] };
    // if something else has been put there since, it isn't ours to undo
    if mem::read(p.at) == Some(p.now) { poke_all(p.at, &[p.was]); }
    unsafe { PLACE[h.place] = Place { at: 0, was: 0, now: 0 } };
}
fn remove_where(f: impl Fn(&Hook) -> bool) { for i in 0..HOOKS_MOST { if unsafe { HOOKS[i].as_ref() }.is_some_and(&f) { remove(i); } } }
/// Takes out the caller's own hooks at a place.
pub extern "C" fn unhook(at: u32) { let owner = guard::current().map_or(mkw::host::LIBRARY, |x| x.0); remove_where(|h| h.owner == owner && unsafe { PLACE[h.place].at } == at); }
pub fn remove_of(owner: u32) { remove_where(|h| h.owner == owner); }
pub fn remove_all() { remove_where(|_| true); }
