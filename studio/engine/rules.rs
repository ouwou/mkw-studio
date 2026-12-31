//! What a track asks for itself: objects that depend on the race, its own speed, its own cannons and its own copies of
//! the game's tables. Read from the track's files whenever the game loads its race data.
use super::*;

const ALL: u32 = at!(0x809B_8F78); // the game's keeper of open files
const FILES: u32 = at!(0x8053_BCC0);
/// The game looks at these to know how fast things may be: place, usual value, and how it follows the speed.
const FAST: [(u32, f32, u8); 13] = [
    (at!(0x808B_1134), 120., 1), (at!(0x808B_1138), 145., 1), (at!(0x808B_13EC), 105., 1), (at!(0x808B_13FC), 95., 1), (at!(0x808B_13B8), 3., 1), (at!(0x808C_6048), 70., 1),
    (at!(0x808A_12E8), 105., 1), (at!(0x808A_0FD8), 75., 1), (at!(0x808A_0FE4), 130., 1), (at!(0x808A_10EC), 260., 1), (at!(0x808A_114C), 130., 1), (at!(0x808A_115C), 640000., 2), (at!(0x808B_125C), 0.55, 3),
];
static mut SPEED: f32 = 1.;

pub fn install() {
    keep(2, FILES);
    hook(8, &[FILES], file as *const () as u32, 0);
    hook(9, &[at!(0x8050_E3AC)], race_data as *const () as u32, 1);
    hook(10, &[at!(0x8058_8E4C)], stats as *const () as u32, 1);
}
fn w16(a: u32, v: u16) { unsafe { (a as *mut u16).write_volatile(v) } }
fn fast(k: f32) {
    unsafe { SPEED = k; }
    for (a, v, how) in FAST { poke(a, match how { 1 => v * k, 2 => v * k * k, _ => if k > 1. { v / k } else { v } }.to_bits()); }
}
fn ends(name: *const u8, end: &[u8]) -> bool { let mut n = 0; while n < 127 && unsafe { *name.add(n) } != 0 { n += 1; } n > end.len() && (0..end.len()).all(|i| unsafe { *name.add(n - end.len() + i) } | 32 == end[i]) }
fn look(all: u32, from: u32, name: *const u8, size: u32) -> u32 { let f: extern "C" fn(u32, u32, *const u8, u32) -> u32 = unsafe { transmute((BRIDGES + 16) as usize) }; f(all, from, name, size) }
/// The game's tables of chances, drivers and objects come from the track first, if it has its own.
extern "C" fn file(all: u32, from: u32, name: *const u8, size: u32) -> u32 {
    if from == 0 && !name.is_null() && (ends(name, b".bin") || ends(name, b".kmg")) { let own = look(all, 1, name, size); if own != 0 { return own; } }
    look(all, from, name, size)
}
extern "C" fn stats(who: u32, ride: u32) -> u32 {
    let f: extern "C" fn(u32, u32) -> u32 = unsafe { transmute(at!(0x8058_B780) as usize) };
    let to = f(who, ride);
    let k = unsafe { SPEED };
    // top speed, then how quickly it's reached
    if to != 0 && k != 1. { for o in [0x18, 0x24, 0x28, 0x2C, 0x30] { poke(to + o, (f32::from_bits(r32(to + o)) * k).to_bits()); } }
    to
}
/// A section's rows and how many there are.
fn rows(kmp: u32, tag: u32) -> (u32, u32) {
    let (n, head) = (r16(kmp + 8) as u32, r16(kmp + 10) as u32);
    for i in 0..n { let s = kmp + head + r32(kmp + 16 + 4 * i); if r32(s) == tag { return (s + 8, r16(s + 4) as u32); } }
    (0, 0)
}
extern "C" fn race_data(from: u32, name: *const u8) -> u32 {
    let all = r32(ALL);
    let kmp = look(all, from, name, 0);
    if kmp == 0 || r32(kmp) != 0x524B_4D44 { return kmp; }
    let (set, n) = rows(kmp, 0x5354_4749);
    let k = if n > 0 { f32::from_bits((r16(set + 10) as u32) << 16) } else { 1. };
    fast(if k >= 0.01 && k <= 100. { k } else { 1. });
    cannons(kmp, look(all, 1, b"course.lex\0".as_ptr(), 0));
    objects(kmp);
    items::load(look(all, 0, b"ownitems.bin\0".as_ptr(), 0));
    kmp
}
/// Points the game to the track's own list of cannons, which can be of any length.
fn cannons(kmp: u32, lex: u32) {
    let (mut table, mut n) = (at!(0x808B_1428), 3);
    if lex != 0 && r32(lex) == 0x4C45_2D58 {
        let mut p = lex + r32(lex + 12);
        let end = lex + r32(lex + 8);
        while p + 8 < end && r32(p) != 0 { if r32(p) == 0x4341_4E4E && r32(p + 8) > 0 { (table, n) = (p + 12, r32(p + 8)); } p += 8 + (r32(p + 4) + 3 & !3); }
    }
    let code = at!(0x8057_E880);
    poke(code, 0x3C60_0000 | table.wrapping_add(0x8000) >> 16);
    poke(code + 4, 0x3863_0000 | table & 0xFFFF);
    code_changed(code, 8);
    let (at, count) = rows(kmp, 0x434E_5054);
    for i in 0..count { let a = at + 28 * i + 26; if r16(a) as i16 as i32 >= n as i32 { w16(a, 0); } }
}
pub struct Now { here: u32, pub racers: u32, pub online: bool, trial: bool, battle: u32, class: u32, lot: u32, rain: bool }
pub fn now() -> Now {
    let all = r32(RACE) + 0x20;
    let mode = r32(all + 0xB50);
    let online = (7..=10).contains(&mode);
    let battle = matches!(mode, 3 | 9 | 10);
    let class = if battle { 1 } else { let c = r32(all + 0xB4C).min(2); if r32(all + 0xB70) & 1 != 0 { 32 } else { 2 << c } };
    // the studio can ask for one of the eight; else it's by lot
    let asked = unsafe { (&raw const HEAD as *const u32).add(4).read_volatile() };
    let tick: extern "C" fn() -> u32 = unsafe { transmute(at!(0x801A_ACD4) as usize) };
    let lot = if asked > 0 && asked < 9 { asked - 1 } else { let t = tick(); (t ^ t >> 7 ^ t >> 13) & 7 };
    Now { here: (r8(all + 6) as u32).clamp(1, 4), racers: r8(all + 4) as u32, online, trial: matches!(mode, 2 | 5), battle: if battle { 1 + (r32(all + 0xB58) & 1) } else { 0 }, class, lot, rain: false }
}
fn met(x: &Now, q: u32, row: u32) -> bool {
    let (n, h, yes) = (x.racers, x.here, q & 1 == 0);
    let set = |k: u32| r16(row + 40 + 2 * k) != 0;
    match q {
        0x1F00..=0x1FFF => q >> x.lot & 1 == 1,
        0x1E00..=0x1E7F => q & x.class != 0,
        0x1001 | 0x1901 | 0x1903 => true,
        0x1002 => h == 1, 0x1003 => h > 1, 0x1004 => !x.online, 0x1005 => x.online,
        0x1006..=0x100D => (n <= [6, 9, 12, 18][((q - 0x1006) / 2 & 3) as usize]) == yes,
        0x100E..=0x1019 => { let (a, b) = match (q - 0x100E) / 2 { 0 => (7, 9), 1 => (7, 12), 2 => (7, 18), 3 => (10, 12), 4 => (10, 18), _ => (13, 18) }; (a <= n && n <= b) == yes }
        0x101A | 0x101B => x.trial == yes,
        0x101C | 0x101D => (x.battle > 0) == yes,
        0x101E | 0x101F => (x.battle == 1) == yes,
        0x1020 | 0x1021 => (x.battle == 2) == yes,
        0x1022 | 0x1023 => (x.battle == 0 && !x.trial) == yes,
        0x1024 | 0x1025 => x.rain == yes,
        0x1026..=0x102D => set(5 + (q - 0x1026) / 2) == yes,
        // four bits for each question, one for every number of players
        0x102E..=0x1035 => 0xC378_B4D2u32 >> 4 * (q - 0x102E) >> (h - 1) & 1 == 1,
        0x1036..=0x1039 => 0x69A5u32 >> 4 * (q - 0x1036) >> (h - 1) & 1 == 1,
        _ => false,
    }
}
/// Who races, as one bit of the questions about races and battles.
fn who(x: &Now) -> u32 { if x.trial { return 0x4000; } if !x.online { return 1 << (x.here - 1); } let k = match x.racers { 0..=6 => 0, 7..=9 => 1, 10..=12 => 2, 13..=18 => 3, _ => 4 }; 0x10 << (2 * k + (x.here > 1) as u32) }
fn question(row: u32) -> bool { matches!(r16(row) >> 12, 2 | 3 | 4 | 6) && r16(row + 58) >> 12 == 1 }
fn shows(x: &Now, at: u32, n: u32, row: u32) -> bool {
    let q = r16(row + 2) as u32;
    if q == 0 || q >> 12 == 1 { return q == 0 || met(x, q, row); }
    for i in 0..n {
        let r = at + 60 * i;
        if r16(r) as u32 != q || !question(r) { continue; }
        let v = |k: u32| r16(r + 42 + 2 * k) as u32;
        return match q >> 12 {
            2 => x.battle == 0 && v(x.rain as u32) & who(x) != 0,
            3 => v(match x.battle { 1 => 0, 2 => 1, _ => 2 + x.rain as u32 }) & who(x) != 0,
            4 => (0..8).any(|k| v(k) != 0 && met(x, v(k), row)),
            _ => (0..8).any(|k| v(k) != 0) && (0..8).all(|k| v(k) == 0 || met(x, v(k), row)),
        };
    }
    false
}
/// Settles which objects this race has. The game itself knows nothing of conditions.
fn objects(kmp: u32) {
    let (at, n) = rows(kmp, 0x474F_424A);
    if !(0..n).any(|i| r16(at + 60 * i + 58) >> 12 == 1) { return; }
    let x = now();
    // questions are looked up while deciding, so they go last
    for i in 0..n { let r = at + 60 * i; if r16(r + 58) >> 12 == 1 && !question(r) { let on = shows(&x, at, n, r); w16(r, r16(r) & 0xFFF); w16(r + 58, if on { r16(r + 58) & 63 } else { 0 }); } }
    for i in 0..n { let r = at + 60 * i; if question(r) { w16(r, 101); w16(r + 58, 0); } }
}
