//! The part of a compiled set of mods that talks to the resident code. Mods don't use this directly.
use crate::boxed::Box;
use core::fmt::Write;

use crate::{Keep, Mod, abi::{self, Env, HookFn}, events::{Event, Watch}, mem, places, racer::Racer};

static mut ENV: *const Env = core::ptr::null();
fn env() -> &'static Env { unsafe { &*ENV } }
/// The resident code uses the library too and has to say where it is itself.
pub fn set_env(e: *const Env) { unsafe { ENV = e } }

/// A short text on the stack.
pub struct Text { buf: [u8; 256], len: usize }
impl Text {
    pub fn new(args: core::fmt::Arguments) -> Self { let mut t = Text { buf: [0; 256], len: 0 }; _ = t.write_fmt(args); t }
    pub fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
}
impl Write for Text {
    // too long is cut short, never an error
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let mut n = s.len().min(self.buf.len() - self.len);
        while !s.is_char_boundary(n) { n -= 1; }
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}
pub fn log(args: core::fmt::Arguments) {
    let t = Text::new(args);
    (env().log)(t.buf.as_ptr(), t.len as u32);
}
pub fn hook(at: u32, f: HookFn, user: u32) -> bool { (env().hook)(at, f, user) != 0 }
pub fn unhook(at: u32) { (env().unhook)(at) }
/// Makes the console see changed instructions.
pub fn code_changed(at: u32, len: u32) {
    let call = |to: u32| { let f: extern "C" fn(u32, u32) = unsafe { core::mem::transmute(to) }; f(at, len) };
    call(places::dc_flush());
    call(places::ic_invalidate());
}
pub fn panicked(info: &core::panic::PanicInfo) -> ! {
    let t = Text::new(format_args!("{}", info.message()));
    let (file, line) = info.location().map_or(("", 0), |l| (l.file(), l.line()));
    (env().fail)(t.buf.as_ptr(), t.len as u32, file.as_ptr(), file.len() as u32, line)
}

pub const fn fingerprint(fields: &str, size: usize) -> u32 {
    let b = fields.as_bytes();
    let mut h = 0x811C_9DC5 ^ size as u32;
    let mut i = 0;
    while i < b.len() { h = (h ^ b[i] as u32).wrapping_mul(0x0100_0193); i += 1; }
    h
}

/// A mod as the list of mods has it.
pub trait Dyn {
    fn load(&mut self);
    fn unload(&mut self);
    fn frame(&mut self);
    fn draw(&mut self);
    fn event(&mut self, e: Event);
}
impl<T: Mod> Dyn for T {
    fn load(&mut self) { Mod::load(self) }
    fn unload(&mut self) { Mod::unload(self) }
    fn frame(&mut self) { Mod::frame(self) }
    fn draw(&mut self) { Mod::draw(self) }
    fn event(&mut self, e: Event) {
        match e {
            Event::RaceStart => self.race_start(),
            Event::Go => self.go(),
            Event::RaceEnd => self.race_end(),
            Event::Lap(r, n) => self.lap(r, n),
            Event::Checkpoint(r, n) => self.checkpoint(r, n),
            Event::Finish(r) => self.finish(r),
            Event::Place(r, a, b) => self.place_changed(r, a, b),
            Event::Item(r, k, n) => self.item(r, k, n),
            Event::ItemUsed(r, k) => self.item_used(r, k),
            Event::Hit(r) => self.hit(r),
            Event::Boost(r) => self.boost(r),
            Event::Effect(e, who, from, v) => self.effect(e, who, from, v),
        }
    }
}
pub struct Entry {
    pub name: &'static str,
    pub make: fn() -> (Box<dyn Dyn>, Kept),
}
/// The bytes of a mod that are kept across a reload, and the fingerprint of their layout.
#[derive(Clone, Copy)]
pub struct Kept { pub at: *mut u8, pub len: usize, pub layout: u32 }
const NOTHING: Kept = Kept { at: core::ptr::null_mut(), len: 0, layout: 0 };

pub fn entry<T: Mod>(name: &'static str) -> Entry { Entry { name, make: || (Box::new(T::default()), NOTHING) } }
pub fn entry_keeping<T: Mod + Keep>(name: &'static str) -> Entry {
    Entry { name, make: || {
        let mut b = Box::new(T::default());
        let kept = Kept { at: (&raw mut *b).cast(), len: size_of::<T>(), layout: T::LAYOUT };
        (b, kept)
    } }
}

struct Loaded { name: &'static str, m: Box<dyn Dyn>, kept: Kept }
static mut MODS: [Option<Loaded>; abi::ctl::MAX_MODS as usize] = [const { None }; abi::ctl::MAX_MODS as usize];
static mut WATCH: Watch = Watch::new();

/// Runs `f` as mod `id`. False when it failed, now or earlier.
pub fn guarded<F: FnMut()>(id: u32, mut f: F) -> bool {
    extern "C" fn call<F: FnMut()>(p: *mut u8) { unsafe { (*p.cast::<F>())() } }
    (env().guard)(id, call::<F>, (&raw mut f).cast()) == 0
}
/// Calls every mod that hasn't failed.
fn each(mut f: impl FnMut(&mut dyn Dyn)) {
    for (i, slot) in unsafe { MODS.iter_mut() }.enumerate() {
        if let Some(l) = slot { guarded(i as u32, || f(&mut *l.m)); }
    }
}
/// The mod number the library itself runs under.
pub const LIBRARY: u32 = abi::ctl::MAX_MODS;

/// Kept values lie one after another: name hash, layout, length, bytes.
fn state() -> (u32, u32) { (env().base + abi::STATE, abi::STATE_SIZE) }
fn hash(name: &str) -> u32 { fingerprint(name, 0) }
fn find_kept(name: &str, k: Kept) -> Option<u32> {
    let (mut at, size) = state();
    let end = at + size;
    while at + 12 <= end {
        let (n, layout, len) = (mem::read::<u32>(at)?, mem::read::<u32>(at + 4)?, mem::read::<u32>(at + 8)?);
        if n == 0 || len > end - at - 12 { return None; }
        if n == hash(name) { return (layout == k.layout && len as usize == k.len).then_some(at + 12); }
        at += 12 + ((len + 3) & !3);
    }
    None
}
fn save_all() {
    let (mut at, size) = state();
    let end = at + size;
    for l in unsafe { MODS.iter() }.flatten() {
        let k = l.kept;
        if k.len == 0 { continue; }
        let need = 12 + ((k.len as u32 + 3) & !3);
        if at + need + 4 > end { crate::log!("{}: too much to keep", l.name); continue; }
        unsafe {
            mem::write(at, hash(l.name)); mem::write(at + 4, k.layout); mem::write(at + 8, k.len as u32);
            core::ptr::copy_nonoverlapping(k.at, (at + 12) as *mut u8, k.len);
        }
        at += need;
    }
    unsafe { mem::write(at, 0u32); }
}

/// Makes and starts the mods.
pub fn init(e: *const Env, entries: &[fn() -> Entry]) {
    set_env(e);
    unsafe { crate::heap::init((env().base + abi::HEAP) as *mut u8, abi::HEAP_SIZE as usize) };
    for (i, make_entry) in entries.iter().take(abi::ctl::MAX_MODS as usize).enumerate() {
        let entry = make_entry();
        (env().announce)(i as u32, entry.name.as_ptr(), entry.name.len() as u32);
        let mut made = None;
        guarded(i as u32, || made = Some((entry.make)()));
        let Some((m, kept)) = made else { continue };
        if kept.len > 0 && let Some(from) = find_kept(entry.name, kept) {
            unsafe { core::ptr::copy_nonoverlapping(from as *const u8, kept.at, kept.len) };
        }
        unsafe { MODS[i] = Some(Loaded { name: entry.name, m, kept }) };
    }
    each(|m| m.load());
}
pub fn frame() {
    crate::held::tick();
    crate::draw::new_frame();
    each(|m| m.frame());
    let mut events: [Option<Event>; 64] = [None; 64];
    let mut n = 0;
    guarded(LIBRARY, || unsafe { WATCH.look(|e| if n < events.len() { events[n] = Some(e); n += 1; }) });
    for e in events.iter().take(n).flatten() { each(|m| m.event(*e)); }
    each(|m| m.draw());
}
pub fn unload() {
    each(|m| m.unload());
    save_all();
}
/// Stands for a racer in messages from the resident code.
pub fn racer(i: usize) -> Racer { Racer(i) }

/// Puts the mods of these crates into one program. The studio writes this.
#[macro_export]
macro_rules! image {
    ($($m:ident),*) => {
        #[global_allocator]
        static HEAP: $crate::heap::Heap = $crate::heap::Heap;
        #[panic_handler]
        fn panic(info: &::core::panic::PanicInfo) -> ! { $crate::host::panicked(info) }
        #[unsafe(no_mangle)]
        extern "C" fn rust_eh_personality() {}
        extern "C" fn init(env: *const $crate::abi::Env) { $crate::host::init(env, &[$($m::mkw_entry),*]) }
        extern "C" fn frame() { $crate::host::frame() }
        extern "C" fn unload() { $crate::host::unload() }
        #[used]
        #[unsafe(no_mangle)]
        #[unsafe(link_section = ".header")]
        static MKW_IMAGE: $crate::abi::Image = $crate::abi::Image { magic: $crate::abi::MAGIC_IMAGE, abi: $crate::abi::ABI, init, frame, unload };
    };
}
