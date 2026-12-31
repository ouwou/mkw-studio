//! The part of a compiled set of mods that talks to the resident code. Mods don't use this directly.
use crate::{boxed::Box, format, string::String, vec::Vec};
use core::{any::TypeId, fmt::Write, marker::PhantomData};

use crate::{Hit, Item, Keep, Mod, abi::{self, Env, HookFn, Regs, ctl}, events::{Event, Watch}, input::{self, Input}, mem, places, racer::{self, Damage, Racer}, tune};

static mut ENV: *const Env = core::ptr::null();
fn env() -> &'static Env { unsafe { &*ENV } }
/// The resident code uses the library too and has to say where it is itself.
pub fn set_env(e: *const Env) { unsafe { ENV = e } }
pub(crate) fn base() -> u32 { env().base }

/// A short text on the stack.
pub struct Text { buf: [u8; 256], len: usize, cut: bool }
impl Text {
    pub fn new(args: core::fmt::Arguments) -> Self { let mut t = Text { buf: [0; 256], len: 0, cut: false }; _ = t.write_fmt(args); t }
    pub fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
}
impl Write for Text {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let mut n = s.len().min(self.buf.len() - self.len);
        while !s.is_char_boundary(n) { n -= 1; }
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        self.cut |= n < s.len();
        Ok(())
    }
}
pub fn log(args: core::fmt::Arguments) {
    let t = Text::new(args);
    if t.cut { let s = format!("{args}"); return (env().log)(s.as_ptr(), s.len() as u32); }
    (env().log)(t.buf.as_ptr(), t.len as u32);
}
pub fn hook(at: u32, f: HookFn, user: u32) -> bool { (env().hook)(at, f, user) != 0 }
pub fn unhook(at: u32) { (env().unhook)(at) }
/// The mod that is running.
pub fn who() -> u32 { (env().who)() }
pub fn who_name() -> &'static str { slot(who()).as_ref().map_or("", |l| l.name) }
/// Does something that may take the console longer than a mod is given.
pub fn unhurried<T>(f: impl FnOnce() -> T) -> T { (env().clock)(0); let r = f(); (env().clock)(1); r }
/// Makes the console see changed instructions.
pub fn code_changed(at: u32, len: u32) {
    let call = |to: u32| { let f: extern "C" fn(u32, u32) = unsafe { core::mem::transmute(to) }; f(at, len) };
    call(places::dc_flush());
    call(places::ic_invalidate());
}
pub fn panicked(info: &core::panic::PanicInfo) -> ! {
    let mut t = Text::new(format_args!("{}", info.message()));
    if t.buf.starts_with(b"memory allocation of") { t = Text::new(format_args!("out of memory: Vec, String, tasks and pictures made in code share {} KB; does one of them grow every frame?", abi::HEAP_SIZE >> 10)); }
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
    fn kind(&self) -> TypeId;
    fn load(&mut self);
    fn unload(&mut self);
    fn frame(&mut self);
    fn racing(&mut self);
    fn draw(&mut self);
    fn overlay(&mut self);
    fn event(&mut self, e: Event);
    fn allow_hit(&mut self, who: Racer, h: Hit) -> bool;
    fn choose_item(&mut self, who: Racer, i: Item) -> Item;
    fn controls(&mut self, who: Racer, i: &mut Input);
}
impl<T: Mod> Dyn for T {
    fn kind(&self) -> TypeId { TypeId::of::<T>() }
    fn load(&mut self) { Mod::load(self) }
    fn unload(&mut self) { Mod::unload(self) }
    fn frame(&mut self) { Mod::frame(self) }
    fn racing(&mut self) { Mod::racing(self) }
    fn draw(&mut self) { Mod::draw(self) }
    fn overlay(&mut self) { Mod::overlay(self) }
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
            Event::Hit(r, h) => self.hit(r, h),
            Event::Boost(r) => self.boost(r),
            Event::Trick(r) => self.trick(r),
            Event::Land(r, s) => self.land(r, s),
            Event::Fall(r) => self.fall(r),
            Event::Effect(e, who, from, v) => self.effect(e, who, from, v),
        }
    }
    fn allow_hit(&mut self, who: Racer, h: Hit) -> bool { Mod::allow_hit(self, who, h) }
    fn choose_item(&mut self, who: Racer, i: Item) -> Item { Mod::choose_item(self, who, i) }
    fn controls(&mut self, who: Racer, i: &mut Input) { Mod::controls(self, who, i) }
}
pub struct Entry { pub name: &'static str, pub make: fn() -> (Box<dyn Dyn>, Bytes) }
/// The bytes of a mod that are kept across a reload, and the fingerprint of their layout.
#[derive(Clone, Copy)]
pub struct Bytes { pub at: *mut u8, pub len: usize, pub layout: u32 }
const NOTHING: Bytes = Bytes { at: core::ptr::null_mut(), len: 0, layout: 0 };

/// Finds out by itself whether a mod can be kept: a method on the thing itself is found before one on a reference to it.
pub struct Which<T>(pub PhantomData<T>);
pub trait Kept { fn entry(&self, name: &'static str) -> Entry; }
pub trait Fresh { fn entry(&self, name: &'static str) -> Entry; }
impl<T: Mod + Keep> Kept for Which<T> {
    fn entry(&self, name: &'static str) -> Entry {
        Entry { name, make: || {
            let mut b = Box::new(T::default());
            let kept = Bytes { at: (&raw mut *b).cast(), len: size_of::<T>(), layout: T::LAYOUT };
            (b, kept)
        } }
    }
}
impl<T: Mod> Fresh for &Which<T> { fn entry(&self, name: &'static str) -> Entry { Entry { name, make: || (Box::new(T::default()), NOTHING) } } }
pub const fn a_mod<T: Mod>() {}

/// `busy` while it runs; `deaf` has a bit for each question it doesn't answer.
struct Loaded { name: &'static str, m: Box<dyn Dyn>, kept: Bytes, busy: bool, deaf: u32 }
static mut MODS: [Option<Loaded>; ctl::MAX_MODS as usize] = [const { None }; ctl::MAX_MODS as usize];
static mut WATCH: Watch = Watch::new();
/// The mod number the library itself runs under.
pub const LIBRARY: u32 = ctl::MAX_MODS;
fn slot(id: u32) -> &'static mut Option<Loaded> { static mut NONE: Option<Loaded> = None; unsafe { if id < ctl::MAX_MODS { &mut *&raw mut MODS[id as usize] } else { &mut *&raw mut NONE } } }

/// Runs `f` as mod `id`. False when it failed, now or earlier.
pub fn guarded<F: FnMut()>(id: u32, mut f: F) -> bool {
    extern "C" fn call<F: FnMut()>(p: *mut u8) { unsafe { (*p.cast::<F>())() } }
    (env().guard)(id, call::<F>, (&raw mut f).cast()) == 0
}
/// Calls every mod that hasn't failed and isn't in the middle of something.
fn each_with(deaf: u32, mut f: impl FnMut(&mut dyn Dyn)) {
    for i in 0..ctl::MAX_MODS {
        let Some(l) = slot(i) else { continue };
        if l.busy || l.deaf & deaf != 0 { continue; }
        l.busy = true;
        // one that fails stays busy, and nothing calls it again
        if guarded(i, || f(&mut *l.m)) { l.busy = false; }
    }
}
fn each(f: impl FnMut(&mut dyn Dyn)) { each_with(0, f) }
/// For a hook that wants its mod.
pub fn with_mod<T: Mod>(f: impl FnOnce(&mut T)) {
    let Some(l) = slot(who()) else { return };
    if l.busy || l.m.kind() != TypeId::of::<T>() { return; }
    l.busy = true;
    f(unsafe { &mut *(&raw mut *l.m).cast::<T>() });
    l.busy = false;
}

/// Kept values lie one after another: name hash, layout, length, bytes.
fn state() -> (u32, u32) { (base() + abi::STATE, abi::STATE_SIZE) }
/// Stands where a name would for the numbers of `tune!` that were turned.
const TUNES: u32 = 0x5455_4E45;
fn find_kept(name: u32, layout: u32) -> Option<(u32, u32)> {
    let (mut at, size) = state();
    let end = at + size;
    while at + 12 <= end {
        let (n, l, len) = (mem::read::<u32>(at)?, mem::read::<u32>(at + 4)?, mem::read::<u32>(at + 8)?);
        if n == 0 || len > end - at - 12 { return None; }
        if n == name { return (l == layout).then_some((at + 12, len)); }
        at += 12 + ((len + 3) & !3);
    }
    None
}
fn save_all() {
    let (mut at, size) = state();
    let end = at + size;
    let mut put = |who: &str, name: u32, layout: u32, from: *const u8, len: u32| {
        let need = 12 + ((len + 3) & !3);
        if at + need + 4 > end { return crate::log!("{who}: too much to keep"); }
        unsafe {
            mem::write(at, name); mem::write(at + 4, layout); mem::write(at + 8, len);
            core::ptr::copy_nonoverlapping(from, (at + 12) as *mut u8, len as usize);
        }
        at += need;
    };
    for l in (0..ctl::MAX_MODS).filter_map(|i| slot(i).as_ref()) { if l.kept.len > 0 { put(l.name, fingerprint(l.name, 0), l.kept.layout, l.kept.at, l.kept.len as u32); } }
    let turned: Vec<[u32; 3]> = tune::all().iter().filter_map(|t| t.turned()).collect();
    if !turned.is_empty() { put("tune!", TUNES, 0, turned.as_ptr().cast(), turned.len() as u32 * 12); }
    unsafe { mem::write(at, 0u32); }
}

/// Makes and starts the mods.
pub fn init(e: *const Env, entries: &[fn() -> Entry]) {
    set_env(e);
    unsafe { crate::heap::init((base() + abi::HEAP) as *mut u8, abi::HEAP_SIZE as usize) };
    if let Some((at, len)) = find_kept(TUNES, 0) {
        for k in 0..len / 12 { let w = |i: u32| mem::read(at + 12 * k + 4 * i).unwrap_or(0); let k = [w(0), w(1), w(2)]; tune::all().iter().for_each(|t| t.turn_back(k)); }
    }
    for (i, make_entry) in entries.iter().take(ctl::MAX_MODS as usize).enumerate() {
        let entry = make_entry();
        (env().announce)(i as u32, entry.name.as_ptr(), entry.name.len() as u32);
        let mut made = None;
        guarded(i as u32, || made = Some((entry.make)()));
        let Some((m, kept)) = made else { continue };
        if kept.len > 0 && let Some((from, _)) = find_kept(fingerprint(entry.name, 0), kept.layout).filter(|f| f.1 as usize == kept.len) {
            unsafe { core::ptr::copy_nonoverlapping(from as *const u8, kept.at, kept.len) };
        }
        *slot(i as u32) = Some(Loaded { name: entry.name, m, kept, busy: false, deaf: 0 });
    }
    for (at, f) in [(places::set_damage(), before_damage as HookFn), (places::set_item(), before_item), (places::follow_controls(), before_controls), (places::world_drawn(), before_display)] { hook(at, f, 0); }
    each(|m| m.load());
}
pub fn frame() {
    crate::time::tick();
    crate::held::tick();
    crate::draw::begin_frame();
    let mut events = Vec::new();
    guarded(LIBRARY, || unsafe { (*&raw mut WATCH).look(|e| events.push(e)) });
    for e in &events {
        match e {
            Event::RaceStart => crate::track::forget(),
            // the tasks of a race are gone before the mods hear that it's over
            Event::RaceEnd => { crate::track::forget(); crate::task::race_over() }
            _ => {}
        }
        each(|m| m.event(*e));
    }
    hand_out();
    each(|m| m.frame());
    if crate::race::started() && !crate::race::paused() { each(|m| m.racing()); }
    crate::task::go_on();
    // in a race that was done when the world was, except where the game draws it some other way
    if !unsafe { core::mem::take(&mut *&raw mut DRAWN) } { each(|m| m.draw()); }
    each(|m| m.overlay());
    guarded(LIBRARY, || { crate::draw::announced(); show_watches() });
    crate::draw::end_frame();
    guarded(LIBRARY, || crate::save::write_changes(false));
}
/// Whether the mods have drawn in this frame already.
static mut DRAWN: bool = false;
/// The world is drawn, the game's own display isn't yet: what stands in the world is hidden by the right things only now, as the
/// display leaves its own mark on what is in front of what.
extern "C" fn before_display(r: *mut Regs, _: u32) {
    // with several players on the screen, once the last one's part is there
    let part = mem::pointer(unsafe { (*r).r[3] } + 0x10).and_then(|s| mem::read::<u32>(s + 0x68)).unwrap_or(0) as usize;
    if part + 1 < racer::players().count() { return; }
    // not before the mods have heard of the race
    if !unsafe { (*&raw const WATCH).in_race() } { return; }
    unsafe { DRAWN = true }
    crate::draw::begin_frame();
    each(|m| m.draw());
    crate::draw::end_frame();
}
pub fn unload() {
    each(|m| m.unload());
    guarded(LIBRARY, || crate::save::write_changes(true));
    save_all();
}

// What mods can decide. The library's own hooks ask them.

pub const ALLOW_HIT: u32 = 1;
pub const CHOOSE_ITEM: u32 = 2;
pub const CONTROLS: u32 = 4;
/// A mod that hasn't written the function for a question isn't asked again.
pub fn no_answer(question: u32) { if let Some(l) = slot(who()) { l.deaf |= question; } }
static mut HITS: [Hit; 12] = [Hit { how: Damage::Banana, by: None }; 12];
static mut NOBODY: bool = false;
/// What just happened to a racer who is reeling.
pub(crate) fn last_hit(r: Racer) -> Hit { unsafe { HITS[r] } }
pub(crate) fn by_nobody<T>(f: impl FnOnce() -> T) -> T { unsafe { NOBODY = true; let r = f(); NOBODY = false; r } }

extern "C" fn before_damage(r: *mut Regs, _: u32) {
    let r = unsafe { &mut *r };
    let (Some(who), Some(how)) = (racer::all().find(|x| x.pointers().and_then(|p| mem::pointer(p + 0x2C)) == Some(r.arg(0))), Damage::ALL.get(r.arg(1) as usize)) else { return };
    let hit = Hit { how: *how, by: if unsafe { NOBODY } { None } else { racer::get(r.arg(5) as usize) } };
    let mut yes = true;
    each_with(ALLOW_HIT, |m| yes &= m.allow_hit(who, hit));
    // the last one that went through; while someone reels, further ones change nothing
    if !yes { r.leave(0) } else if !who.reeling() { unsafe { HITS[who] = hit } }
}
/// New items can't pass through the game's own function; they're put in hand at the end of the frame.
static mut INSTEAD: [Option<Item>; 12] = [None; 12];
extern "C" fn before_item(r: *mut Regs, _: u32) {
    let r = unsafe { &mut *r };
    let Some(who) = mem::pointer(r.arg(0)).and_then(|i| mem::read::<u8>(i + 0x18)).and_then(|i| racer::get(i as usize)) else { return };
    let drawn = Item(r.arg(1));
    let mut item = drawn;
    each_with(CHOOSE_ITEM, |m| item = m.choose_item(who, item));
    if item == drawn { return; }
    if item.0 < 19 { r.set_arg(1, item.0) } else { unsafe { INSTEAD[who] = Some(item) } }
}
fn hand_out() { for i in 0..12 { if let Some(item) = unsafe { INSTEAD[i].take() } && let Some(r) = racer::get(i) { if item == Item::NONE { r.take() } else { r.give(item, 1) } } } }
extern "C" fn before_controls(r: *mut Regs, _: u32) {
    // nearly always nobody wants to know
    if (0..ctl::MAX_MODS).filter_map(|i| slot(i).as_ref()).all(|l| l.busy || l.deaf & CONTROLS != 0) { return; }
    let status = unsafe { (*r).arg(0) };
    let Some((who, pad)) = racer::all().find(|x| x.status() == Some(status)).and_then(|x| Some((x, x.pad()?))) else { return };
    let was = input::of(pad);
    let mut now = was;
    each_with(CONTROLS, |m| m.controls(who, &mut now));
    if now != was { input::put(pad, now); }
}

static mut WATCHED: String = String::new();
/// Adds a value to what is shown in this frame.
pub fn watch<T: core::fmt::Debug + ?Sized>(name: &str, value: &T) {
    let all = unsafe { &mut *&raw mut WATCHED };
    // two digits behind the point are enough, but the same wish would cut `true` to `tr`
    let long = format!("{value:?}");
    let short = if long.contains('.') && !long.contains("true") && !long.contains("false") { format!("{value:.2?}") } else { long };
    _ = writeln!(all, "{name}\t{short}");
}
fn show_watches() {
    let all = unsafe { &mut *&raw mut WATCHED };
    let at = base() + abi::WATCHES;
    let mut n = all.len().min(abi::WATCHES_SIZE as usize - 4);
    while !all.is_char_boundary(n) { n -= 1; }
    unsafe {
        core::ptr::copy_nonoverlapping(all.as_ptr(), (at + 4) as *mut u8, n);
        mem::write(at, n as u32);
    }
    for (i, l) in all.lines().enumerate() { let (name, value) = l.split_once('\t').unwrap_or((l, "")); crate::draw::text(24., 90. + 20. * i as f32, format_args!("{name}  {value}")).size(15.); }
    all.clear();
}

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
