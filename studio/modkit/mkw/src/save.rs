//! Keeping things after the game is switched off: best scores, what was unlocked. They lie beside the game's own save, each mod's
//! apart from the others'.
//!
//! ```ignore
//! let best: u32 = save::load("best").unwrap_or(0);
//! save::store("best", &score);
//! ```
//!
//! Anything [`keep!`](crate::keep) makes can be stored, and numbers, `bool`, places, and arrays of these. Reading and writing the
//! console's memory takes a moment, so what is stored is written when no race is running: at its end, in a menu, or on pause.
use crate::{Keep, format, host, places, race, raw, vec, vec::Vec};

const FILE: &[u8] = b"mkwmods.bin\0";
const MAGIC: u32 = 0x4D4B_5753;
/// What's in the file: name, layout, length, bytes; one after another. Nothing before it has been read.
static mut ALL: Option<Vec<Entry>> = None;
static mut CHANGED: bool = false;
struct Entry { name: u32, layout: u32, bytes: Vec<u8> }

#[repr(C, align(32))]
struct Info([u32; 40]);
#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct Line([u8; 32]);
fn open(way: u8) -> Option<Info> {
    let mut i = Info([0; 40]);
    let f: extern "C" fn(*const u8, *mut Info, u8) -> i32 = unsafe { raw::function(places::nand_open()) };
    (f(FILE.as_ptr(), &mut i, way) == 0).then_some(i)
}
fn close(mut i: Info) { let f: extern "C" fn(*mut Info) -> i32 = unsafe { raw::function(places::nand_close()) }; f(&mut i); }
fn bytes(l: &[Line]) -> &[u8] { unsafe { core::slice::from_raw_parts(l.as_ptr().cast(), l.len() * 32) } }
fn read() -> Option<Vec<Entry>> {
    let mut i = open(1)?;
    let mut size = 0u32;
    let f: extern "C" fn(*mut Info, *mut u32) -> i32 = unsafe { raw::function(places::nand_length()) };
    if f(&mut i, &mut size) != 0 || size > 0x2_0000 { size = 0; }
    let mut l = vec![Line([0; 32]); size.div_ceil(32) as usize];
    let f: extern "C" fn(*mut Info, *mut Line, u32) -> i32 = unsafe { raw::function(places::nand_read()) };
    let got = if size > 0 { f(&mut i, l.as_mut_ptr(), size) } else { 0 };
    close(i);
    let b = &bytes(&l)[..got.clamp(0, size as i32) as usize];
    let w = |i: usize| b.get(i..i + 4).map_or(0, |v| u32::from_be_bytes([v[0], v[1], v[2], v[3]]));
    let inside = b.get(12..12 + w(4) as usize).filter(|x| w(0) == MAGIC && sum(x) == w(8))?;
    let (mut o, mut at) = (vec![], 12);
    while at + 12 <= 12 + inside.len() {
        let n = w(at + 8) as usize;
        o.push(Entry { name: w(at), layout: w(at + 4), bytes: b.get(at + 12..at + 12 + n)?.to_vec() });
        at += 12 + n.next_multiple_of(4);
    }
    Some(o)
}
fn sum(b: &[u8]) -> u32 { b.iter().fold(0x811C_9DC5, |s: u32, b| (s ^ *b as u32).wrapping_mul(0x0100_0193)) }
fn write(all: &[Entry]) -> bool {
    let mut b = vec![0u8; 12];
    for e in all {
        for v in [e.name, e.layout, e.bytes.len() as u32] { b.extend(v.to_be_bytes()); }
        b.extend(&e.bytes);
        b.resize(b.len().next_multiple_of(4), 0);
    }
    for (i, v) in [MAGIC, b.len() as u32 - 12, sum(&b[12..])].into_iter().enumerate() { b[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes()); }
    let l: Vec<Line> = b.chunks(32).map(|c| { let mut l = Line([0; 32]); l.0[..c.len()].copy_from_slice(c); l }).collect();
    let make: extern "C" fn(*const u8, u8, u8) -> i32 = unsafe { raw::function(places::nand_create()) };
    // says no when it's there already
    make(FILE.as_ptr(), 0x3F, 0);
    let Some(mut i) = open(2) else { return false };
    let f: extern "C" fn(*mut Info, *const Line, u32) -> i32 = unsafe { raw::function(places::nand_write()) };
    let n = l.len() as u32 * 32;
    let ok = f(&mut i, l.as_ptr(), n) == n as i32;
    close(i);
    ok
}
fn all() -> &'static mut Vec<Entry> {
    unsafe {
        if ALL.is_none() {
            // the console may take longer than a mod is allowed to
            ALL = Some(host::unhurried(read).unwrap_or_default());
        }
        (*&raw mut ALL).as_mut().unwrap()
    }
}
fn name(n: &str) -> u32 { host::fingerprint(&format!("{}/{n}", host::who_name()), 0) }

/// What was stored under a name; nothing if there never was anything, or it had other fields then.
pub fn load<T: Keep>(what: &str) -> Option<T> {
    let e = { let n = name(what); all().iter().find(|e| e.name == n)? };
    (e.layout == T::LAYOUT && e.bytes.len() == size_of::<T>()).then(|| unsafe { e.bytes.as_ptr().cast::<T>().read_unaligned() })
}
/// Stores something under a name. What was there before is gone.
pub fn store<T: Keep>(what: &str, v: &T) {
    let n = name(what);
    let b = unsafe { core::slice::from_raw_parts((v as *const T).cast::<u8>(), size_of::<T>()) };
    let e = Entry { name: n, layout: T::LAYOUT, bytes: b.to_vec() };
    match all().iter_mut().find(|o| o.name == n) {
        Some(o) if o.layout == e.layout && o.bytes == e.bytes => return,
        Some(o) => *o = e,
        None => all().push(e),
    }
    unsafe { CHANGED = true }
}
/// Forgets what was stored under a name.
pub fn forget(what: &str) { let n = name(what); let before = all().len(); all().retain(|e| e.name != n); if all().len() != before { unsafe { CHANGED = true } } }

/// Writes what has changed, when that disturbs nobody or there won't be another time.
pub(crate) fn write_changes(now: bool) {
    let running = race::started() && !race::paused() && !crate::racer::players().all(|r| r.finished());
    if unsafe { !CHANGED } || running && !now { return; }
    unsafe { CHANGED = false }
    if !host::unhurried(|| write(all())) { crate::log!("what the mods stored couldn't be written to the console's memory"); }
}
