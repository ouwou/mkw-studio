//! The boot code: reads the loader and the mods from the disc into their place, the first time the game shows a
//! picture, and calls the loader before every picture after that.
#![no_std]
#![allow(static_mut_refs)]
use core::mem::transmute;

/// Filled in by the studio for the game's region.
#[used]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".head")]
pub static mut HEAD: Head = Head { base: 0, room: 0, dvd_open: 0, dvd_read: 0, dc_invalidate: 0, ic_invalidate: 0, mem2_end: 0, state: 0 };
#[repr(C)]
pub struct Head { base: u32, room: u32, dvd_open: u32, dvd_read: u32, dc_invalidate: u32, ic_invalidate: u32, mem2_end: u32, state: u32 }

// The patched first instruction of the picture-showing function leads here; the two words after `bl` are filled
// in by the studio with that instruction and the branch back.
core::arch::global_asm!(
    ".section .text.stub, \"ax\"",
    ".globl mkw_stub",
    "mkw_stub:",
    "stwu 1, -32(1)",
    "mflr 0",
    "stw 0, 36(1)",
    "stw 3, 8(1)",
    "stw 4, 12(1)",
    "bl mkw_stub_frame",
    "lwz 3, 8(1)",
    "lwz 4, 12(1)",
    "lwz 0, 36(1)",
    "mtlr 0",
    "addi 1, 1, 32",
    ".globl mkw_stub_back",
    "mkw_stub_back:",
    "nop",
    "nop",
    // the console asks where its second memory ends: below the mods' area
    ".globl mkw_stub_mem2",
    "mkw_stub_mem2:",
    "lwz 3, -25412(13)",
    "lis 12, 0",
    "cmplw 3, 12",
    "blelr",
    "mr 3, 12",
    "blr",
);

fn head() -> Head { unsafe { (&raw const HEAD).read_volatile() } }

#[unsafe(no_mangle)]
extern "C" fn mkw_stub_frame() {
    let h = head();
    if h.state == 0 {
        let state = if load(&h) { 1 } else { 2 };
        unsafe { (&raw mut HEAD.state).write_volatile(state) };
    }
    if head().state == 1 {
        let frame = unsafe { ((h.base + 8) as *const u32).read_volatile() };
        let f: extern "C" fn() = unsafe { transmute(frame) };
        f();
    }
}
fn load(h: &Head) -> bool {
    // the memory must really have been set aside, or the game would be using it
    let end: extern "C" fn() -> u32 = unsafe { transmute(h.mem2_end) };
    if end() > h.base { return false; }
    // the console's file record, on a boundary of 32 bytes
    #[repr(C, align(32))]
    struct Info([u32; 16]);
    let mut info = Info([0; 16]);
    let open: extern "C" fn(*const u8, *mut u32) -> i32 = unsafe { transmute(h.dvd_open) };
    if open(b"/studio/mods.bin\0".as_ptr(), info.0.as_mut_ptr()) == 0 { return false; }
    let size = (info.0[13] + 31) & !31;
    if size > h.room { return false; }
    let cache: extern "C" fn(u32, u32) = unsafe { transmute(h.dc_invalidate) };
    cache(h.base, size);
    let read: extern "C" fn(*mut u32, u32, u32, u32, u32) -> i32 = unsafe { transmute(h.dvd_read) };
    if read(info.0.as_mut_ptr(), h.base, size, 0, 2) < 0 { return false; }
    let code: extern "C" fn(u32, u32) = unsafe { transmute(h.ic_invalidate) };
    code(h.base, size);
    unsafe { (h.base as *const u32).read_volatile() == 0x4D4B_5254 }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
#[unsafe(no_mangle)]
unsafe extern "C" fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8 { let mut i = 0; while i < n { unsafe { d.add(i).write_volatile(v as u8) }; i += 1; } d }
