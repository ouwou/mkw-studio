//! The studio's code inside the game: a track browser for any number of tracks, and the hooks that load them.
//! Built once for every region: addresses are written as on the American disc, and `at!` turns them into this region's.
#![no_std]
#![no_main]
#![allow(static_mut_refs)]
mod gfx;
mod pack;
mod regions;
mod words;
/// 0 American, 1 European, 2 Japanese.
const REGION: usize = if cfg!(region = "P") { 1 } else if cfg!(region = "J") { 2 } else { 0 };
macro_rules! at { ($a:expr) => { const { regions::place($a, REGION) } } }
mod rules;
mod items;
use core::mem::transmute;
use gfx::*;
use pack::*;
use words::*;

/// Filled in by the studio: where the pack file goes, right below this code. The fourth word is a letter box:
/// the studio writes 0x100 + the number of a screen there while the game runs, and the game goes to it. The one after it
/// picks which of the eight courses of events a race has, 0 for by lot. The sixth says where the letters to mods are (items.rs).
#[unsafe(no_mangle)] #[unsafe(link_section = ".head")]
pub static HEAD: [u32; 8] = [0x4D4B_5745, 0, 0, 0, 0, 0, 0, 0];

const SECTION_MGR: u32 = at!(0x809B_D508);
const RACE: u32 = at!(0x809B_8F68);
const INPUT: u32 = at!(0x809B_8F4C);
const SYSTEM: u32 = at!(0x8038_1C80);
const TITLE: u32 = 0x3F;
const VS: u32 = 0x20;
const TRIAL: u32 = 0x1F;
const BATTLE: u32 = 0x28;
/// Looking at a ghost, as the game does it from its own menu.
const WATCH: u32 = 0x33;
/// The flight over the track before a race or a battle, which the game keeps on screens of their own. It goes on to the race by itself.
const FLIGHT: u32 = 0x1A;
const BATTLE_FLIGHT: u32 = 0x1B;
const PIC: (u32, u32) = (320, 176);
const PIC_SIZE: u32 = PIC.0 * PIC.1 / 2;
const SLOTS: usize = 8;

unsafe extern "C" fn nothing(_: i32, _: u32) {}
fn dvd_open(path: *const u8, info: *mut u32) -> bool { let f: extern "C" fn(*const u8, *mut u32) -> i32 = unsafe { transmute(at!(0x8015_E21C) as usize) }; f(path, info) != 0 }
fn dvd_read(info: *mut u32, to: u32, n: u32) -> i32 { let f: extern "C" fn(*mut u32, u32, u32, u32, u32) -> i32 = unsafe { transmute(at!(0x8015_E794) as usize) }; f(info, to, n, 0, 2) }
fn dvd_read_later(info: *mut u32, to: u32, n: u32) { let f: extern "C" fn(*mut u32, u32, u32, u32, unsafe extern "C" fn(i32, u32), u32) -> i32 = unsafe { transmute(at!(0x8015_E6AC) as usize) }; f(info, to, n, 0, nothing, 2); }
fn dvd_entry(path: *const u8) -> i32 { let f: extern "C" fn(*const u8) -> i32 = unsafe { transmute(at!(0x8015_DEAC) as usize) }; f(path) }
fn flush(a: u32, n: u32) { let f: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x801A_158C) as usize) }; f(a, n) }
fn forget(a: u32, n: u32) { let f: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x801A_1560) as usize) }; f(a, n) }
fn code_changed(a: u32, n: u32) { flush(a, n); let f: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x801A_1670) as usize) }; f(a, n) }
fn poke(a: u32, v: u32) { unsafe { (a as *mut u32).write_volatile(v) } }
fn branch(from: u32, to: u32, link: u32) { poke(from, 0x4800_0000 | to.wrapping_sub(from) & 0x3FF_FFFC | link); code_changed(from, 4); }

/// Branches only reach 32 MB, and this code sits far above the game, so hooks go through stepping stones down here.
const STONES: u32 = 0x8000_2C80;
/// Room for moved instructions, each followed by the way back: past the last stepping stone.
const BRIDGES: u32 = STONES + 0x200;
fn hook(i: u32, places: &[u32], to: u32, link: u32) {
    let a = STONES + i * 16;
    for (k, v) in [0x3D80_0000 | to >> 16, 0x618C_0000 | to & 0xFFFF, 0x7D89_03A6, 0x4E80_0420].into_iter().enumerate() { poke(a + 4 * k as u32, v); }
    code_changed(a, 16);
    for p in places { branch(*p, a, link); }
}

/// Moves the first instruction of a function into a small bridge, so the original can still be called after a hook.
fn keep(i: u32, a: u32) { let b = BRIDGES + i * 8; poke(b, r32(a)); branch(b + 4, a + 4, 0); code_changed(b, 8); }
struct State {
    pack: Pack,
    /// The browser is on screen.
    open: bool,
    /// The race came from the browser, so leaving it leads back there.
    ours: bool,
    /// A change of screen has been asked for and hasn't finished.
    moving: u32,
    /// The change of screen is the browser's own.
    own: bool,
    track: u32,
    group: u32, row: u32, scroll: f32, slide: f32,
    kind: u32,
    options: Option<u32>,
    set: [u32; 6], // -, -, engine, opponents, level, items
    who: [(u32, u32); 4], // character and vehicle of everyone at this console
    players: u32,
    whose: u32, // the player whose character is being chosen
    joining: bool, // the race begins once every player has a controller
    quick: bool, // without the flight over the track
    drift: u32,
    keys: u32, held: u32, since: u32,
    clock: u32,
    pics: [(u32, u32); SLOTS], // track + 1, last used
    loading: Option<usize>,
    info: [u32; 16],
    pics_at: u32,
    path: [u8; 32],
    seed: u32,
}
static mut S: State = State { pack: Pack(0), open: false, ours: false, moving: 0, own: false, track: 0, group: 0, row: 0, scroll: 0., slide: 0., kind: 0, options: None, set: [0; 6], who: [(0, 0); 4], players: 1, whose: 0, joining: false, quick: false, drift: 0, keys: 0, held: 0, since: 0, clock: 0, pics: [(0, 0); SLOTS], loading: None, info: [0; 16], pics_at: 0, path: [0; 32], seed: 1 };
fn s() -> &'static mut State { unsafe { &mut *(&raw mut S) } }

/// Called once, before the first screen is chosen. Answers with that screen's number.
#[unsafe(no_mangle)] #[unsafe(link_section = ".text.start")]
pub extern "C" fn start() -> u32 {
    let s = s();
    let at = unsafe { (&raw const HEAD as *const u32).add(1).read_volatile() };
    let size = unsafe { (&raw const HEAD as *const u32).add(2).read_volatile() };
    if at == 0 || !dvd_open(b"/studio/pack.bin\0".as_ptr(), s.info.as_mut_ptr()) { return TITLE; }
    forget(at, size);
    if dvd_read(s.info.as_mut_ptr(), at, size) < 0 || !Pack(at).ok() { return TITLE; }
    s.pack = Pack(at);
    s.pics_at = at + size;
    for i in 0..6 { s.set[i as usize] = s.pack.option(i); }
    s.drift = s.pack.option(6);
    s.who[0] = (s.set[0], s.set[1]); for i in 0..3 { s.who[i as usize + 1] = s.pack.friend(i); }
    s.players = s.pack.players().clamp(1, 4);
    hook(0, &[at!(0x8024_33FC)], frame as *const () as u32, 1);
    hook(1, &[at!(0x8009_1014), at!(0x8009_126C), at!(0x8015_E238), at!(0x8022_2460), at!(0x8052_64A0)], find_file as *const () as u32, 1);
    hook(2, &[at!(0x8060_49D0)], input as *const () as u32, 1);
    hook(5, &[at!(0x8060_4654), at!(0x8060_4A14)], pads as *const () as u32, 1);
    hook(7, &[at!(0x805D_840C)], message as *const () as u32, 0);
    for (i, (a, f)) in [(at!(0x8060_4BA4), change as *const () as u32), (at!(0x8060_4C30), go as *const () as u32)].into_iter().enumerate() {
        keep(i as u32, a);
        hook(3 + i as u32, &[a], f, 0);
    }
    rules::install();
    let (screen, track) = s.pack.start();
    match screen {
        2 | 3 if { s.track = track; players() > 1 } => { (s.open, s.joining, s.quick) = (true, true, screen == 2); TITLE }
        2 | 3 => { s.ours = true; s.moving = 0; if screen == 3 { fly() } else { race(false); way() } }
        1 => TITLE,
        _ => { s.open = true; TITLE }
    }
}
/// The screen a race of the wanted kind belongs to.
/// The track is an arena.
fn arena() -> bool { s().pack.slot(s().track) > 31 }
fn way() -> u32 { let more = players() - 1; if arena() { return BATTLE + more; } match s().pack.mode() { 0 => VS + more, 3 => WATCH, _ => TRIAL } }
/// How many race at this console: against the clock it's always one.
fn players() -> u32 { if arena() || s().pack.mode() == 0 { s().players } else { 1 } }
/// What the game keeps about a player's controller: which it was, which it is now (0 for none), and 0 when all is well, 1 while it waits for
/// somebody to press A, 3 while it wants A once more from the same one.
fn seat(i: u32) -> u32 { r32(SECTION_MGR) + 0x38 + 0x10 * i }
/// The first player who has no controller yet.
fn missing() -> Option<u32> { (0..players()).find(|i| r32(seat(*i) + 4) == 0 || r32(seat(*i) + 8) != 0) }
/// Settles the race and answers with its first screen: the flight, where the track has one.
fn fly() -> u32 { let s = s(); let f = s.pack.flags(s.track) & 16 != 0 && s.pack.mode() == 0; race(f); if !f { way() } else if arena() { BATTLE_FLIGHT } else { FLIGHT } }
/// Writes who races, and where, into the game's race settings (the menu's copy and the live one).
fn race(flight: bool) {
    let s = s();
    let at = r32(RACE);
    if at == 0 { return; }
    let n = players();
    for base in [at + 0xC10, at + 0x20] {
        let laps = s.pack.laps(s.track).clamp(1, 127);
        let battle = arena();
        let mode = if battle { 0 } else { s.pack.mode() };
        for (o, v) in [(0xB48, s.pack.slot(s.track)), (0xB4C, if mode > 0 { 2 } else { s.set[2].min(2) }), (0xB50, if battle { 3 } else if mode == 0 { 1 } else { 2 }), (0xB54, if flight { 5 } else { 0 }), (0xB58, (battle && s.pack.flags(s.track) & 8 != 0) as u32), (0xB5C, s.set[4]), (0xB60, s.set[5]), (0xB64, 0x00FF_FFFF), (0xB6C, laps << 16), (0xB70, (s.set[2] == 3) as u32)] { poke(base + o, v); }
        let mut next = 0;
        for i in 0..12 {
            let (who, ride) = if i < n { s.who[i as usize & 3] } else { while (0..n).any(|k| s.who[k as usize & 3].0 == next) { next += 1; } next += 1; (next - 1, WEIGHT[next as usize - 1 & 31] as u32 + if i & 1 == 1 { 18 } else { 0 }) };
            let p = base + 8 + 0xF0 * i;
            poke(p + 8, ride);
            poke(p + 12, who);
            poke(p + 16, if i < n { 0 } else if mode == 0 && i < n + s.set[3] { 1 } else { 5 });
            // two teams in battles, none in races
            poke(p + 0xCC, if battle { i & 1 } else { 2 });
        }
        if mode > 1 {
            // the ghost is the first racer if it's only watched, else the second; its driver and vehicle come from its file
            let (g, p) = (s.pack.ghost().0, base + 8 + 0xF0 * (3 - mode));
            poke(p + 8, r32(g + 8) >> 26);
            poke(p + 12, r32(g + 8) >> 20 & 63);
            poke(p + 16, 3);
        }
    }
    if s.pack.mode() > 1 && !arena() {
        // the race's ghost is in one of two places; the player's own goes to the other one
        let (from, size) = s.pack.ghost();
        // it must fill its place and end with a checksum, or the game sends the ghost away
        let seal: extern "C" fn(u32) = unsafe { transmute(at!(0x8051_7DC8) as usize) };
        for to in [at + 0x23F0, at + 0x4BF0] {
            for i in 0..0x2800 / 4 { poke(to + 4 * i, if i < size / 4 { r32(from + 4 * i) } else { 0 }); }
            poke(to + 4, r32(to + 4) & !0xFC | s.pack.slot(s.track) << 2);
            seal(to);
        }
        poke(at + 0xC0C, at + 0x23F0);
        poke(at + 0x17FC, at + 0x23F0);
    }
    drift();
}
/// Everyone at this console drifts as the options say.
fn drift() { for i in 0..players() { let pad = r32(r32(INPUT) + 8 + 0xEC * i); if pad != 0 { unsafe { ((pad + 0x51) as *mut u8).write_volatile(s().drift as u8) } } } }
fn has(p: &[u8], what: &[u8]) -> bool { p.windows(what.len()).any(|w| w.iter().zip(what).all(|(a, b)| a.to_ascii_lowercase() == *b)) }
fn put_path(folder: &[u8], n: u32, end: &[u8]) -> *const u8 {
    let p = &mut s().path;
    let mut i = 0;
    let digits = [n / 1000 % 10, n / 100 % 10, n / 10 % 10, n % 10].map(|d| b'0' + d as u8);
    for c in b"/studio/".iter().chain(folder).chain(&digits).chain(end) { p[i] = *c; i += 1; }
    p[i] = 0;
    p.as_ptr()
}
/// Every file the game looks up by name passes here.
extern "C" fn find_file(path: *const u8) -> i32 {
    let s = s();
    if s.ours && !path.is_null() {
        let mut n = 0;
        while n < 127 && unsafe { *path.add(n) } != 0 { n += 1; }
        let p = unsafe { core::slice::from_raw_parts(path, n) };
        if has(p, b"race/course/") && has(p, b".szs") { let e = dvd_entry(put_path(b"t/", s.pack.file(s.track), b".szs")); if e >= 0 { return e; } }
        else if s.pack.flags(s.track) & 1 != 0 && has(p, b"strm/") {
            // only the course's own songs start with n_, r_ or STRM_N_, not jingles
            let k = p.iter().rposition(|c| *c == b'/').map_or(0, |k| k + 1);
            if n > k + 1 && (matches!(p[k], b'n' | b'r') && p[k + 1] == b'_' || has(&p[k..], b"strm_n_")) {
                let last = s.pack.flags(s.track) & 2 != 0 && (has(p, b"_f.brstm") || has(p, b"_f."));
                let e = dvd_entry(put_path(b"m/", s.pack.song(s.track), if last { b"_f.brstm" } else { b".brstm" }));
                if e >= 0 { return e; }
            }
        }
    }
    dvd_entry(path)
}
fn screen() -> u32 { let m = r32(SECTION_MGR); if m == 0 { return !0; } let c = r32(m); if c == 0 { !0 } else { r32(c) } }
fn call(i: usize, m: u32, a: u32, b: u32) { let f: extern "C" fn(u32, u32, u32) = unsafe { transmute((BRIDGES + i as u32 * 8) as usize) }; f(m, a, b) }
/// The game asks for another screen.
extern "C" fn change(m: u32, mut id: u32, how: u32) {
    let s = s();
    // the title's demo film must not pull the browser away
    if s.open && !s.own { return; }
    if s.ours && !(0x1D..=0x3C).contains(&id) { s.ours = false; s.open = true; id = TITLE; }
    s.moving = id;
    call(0, m, id, how)
}
extern "C" fn go(m: u32, wait: u32, colour: u32) {
    if s().open && !s().own && s().moving == 0 { return; }
    call(1, m, wait, colour)
}
/// The game fetches a text: a race's course has the name of the track that stands in for it.
extern "C" fn message(all: u32, i: i32) -> u32 {
    let (s, info) = (s(), r32(all + 4));
    if i < 0 || i >= r16(info) as i32 { return 0; }
    let i = i as u32;
    if s.ours {
        let (slot, id) = (s.pack.slot(s.track), r32(r32(all + 0x10) + 8 + 4 * i));
        if if slot < 32 { id == 9300 + slot || id == 9360 + slot } else { id == 9368 + slot || id == 9388 + slot } { return s.pack.title(s.track); }
    }
    r32(all + 8) + (r32(info + 8 + 8 * i) & !1)
}
/// The game's own look at the controllers.
extern "C" fn pads(at: u32) {
    let f: extern "C" fn(u32) = unsafe { transmute(at!(0x805E_AEE4) as usize) };
    f(at);
    let s = s();
    if s.joining {
        let ask: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x805E_B6B0) as usize) };
        for i in 0..players() { let a = seat(i); let how = r32(a + 8); if r32(a + 4) == 0 { if how != 1 { ask(at, i); } } else if how == 3 { poke(a, r32(a + 4)); poke(a + 8, 0); } }
        drift();
    }
    if screen() != WATCH { return; }
    // whoever only watches never picked up a controller, and the game would ask for it
    if r32(at + 4) == 0 { poke(at + 4, r32(at + 8)); }
    if r32(at + 0xC) == 3 { poke(at + 0xC, 0); }
    // signing in late put the real controller where the ghost's own had been
    let (all, ghost) = (r32(INPUT), r32(INPUT) + 0x3E60);
    if r32(ghost + 0x90) != 0 && r32(all + 8) != ghost { poke(all + 8, ghost); }
    let ask = r32(r32(r32(SECTION_MGR)) + 0x380);
    if ask != 0 { poke(ask + 0x4B8, r32(at + 4)); }
}
extern "C" fn input(at: u32) {
    pads(at);
    let s = s();
    let at = r32(INPUT);
    let k = r16(at + 0x60) as u32;
    s.keys = k;
    if s.open { unsafe { for a in [at + 0x60, at + 0x62, at + 0x94, at + 0x96] { (a as *mut u16).write_volatile(0) } } }
    else if screen() == TITLE && k & 0x100 != 0 && s.held & 0x100 == 0 { s.open = true; s.held = k; }
}
fn count() -> u32 { s().pack.group(s().group).3 }
fn step_group(by: i32) {
    let s = s();
    let n = s.pack.groups();
    if n == 0 { return; }
    for _ in 0..n {
        s.group = (s.group as i32 + by).rem_euclid(n as i32) as u32;
        if s.pack.group(s.group).1 == s.kind { break; }
    }
    s.row = 0;
    s.scroll = 0.;
    s.slide = by as f32 * 40.;
}
fn step_kind() {
    let s = s();
    let n = s.pack.groups();
    for _ in 0..4 {
        s.kind = (s.kind + 1) % 4;
        if let Some(g) = (0..n).find(|g| s.pack.group(*g).1 == s.kind) { s.group = g; s.row = 0; s.scroll = 0.; s.slide = 40.; return; }
    }
}
fn turn(v: u32, by: i32, n: u32) -> u32 { (v as i32 + by).rem_euclid(n as i32) as u32 }
fn think() {
    let s = s();
    let k = s.keys;
    let fresh = k & !s.held;
    s.since = if k == s.held { s.since + 1 } else { 0 };
    s.held = k;
    // holding a direction repeats, faster after a while
    let again = k & 0x78 != 0 && s.since > 18 && (s.since > 70 || s.since % 5 == 0);
    let on = if again { fresh | k & 0x78 } else { fresh };
    s.seed = s.seed.wrapping_mul(1664525).wrapping_add(1013904223 ^ k);
    if let Some(o) = s.options {
        let by = if on & 0x40 != 0 { 1 } else if on & 0x20 != 0 { -1 } else { 0 };
        if on & 8 != 0 { s.options = Some(turn(o, -1, 9)); }
        if on & 0x10 != 0 { s.options = Some(turn(o, 1, 9)); }
        if by != 0 {
            match o {
                0 => { s.players = turn(s.players - 1, by, 4) + 1; s.whose = 0; }
                1 => s.whose = turn(s.whose, by, s.players),
                2 => { let w = &mut s.who[s.whose as usize & 3]; w.0 = turn(w.0, by, 24); w.1 = w.1 / 3 * 3 + WEIGHT[w.0 as usize & 31] as u32; }
                3 => { let w = &mut s.who[s.whose as usize & 3]; w.1 = turn(w.1, by * 3, 36); }
                4 => s.set[2] = turn(s.set[2], by, 4),
                5 => s.set[3] = turn(s.set[3], by, 12),
                6 => s.set[4] = turn(s.set[4], by, 3),
                7 => s.set[5] = turn(s.set[5], by, 4),
                _ => s.drift ^= 1,
            }
        }
        if fresh & 0x103 != 0 { s.options = None; }
        return;
    }
    if s.joining { if fresh & 2 != 0 { (s.joining, s.quick) = (false, false); } else if missing().is_none() { s.joining = false; go_race(); } return; }
    let n = count();
    if on & 8 != 0 && n > 0 { s.row = turn(s.row, -1, n); }
    if on & 0x10 != 0 && n > 0 { s.row = turn(s.row, 1, n); }
    if on & 0x20 != 0 { step_group(-1); }
    if on & 0x40 != 0 { step_group(1); }
    if fresh & 0x100 != 0 { s.options = Some(0); }
    if fresh & 4 != 0 { step_kind(); }
    if fresh & 2 != 0 { s.open = false; return; }
    if fresh & 1 != 0 && n > 0 && s.loading.is_none() {
        s.track = s.pack.member(s.pack.group(s.group).2 + s.row);
        if players() > 1 { s.joining = true; } else { go_race(); }
    }
}
fn go_race() {
    let s = s();
    let first = if s.quick { race(false); way() } else { fly() };
    s.quick = false;
    (s.ours, s.own) = (true, true);
    change_raw(r32(SECTION_MGR), first);
    (s.own, s.open) = (false, false);
}
fn change_raw(m: u32, id: u32) { s().moving = id; call(0, m, id, 0); call(1, m, 0, 0xFF); }
fn picture(t: u32) -> Option<Tex> {
    let s = s();
    if s.pack.flags(t) & 4 == 0 { return None; }
    s.clock += 1;
    if let Some(i) = s.loading {
        // 0 is done, below that failed; anything else is still reading
        let st = s.info[3] as i32;
        if st <= 0 { if st < 0 { s.pics[i].0 = 0; } s.loading = None; }
    }
    if let Some(i) = s.pics.iter().position(|p| p.0 == t + 1) {
        s.pics[i].1 = s.clock;
        return if s.loading == Some(i) { None } else { Some(Tex { addr: s.pics_at + i as u32 * PIC_SIZE, w: PIC.0, h: PIC.1, fmt: 14 }) };
    }
    if s.loading.is_none() && s.since > 3 {
        let i = (0..SLOTS).min_by_key(|i| s.pics[*i].1).unwrap_or(0);
        let to = s.pics_at + i as u32 * PIC_SIZE;
        if dvd_open(put_path(b"p/", s.pack.file(t), b".tex"), s.info.as_mut_ptr()) {
            forget(to, PIC_SIZE);
            s.pics[i] = (t + 1, s.clock);
            s.loading = Some(i);
            dvd_read_later(s.info.as_mut_ptr(), to, PIC_SIZE);
        }
    }
    None
}
const WHITE: u32 = 0xF4F5_F7FF;
const DIM: u32 = 0xA3A8_B2FF;
const DARK: u32 = 0x1712_06FF;
const AMBER: u32 = 0xFFB5_2EFF;
const PLATE: u32 = 0x1B1D_22E6;
fn flat(r: R, c: u32) { let u = dot(); quad(r, [c; 2], [u; 4]); }
/// The middle of the white corner of the font picture.
fn dot() -> f32 { 2. / s().pack.font().w as f32 }
fn width(t: u32, size: f32) -> f32 {
    let mut n = 0.;
    for i in 0..r16(t) as u32 { n += r16(s().pack.glyph(r16(t + 2 + 2 * i) as u32) + 12) as f32; }
    n * size / 64.
}
/// Writes text and answers where it ended. `y` is the top of the line; long text is squeezed into `room`.
fn text(t: u32, x: f32, y: f32, size: f32, c: u32, room: f32) -> f32 {
    let p = s().pack;
    let f = p.font();
    let n = width(t, size);
    let squeeze = if n > room { room / n } else { 1. };
    let k = size / 64.;
    let mut at = x;
    for i in 0..r16(t) as u32 {
        let g = p.glyph(r16(t + 2 + 2 * i) as u32);
        let v = |o: u32| r16(g + o) as f32;
        let sg = |o: u32| r16(g + o) as i16 as f32;
        if v(4) > 0. {
            let scale = r16(g + 14) as f32 / 256.;
            quad(R { x: at + sg(8) * k * squeeze, y: y + sg(10) * k, w: v(4) * scale * k * squeeze, h: v(6) * scale * k }, [c; 2], [v(0) / f.w as f32, v(2) / f.h as f32, (v(0) + v(4)) / f.w as f32, (v(2) + v(6)) / f.h as f32]);
        }
        at += v(12) * k * squeeze;
    }
    at
}
fn word(i: u32, x: f32, y: f32, size: f32, c: u32) -> f32 { text(s().pack.word(i), x, y, size, c, 1e4) }
fn number(n: u32, x: f32, y: f32, size: f32, c: u32) -> f32 {
    let mut at = x;
    let mut unit = 1;
    while n / unit >= 10 { unit *= 10; }
    while unit > 0 { at = word(n / unit % 10, at, y, size, c); unit /= 10; }
    at
}
fn key(b: u32, what: u32, x: f32, y: f32) -> f32 {
    let p = s().pack.word(b);
    let n = width(p, 15.);
    let w = (n + 12.).max(22.);
    flat(R { x, y, w, h: 22. }, 0x3A3E_47FF);
    text(p, x + (w - n) / 2., y + 3., 15., WHITE, w);
    word(what, x + w + 7., y + 3., 15., DIM) + 22.
}
fn draw(wide: f32) {
    let s = s();
    let p = s.pack;
    let (title, kind, first, n) = if p.groups() > 0 { p.group(s.group) } else { (p.word(50), 0, 0, 0) };
    let t = if n > 0 { Some(p.member(first + s.row)) } else { None };
    let pic = t.and_then(picture);
    begin(wide);
    let font = p.font();
    bind(font);
    flat(R { x: 0., y: 0., w: wide, h: 480. }, 0x1112_16FF);
    if let Some(x) = pic {
        bind(x);
        quad(R { x: 0., y: 0., w: wide, h: 480. }, [0xFFFF_FF50, 0xFFFF_FF10], [0.05, 0.05, 0.95, 0.95]);
        bind(font);
    }
    let left = 34.;
    let mid = wide * 0.5;
    // the cup and its place among the others
    let u = dot();
    shape([(left + 10., 34.), (left, 46.), (left + 10., 58.), (left + 10., 46.)], AMBER, u);
    let e = text(title, left + 24., 30., 30., WHITE, mid - 90.);
    shape([(e + 14., 34.), (e + 24., 46.), (e + 14., 58.), (e + 14., 46.)], AMBER, u);
    let w = p.word(22 + kind);
    text(w, wide - left - width(w, 16.), 38., 16., DIM, 300.);
    // the highlighted track, large, on the left
    let r = R { x: left, y: 82., w: mid - left - 18., h: (mid - left - 18.) * 9. / 16. };
    flat(R { x: r.x - 2., y: r.y - 2., w: r.w + 4., h: r.h + 4. }, 0x3A3E_47FF);
    flat(r, 0x1B1D_22FF);
    if let Some(x) = pic { bind(x); quad(r, [0xFFFF_FFFF; 2], [0., 0., 1., 1.]); bind(font); }
    if let Some(t) = t {
        let y = r.y + r.h + 12.;
        text(p.name(t), left, y, 25., WHITE, r.w);
        if r16(p.maker(t)) > 0 { let e = word(11, left, y + 32., 16., DIM); text(p.maker(t), e, y + 32., 16., DIM, r.w - (e - left)); }
        if r16(p.tags(t)) > 0 { text(p.tags(t), left, y + 56., 15., AMBER, r.w); }
        let w = p.word(35);
        let laps = p.laps(t);
        let e = left + r.w - width(w, 16.) - 16.;
        if laps != 3 { number(laps, text(w, e, y + 56., 16., DIM, 200.) + 6., y + 56., 16., DIM); }
    }
    // the list
    const ROWS: f32 = 9.;
    const HIGH: f32 = 37.;
    let want = (s.row as f32 - 4.).clamp(0., (n as f32 - ROWS).max(0.));
    s.scroll += (want - s.scroll) * 0.3;
    s.slide *= 0.75;
    let x = mid + 8. + s.slide;
    let rw = wide - left - mid - 8.;
    let top = 82.;
    for i in (s.scroll as u32)..n.min(s.scroll as u32 + 10) {
        let y = top + (i as f32 - s.scroll) * HIGH;
        if y < top - 8. || y > top + (ROWS - 0.8) * HIGH { continue; }
        let on = i == s.row;
        flat(R { x, y, w: rw, h: HIGH - 4. }, if on { AMBER } else { PLATE });
        let c = if on { DARK } else { WHITE };
        number(i + 1, x + 10., y + 8., 15., if on { DARK } else { DIM });
        text(p.name(p.member(first + i)), x + 48., y + 6., 18., c, rw - 60.);
    }
    if n == 0 { word(50, x + 10., top + 8., 18., DIM); }
    if n as f32 > ROWS {
        let h = ROWS * HIGH - 4.;
        flat(R { x: wide - left + 6., y: top, w: 4., h }, 0x3A3E_4780);
        flat(R { x: wide - left + 6., y: top + h * s.scroll / n as f32, w: 4., h: (h * ROWS / n as f32).max(12.) }, AMBER);
    }
    let y = 437.;
    let e = key(18, 12, left, y);
    let e = key(19, 13, e, y);
    let e = key(20, 14, e, y);
    key(49, 26, e, y);
    let long = |mut n: u32| { let mut k = 1; while n > 9 { n /= 10; k += 1; } k as f32 * width(p.word(0), 15.) };
    let at = s.row + (n > 0) as u32;
    let e = number(at, wide - left - long(at) - long(n) - width(p.word(10), 15.), y + 3., 15., DIM);
    number(n, word(10, e, y + 3., 15., DIM), y + 3., 15., DIM);
    if let Some(o) = s.options {
        flat(R { x: 0., y: 0., w: wide, h: 480. }, 0x0000_00B0);
        let b = R { x: wide / 2. - 230., y: 24., w: 460., h: 432. };
        flat(b, 0x2226_2CFF);
        word(27, b.x + 24., b.y + 18., 24., WHITE);
        let me = s.who[s.whose as usize & 3];
        let vals = [s.players, s.whose + 1, CHARACTER + me.0, VEHICLE + me.1, 38 + s.set[2], s.set[3], 42 + s.set[4], 45 + s.set[5], 37 - s.drift];
        for (i, v) in vals.into_iter().enumerate() {
            let y = b.y + 62. + i as f32 * 36.;
            let on = i as u32 == o;
            flat(R { x: b.x + 16., y, w: b.w - 32., h: 32. }, if on { AMBER } else { 0x2C31_38FF });
            let c = if on { DARK } else { WHITE };
            word(if i < 2 { PLAYERS + i as u32 } else { 26 + i as u32 }, b.x + 28., y + 7., 16., if on { DARK } else { DIM });
            let x = b.x + 220.;
            if matches!(i, 0 | 1 | 5) { number(v, x, y + 7., 17., c); } else { word(v, x, y + 7., 17., c); }
            if on { for (x, d) in [(x - 10., -7.), (b.x + b.w - 34., 7.)] { shape([(x, y + 9.), (x + d, y + 16.), (x, y + 23.), (x, y + 16.)], DARK, u); } }
        }
        key(19, 15, b.x + 24., b.y + b.h - 34.);
    }
    if s.joining && let Some(i) = missing() {
        flat(R { x: 0., y: 0., w: wide, h: 480. }, 0x0000_00B0);
        let e = word(PLAYERS + 2, wide / 2. - 230., 226., 24., WHITE);
        number(i + 1, e, 226., 24., AMBER);
    }
}
/// Runs in place of the call that puts a finished frame on screen.
extern "C" fn frame(to: u32, clear: u32) {
    items::think();
    let s = s();
    if s.moving != 0 && screen() == s.moving && r32(r32(SECTION_MGR) + 0x30) == 0 { s.moving = 0; }
    // the studio writes here from outside, which the compiler can't know
    let ask = &raw const HEAD[3] as u32;
    let asked = unsafe { (ask as *const u32).read_volatile() };
    if asked != 0 && s.moving == 0 && screen() != !0 {
        let id = asked & 0xFF;
        poke(ask, 0);
        let track = matches!(id, VS | TRIAL | WATCH);
        (s.open, s.ours) = (false, track);
        // the same race again: the last track, with the settings as they were
        if track { race(false); }
        if id == TITLE && screen() == TITLE { s.open = true; } else { s.own = true; change_raw(r32(SECTION_MGR), id); s.own = false; }
    }
    if s.open && s.moving == 0 && screen() == TITLE {
        think();
        if s.open { let sys = r32(SYSTEM); draw(if sys != 0 && r32(sys + 0x58) == 0 { 640. } else { 854. }); }
    } else { s.held = s.keys; }
    let f: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x8016_FB98) as usize) };
    f(to, clear);
}
#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { stop() }
/// Where every "this can't happen" ends up; the build points all of Rust's own checks here.
#[unsafe(no_mangle)]
extern "C" fn stop() -> ! { loop {} }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { let mut i = 0; while i < n { unsafe { d.add(i).write_volatile(*s.add(i)) }; i += 1; } d }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8 { let mut i = 0; while i < n { unsafe { d.add(i).write_volatile(v as u8) }; i += 1; } d }
