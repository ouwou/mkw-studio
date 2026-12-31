//! What goes wrong and what is said about it: panics, faults, calls that take too long, the crash record the
//! studio reads, the message on screen and the log.
use core::fmt::Write;

use crate::{base, control, guard, set_control};
use mkw::abi::{self, crash, ctl};
use mkw::{draw::{self, Color}, host::Text, mem, places, tiny};

/// The console's saved registers, as its exception handlers have them.
#[repr(C)]
pub struct Context { gpr: [u32; 32], cr: u32, lr: u32, ctr: u32, xer: u32, fpr: [u64; 32], fpscr: [u32; 2], srr0: u32, srr1: u32 }
type ErrorHandler = extern "C" fn(u16, *mut Context, u32, u32);
type AlarmHandler = extern "C" fn(*mut u8, *mut Context);

#[repr(C, align(8))]
struct Alarm([u8; 0x30]);
static mut ALARM: Alarm = Alarm([0; 0x30]);
static mut BANNER: ([u8; 384], usize, u32) = ([0; 384], 0, 0);
static mut WAITED: u32 = 0;

unsafe fn game<F: Copy>(at: u32) -> F { unsafe { core::mem::transmute_copy(&at) } }

pub fn init() {
    unsafe {
        let create: extern "C" fn(*mut Alarm) = game(places::create_alarm());
        create(&raw mut ALARM);
        let set: extern "C" fn(u32, ErrorHandler) -> u32 = game(places::set_error_handler());
        // data fault, instruction fault, alignment, illegal instruction or trap
        for kind in [2, 3, 5, 6] { set(kind, fault); }
    }
}
/// Gives the running call its time.
pub fn arm() { unsafe { WAITED = 0 }; alarm_in(control(ctl::BUDGET).clamp(5, 5000)); }
fn alarm_in(ms: u32) {
    disarm();
    let set: extern "C" fn(*mut Alarm, i64, AlarmHandler) = unsafe { game(places::set_alarm()) };
    // the console's clock ticks 60,750 times a millisecond
    set(&raw mut ALARM, ms as i64 * 60_750, too_slow);
}
pub fn disarm() {
    let cancel: extern "C" fn(*mut Alarm) = unsafe { game(places::cancel_alarm()) };
    cancel(&raw mut ALARM);
}
fn in_mods(pc: u32) -> bool { pc >= base() + abi::IMAGE && pc < base() + abi::IMAGE + abi::IMAGE_SIZE }

extern "C" fn too_slow(_: *mut u8, context: *mut Context) {
    let c = unsafe { &mut *context };
    let Some((id, saved)) = guard::current() else { return };
    // while the game's own code or another thread runs, wait a moment, so nothing of the game is left half done
    if !guard::on_mod_stack(c.gpr[1]) || !in_mods(c.srr0) && unsafe { WAITED < 200 } {
        unsafe { WAITED += 1 };
        return alarm_in(1);
    }
    let text = Text::new(format_args!("took longer than {} ms and was stopped (an endless loop?)", control(ctl::BUDGET)));
    record(crash::TOO_SLOW, id, 0, Some(c), 0, 0, text.as_str(), "", 0);
    redirect(c, saved);
}
/// Makes the interrupted code go on at the end of the guarded call instead.
fn redirect(c: &mut Context, saved: *mut guard::Saved) {
    c.gpr[3] = saved as u32;
    c.srr0 = guard::mkw_guard_fail as *const () as u32;
}
extern "C" fn fault(kind: u16, context: *mut Context, dsisr: u32, dar: u32) {
    let c = unsafe { &mut *context };
    let trap = mem::read::<u32>(c.srr0).is_some_and(|w| w >> 26 == 3);
    let what = match kind {
        2 => "read or wrote a bad address",
        3 => "jumped to a bad address",
        5 => "used a badly aligned address",
        _ if trap => "ran out of stack (recursion that doesn't end?)",
        _ => "ran a broken instruction",
    };
    if let Some((id, saved)) = guard::current() && guard::on_mod_stack(c.gpr[1]) {
        let text = if kind == 2 || kind == 5 { Text::new(format_args!("{what}: {dar:#010x}")) } else { Text::new(format_args!("{what}")) };
        record(if trap { crash::STACK } else { crash::EXCEPTION_IN_MOD }, id, kind as u32, Some(c), dsisr, dar, text.as_str(), "", 0);
        return redirect(c, saved);
    }
    let text = Text::new(format_args!("The game {what}: address {dar:#010x}, code {:#010x}", c.srr0));
    record(crash::GAME, mkw::host::LIBRARY, kind as u32, Some(c), dsisr, dar, text.as_str(), "", 0);
    let mut trace = Text::new(format_args!("{}\n\nPC {:08X}  LR {:08X}\n", text.as_str(), c.srr0, c.lr));
    let mut sp = c.gpr[1];
    for _ in 0..8 {
        let (Some(next), Some(lr)) = (mem::read::<u32>(sp), mem::read::<u32>(sp.wrapping_add(4))) else { break };
        trace = Text::new(format_args!("{}{lr:08X}\n", trace.as_str()));
        if next <= sp { break; }
        sp = next;
    }
    fatal(format_args!("{}", trace.as_str()))
}
pub extern "C" fn fail(message: *const u8, len: u32, file: *const u8, file_len: u32, line: u32) -> ! {
    let text = |p: *const u8, n: u32| core::str::from_utf8(unsafe { core::slice::from_raw_parts(p, n as usize) }).unwrap_or("?");
    let Some((id, saved)) = guard::current() else { fatal(format_args!("{}", text(message, len))) };
    record(crash::PANIC, id, 0, None, 0, 0, text(message, len), text(file, file_len), line);
    unsafe { guard::mkw_guard_fail(saved) }
}

fn put(at: u32, v: u32) { unsafe { ((base() + abi::CRASH + at) as *mut u32).write_volatile(v) } }
fn put_str(at: u32, size: u32, s: &str) {
    for i in 0..size { unsafe { ((base() + abi::CRASH + at + i) as *mut u8).write_volatile(if i + 1 < size { s.as_bytes().get(i as usize).copied().unwrap_or(0) } else { 0 }) } }
}
#[allow(clippy::too_many_arguments)]
fn record(kind: u32, id: u32, exception: u32, c: Option<&Context>, dsisr: u32, dar: u32, message: &str, file: &str, line: u32) {
    let seq = control(ctl::CRASHES) + 1;
    put(crash::MAGIC, abi::MAGIC_CRASH);
    put(crash::KIND, kind);
    put(crash::MOD, id);
    put(crash::EXCEPTION, exception);
    put(crash::DSISR, dsisr);
    put(crash::DAR, dar);
    put(crash::LINE, line);
    put_str(crash::NAME, ctl::NAME_SIZE, crate::name_of(id));
    put_str(crash::MESSAGE, crash::MESSAGE_SIZE, message);
    // the compiler writes paths the way this computer does; the screen's font has no backslash
    let mut slashed = [0u8; 128];
    let n = file.len().min(127);
    for (to, from) in slashed.iter_mut().zip(file.bytes()) { *to = if from == b'\\' { b'/' } else { from }; }
    // a panic raised inside Rust's own library names a file the author doesn't have
    let file = core::str::from_utf8(&slashed[..n]).ok().filter(|f| !f.starts_with("/rustc/")).unwrap_or("");
    put_str(crash::FILE, crash::FILE_SIZE, file);
    let (pc, lr, mut sp) = match c {
        Some(c) => (c.srr0, c.lr, c.gpr[1]),
        None => {
            let sp: u32;
            unsafe { core::arch::asm!("mr {0}, 1", out(reg) sp) };
            (0, 0, sp)
        }
    };
    put(crash::PC, pc);
    put(crash::LR, lr);
    for i in 0..32 { put(crash::GPR + 4 * i, c.map_or(0, |c| c.gpr[i as usize])); }
    let mut n = 0;
    while n < crash::TRACE_COUNT {
        let Some(next) = mem::read::<u32>(sp) else { break };
        if next <= sp { break; }
        let Some(back) = mem::read::<u32>(next + 4) else { break };
        put(crash::TRACE + 4 * n, back);
        n += 1;
        sp = next;
    }
    while n < crash::TRACE_COUNT { put(crash::TRACE + 4 * n, 0); n += 1; }
    put(crash::SEQ, seq);
    set_control(ctl::CRASHES, seq);

    let place = if file.is_empty() { Text::new(format_args!("")) } else { Text::new(format_args!("\n{file}:{line}")) };
    let banner = Text::new(format_args!("MOD {} STOPPED\n{message}{}", crate::name_of(id), place.as_str()));
    let b = banner.as_str().as_bytes();
    unsafe {
        BANNER.0[..b.len()].copy_from_slice(b);
        BANNER.1 = b.len();
        BANNER.2 = 600;
    }
    log_line(crate::name_of(id), format_args!("stopped: {message} {}", place.as_str().trim_start()));
}
pub fn clear_banner() { unsafe { BANNER.2 = 0 } }
pub fn draw_banner() {
    let (bytes, len, left) = unsafe { (&BANNER.0, BANNER.1, BANNER.2) };
    if left == 0 { return; }
    unsafe { BANNER.2 -= 1 };
    draw::begin_frame();
    let size = 16.;
    let columns = ((draw::width() - 60.) / (size * 5. / 7.)) as usize;
    let text = core::str::from_utf8(&bytes[..len]).unwrap_or("");
    let lines = || text.split('\n').flat_map(|l| l.as_bytes().chunks(columns.max(10)));
    draw::rect(20., 20., draw::width() - 40., 16. + 22. * lines().count() as f32, Color(0x8A_1C_20_E8));
    for (i, l) in lines().enumerate() {
        tiny::text(30., 30. + 22. * i as f32, size, Color::WHITE, core::str::from_utf8(l).unwrap_or(""));
    }
}

fn log_line(name: &str, args: core::fmt::Arguments) {
    struct Ring(u32);
    impl Write for Ring {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            for b in s.bytes() {
                unsafe { ((base() + abi::LOG + self.0 % abi::LOG_SIZE) as *mut u8).write_volatile(b) };
                self.0 = self.0.wrapping_add(1);
            }
            Ok(())
        }
    }
    guard::alone(|| {
        let mut r = Ring(control(ctl::LOG_WRITTEN));
        _ = writeln!(r, "[{}] {name}: {args}", control(ctl::FRAMES));
        set_control(ctl::LOG_WRITTEN, r.0);
    });
}
pub extern "C" fn log_bytes(text: *const u8, len: u32) {
    let s = core::str::from_utf8(unsafe { core::slice::from_raw_parts(text, len as usize) }).unwrap_or("(not text)");
    let id = guard::current().map_or(mkw::host::LIBRARY, |x| x.0);
    log_line(crate::name_of(id), format_args!("{s}"));
}
/// Stops the console with the text on screen.
pub fn fatal(args: core::fmt::Arguments) -> ! {
    disarm();
    let mut text = [0u8; 256];
    let t = Text::new(args);
    let n = t.as_str().len().min(255);
    text[..n].copy_from_slice(&t.as_str().as_bytes()[..n]);
    let (white, dark) = (0xFFFF_FFFFu32, 0x0000_40FFu32);
    let f: extern "C" fn(*const u32, *const u32, *const u8) -> ! = unsafe { game(places::fatal()) };
    f(&white, &dark, text.as_ptr())
}
