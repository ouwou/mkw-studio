//! The part that stays in the game: it loads compiled mods, swaps them, keeps the game alive when one fails
//! and takes the studio's commands. It runs once a frame, just before the picture is put on screen.
#![no_std]
#![allow(static_mut_refs)]

mod guard;
mod hooks;
mod report;

use mkw::abi::{self, ctl};
use mkw::{math::Vec3, mem, places};

/// The first words of the file: the boot code calls `frame`.
#[repr(C)]
pub struct Header {
    magic: u32,
    abi: u32,
    frame: extern "C" fn(),
    /// The mods that came with the file, as an offset from the start, and their size. Filled in by the studio.
    image_at: u32,
    image_size: u32,
}
#[used]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".header")]
pub static mut MKW_RUNTIME: Header = Header { magic: abi::MAGIC_RUNTIME, abi: abi::ABI, frame, image_at: 0, image_size: 0 };

// the library can allocate, the loader never does
#[global_allocator]
static HEAP: mkw::heap::Heap = mkw::heap::Heap;

static mut BASE: u32 = 0;
static mut IMAGE: Option<&'static abi::Image> = None;
static mut ENV: abi::Env = abi::Env {
    abi: abi::ABI, base: 0, guard: guard::guard, fail: report::fail, log: report::log_bytes,
    hook: hooks::hook, unhook: hooks::unhook, announce,
};
static mut SLOW: u32 = 0;
static mut STEPS: u32 = 0;
/// Checkpoints asked for during the countdown: the game puts karts back on the grid until the start signal, so
/// they're placed again then.
static mut AT_GO: [Option<u32>; 12] = [None; 12];

pub(crate) fn base() -> u32 { unsafe { BASE } }
pub(crate) fn control(word: u32) -> u32 { unsafe { ((base() + abi::CONTROL + 4 * word) as *const u32).read_volatile() } }
pub(crate) fn set_control(word: u32, v: u32) { unsafe { ((base() + abi::CONTROL + 4 * word) as *mut u32).write_volatile(v) } }

extern "C" fn announce(id: u32, name: *const u8, len: u32) {
    if id >= ctl::MAX_MODS { return; }
    let at = base() + abi::CONTROL + ctl::TABLE + id * ctl::ENTRY_SIZE;
    let n = len.min(ctl::NAME_SIZE - 1);
    for i in 0..ctl::NAME_SIZE { unsafe { ((at + i) as *mut u8).write_volatile(if i < n { *name.add(i as usize) } else { 0 }) } }
    unsafe { ((at + ctl::NAME_SIZE) as *mut u32).write_volatile(0) }
    set_control(ctl::MODS, control(ctl::MODS).max(id + 1));
}
/// A mod's name as announced.
pub(crate) fn name_of(id: u32) -> &'static str {
    if id >= ctl::MAX_MODS { return "mkw"; }
    let at = (base() + abi::CONTROL + ctl::TABLE + id * ctl::ENTRY_SIZE) as *const u8;
    let mut n = 0;
    while n < ctl::NAME_SIZE as usize && unsafe { at.add(n).read_volatile() } != 0 { n += 1; }
    core::str::from_utf8(unsafe { core::slice::from_raw_parts(at, n) }).unwrap_or("?")
}
pub(crate) fn mark_dead(id: u32) {
    if id < ctl::MAX_MODS { unsafe { ((base() + abi::CONTROL + ctl::TABLE + id * ctl::ENTRY_SIZE + ctl::NAME_SIZE) as *mut u32).write_volatile(1) } }
}

fn init() {
    unsafe {
        let header = (&raw const MKW_RUNTIME).read_volatile();
        BASE = &raw const MKW_RUNTIME as u32;
        // the mods that came along are moved away before their place is cleared for other things
        let size = header.image_size.min(abi::IMAGE_SIZE);
        core::ptr::copy(( BASE + header.image_at) as *const u8, (BASE + abi::STAGE) as *mut u8, size as usize);
        core::ptr::write_bytes((BASE + abi::CONTROL) as *mut u8, 0, (abi::STACK - abi::CONTROL) as usize);
        ENV.base = BASE;
        mkw::host::set_env(&raw const ENV);
        set_control(ctl::ABI, abi::ABI);
        set_control(ctl::REGION, places::region() as u32);
        set_control(ctl::BUDGET, 100);
        guard::init();
        report::init();
        // taken once the game's own code is there
        if size > 0 { set_control(ctl::LOAD_SIZE, size); set_control(ctl::LOAD_SUM, sum(BASE + abi::STAGE, size)); set_control(ctl::LOAD_SEQ, 1); }
        set_control(ctl::MAGIC, abi::MAGIC_CONTROL);
    }
}
pub(crate) fn flush(at: u32, len: u32) { mkw::host::code_changed(at, len) }

fn sum(at: u32, size: u32) -> u32 {
    (0..size).fold(0x811C_9DC5u32, |s, i| (s ^ unsafe { ((at + i) as *const u8).read_volatile() } as u32).wrapping_mul(0x0100_0193))
}
/// Whether the game has loaded the rest of its code. Until then mods would hook and read empty memory.
fn ready() -> bool { mem::pointer(places::race_data()).is_some() && mem::pointer(places::section_manager()).is_some() }
/// Swaps in the mods that are waiting in the staging area.
fn load() {
    let size = control(ctl::LOAD_SIZE);
    let result = if size == 0 || size > abi::IMAGE_SIZE {
        1
    } else {
        let from = base() + abi::STAGE;
        if sum(from, size) != control(ctl::LOAD_SUM) { 2 } else { swap(from, size) }
    };
    set_control(ctl::LOADED_RESULT, result);
    set_control(ctl::LOADED_SEQ, control(ctl::LOAD_SEQ));
}
fn swap(from: u32, size: u32) -> u32 {
    let header = unsafe { &*(from as *const [u32; 2]) };
    if header[0] != abi::MAGIC_IMAGE || header[1] != abi::ABI { return 3; }
    unload();
    let to = base() + abi::IMAGE;
    unsafe { core::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, size as usize) };
    flush(to, size);
    let image: &'static abi::Image = unsafe { &*(to as *const abi::Image) };
    unsafe { IMAGE = Some(image) };
    let init = image.init;
    if guard::run(mkw::host::LIBRARY, || init(&raw const ENV)) { 0 } else { 4 }
}
fn unload() {
    if let Some(image) = unsafe { IMAGE.take() } {
        let unload = image.unload;
        guard::run(mkw::host::LIBRARY, || unload());
    }
    hooks::remove_all();
    guard::revive();
    report::clear_banner();
    set_control(ctl::MODS, 0);
}

fn arg(i: u32) -> u32 { control(ctl::ARGS + i) }
fn command() {
    let seq = control(ctl::COMMAND_SEQ);
    if seq == control(ctl::COMMAND_DONE) { return; }
    let float = |i| f32::from_bits(arg(i));
    let racer = mkw::racer::get(arg(0) as usize);
    let ok = match control(ctl::COMMAND) {
        abi::command::FREEZE => { set_control(ctl::FROZEN, arg(0)); unsafe { STEPS = 0 }; true }
        abi::command::STEP => { unsafe { STEPS = arg(0) }; set_control(ctl::FROZEN, 0); true }
        abi::command::SLOW => { unsafe { SLOW = arg(0).min(60) }; true }
        abi::command::PLACE => racer.map(|r| { r.set_position(Vec3::new(float(1), float(2), float(3))); r.set_speed(0.) }).is_some(),
        abi::command::ITEM => racer.map(|r| r.give(arg(1), arg(2))).is_some(),
        abi::command::LAPS => { mkw::race::set_laps(arg(0)); mkw::race::active() }
        abi::command::PLACE_CHECKPOINT => racer.is_some_and(|r| {
            let placed = r.place_at_checkpoint(arg(1) as usize);
            if placed && !mkw::race::started() { unsafe { AT_GO[r.index()] = Some(arg(1)) } }
            placed
        }),
        abi::command::SET_LAP => racer.and_then(|r| r.info()).map(|i| unsafe {
            let lap = arg(1).clamp(1, mkw::race::laps()) as u16;
            mem::write(i + 0x24, lap);
            mem::write(i + 0x26, lap as u8);
        }).is_some(),
        abi::command::EFFECT => racer.map(|r| match arg(1) {
            0 => r.mushroom(),
            1 => r.star(),
            2 => r.mega(),
            3 => r.ink(),
            4 => r.respawn(),
            5 => r.finish(),
            n => { r.damage(damage(n - 16)); }
        }).is_some(),
        _ => false,
    };
    set_control(ctl::COMMAND_RESULT, !ok as u32);
    set_control(ctl::COMMAND_DONE, seq);
}
fn damage(n: u32) -> mkw::racer::Damage {
    use mkw::racer::Damage::*;
    [Banana, Goomba, Shell, Star, Chomp, Car, Bullet, Explosion, Cataquack, Fire, Shock, Pow, Thwomp, Mega, CarSquash, Zapper, SquashRespawn, ThunderCloud][(n as usize).min(17)]
}
/// Writes down how the race stands.
fn telemetry() {
    let at = base() + abi::TELEMETRY;
    let put = |word: u32, v: u32| unsafe { ((at + 4 * word) as *mut u32).write_volatile(v) };
    let racing = mkw::race::active();
    put(1, control(ctl::FRAMES));
    put(2, racing as u32);
    put(3, if racing { mkw::race::frames() } else { 0 });
    put(4, mkw::race::laps());
    put(5, mkw::race::course());
    put(6, if racing { mkw::objects::count() as u32 } else { 0 });
    for i in 0..12 {
        let base = 8 + 16 * i as u32;
        let Some(r) = mkw::racer::get(i).filter(|_| racing) else { put(base, 0); continue };
        let p = r.position();
        let (item, count) = r.item().unwrap_or((0, 0));
        let flags = r.on_ground() as u32 | (r.boosting() as u32) << 1 | (r.hit() as u32) << 2 | (r.human() as u32) << 3;
        for (k, v) in [1, p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), r.speed().to_bits(), r.lap(), r.checkpoint(), r.place(), r.finished() as u32, item, count, flags, r.progress().to_bits(), r.character(), r.vehicle(), 0].into_iter().enumerate() { put(base + k as u32, v); }
    }
    put(0, abi::MAGIC_TELEMETRY);
}
fn place_at_go() {
    if !mkw::race::active() { unsafe { AT_GO = [None; 12] } return; }
    if !mkw::race::started() { return; }
    for i in 0..12 {
        if let Some(n) = unsafe { AT_GO[i].take() } && let Some(r) = mkw::racer::get(i) { r.place_at_checkpoint(n as usize); }
    }
}
fn mailbox() {
    command();
    if control(ctl::LOAD_SEQ) != control(ctl::LOADED_SEQ) && ready() { load(); }
}
fn time_base() -> u32 {
    let t: u32;
    unsafe { core::arch::asm!("mftb {0}", out(reg) t) };
    t
}

/// Once a frame, just before the finished picture is copied to the screen.
pub extern "C" fn frame() {
    if unsafe { BASE } == 0 { init(); }
    // the game stands still here while frozen; the screen keeps the last picture
    while control(ctl::FROZEN) != 0 { mailbox(); }
    mailbox();
    let wait = unsafe { SLOW } * 1_012_500;
    let start = time_base();
    while time_base().wrapping_sub(start) < wait {}
    set_control(ctl::FRAMES, control(ctl::FRAMES).wrapping_add(1));
    if let Some(image) = unsafe { IMAGE } {
        let run = image.frame;
        guard::run(mkw::host::LIBRARY, || run());
    }
    place_at_go();
    telemetry();
    report::draw_banner();
    unsafe {
        if STEPS > 0 {
            STEPS -= 1;
            if STEPS == 0 { set_control(ctl::FROZEN, 1); }
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let (file, line) = info.location().map_or(("", 0), |l| (l.file(), l.line()));
    report::fatal(format_args!("The mod loader itself failed: {} at {file}:{line}", info.message()))
}
