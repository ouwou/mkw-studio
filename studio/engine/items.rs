//! Items the game never had. Its table of items grows from 19 to 256 rows, and every place that reads it learns the new
//! address; what an item of a distribution looks like, how often it comes up and what it does is in `ownitems.bin`.
use super::*;

/// How a distribution describes one, after "OWNI" and their number: 48 bytes.
/// 0: how many of it at once. 1: bit 0, computers get it too. 2: how many effects. 4: its picture's name. 20: chance in
/// each of the twelve places, of 1000. 44: where its effects begin, from "OWNI" on: kind, whom, and a number, each.
const SIZE: u32 = 48;
const FIRST: u32 = 21;
const ROWS: usize = 256;
const MOST: u32 = ROWS as u32 - FIRST;
const ROW: u32 = 28;
/// Where the game's code names the address of its table.
const NAMED: [[(u32, u32); 21]; 3] = [
    [(0x8065_ED44, 0x8065_ED60), (0x8066_0400, 0x8066_0410), (0x8072_9A88, 0x8072_9A8C), (0x8077_B430, 0x8077_B438), (0x8078_7FC0, 0x8078_7FD0), (0x8078_8954, 0x8078_8958), (0x8078_F264, 0x8078_F268), (0x8078_FF14, 0x8078_FF18), (0x8078_FF4C, 0x8078_FF50), (0x8079_0B28, 0x8079_0B34), (0x8079_0BFC, 0x8079_0C04), (0x807A_BFDC, 0x807A_BFE4), (0x807A_CC54, 0x807A_CC64), (0x807A_D994, 0x807A_D9A0), (0x807A_D9F4, 0x807A_DA08), (0x807A_DD60, 0x807A_DD64), (0x807A_DE38, 0x807A_DE3C), (0x807A_DEAC, 0x807A_DEB8), (0x807A_DEE4, 0x807A_DEF0), (0x807A_E108, 0x807A_E10C), (0x807A_E11C, 0x807A_E124)],
    [(0x8065_E0BC, 0x8065_E0D8), (0x8065_F778, 0x8065_F788), (0x8073_3C40, 0x8073_3C44), (0x8076_EF58, 0x8076_EF60), (0x8079_0FCC, 0x8079_0FDC), (0x8079_1960, 0x8079_1964), (0x8079_8270, 0x8079_8274), (0x8079_8F20, 0x8079_8F24), (0x8079_8F58, 0x8079_8F5C), (0x8079_9B34, 0x8079_9B40), (0x8079_9C08, 0x8079_9C10), (0x807B_AA3C, 0x807B_AA44), (0x807B_B6B4, 0x807B_B6C4), (0x807B_C3F4, 0x807B_C400), (0x807B_C454, 0x807B_C468), (0x807B_C7C0, 0x807B_C7C4), (0x807B_C898, 0x807B_C89C), (0x807B_C90C, 0x807B_C918), (0x807B_C944, 0x807B_C950), (0x807B_CB68, 0x807B_CB6C), (0x807B_CB7C, 0x807B_CB84)],
    [(0x8065_D728, 0x8065_D744), (0x8065_EDE4, 0x8065_EDF4), (0x8073_32AC, 0x8073_32B0), (0x8076_E5C4, 0x8076_E5CC), (0x8079_0638, 0x8079_0648), (0x8079_0FCC, 0x8079_0FD0), (0x8079_78DC, 0x8079_78E0), (0x8079_858C, 0x8079_8590), (0x8079_85C4, 0x8079_85C8), (0x8079_91A0, 0x8079_91AC), (0x8079_9274, 0x8079_927C), (0x807B_A0A8, 0x807B_A0B0), (0x807B_AD20, 0x807B_AD30), (0x807B_BA60, 0x807B_BA6C), (0x807B_BAC0, 0x807B_BAD4), (0x807B_BE2C, 0x807B_BE30), (0x807B_BF04, 0x807B_BF08), (0x807B_BF78, 0x807B_BF84), (0x807B_BFB0, 0x807B_BFBC), (0x807B_C1D4, 0x807B_C1D8), (0x807B_C1E8, 0x807B_C1F0)],
];
const HERE: [(u32, u32); 21] = NAMED[REGION];
const OLD: u32 = at!(0x809B_EE98);
const DECIDE: u32 = at!(0x807A_C9CC);
const PICTURE: u32 = at!(0x8083_BEA4);
#[repr(align(32))]
#[allow(dead_code)]
struct Table([u32; 7 * ROWS]);
static mut TABLE: Table = Table([0; 7 * ROWS]);
static mut ITEMS: (u32, u32) = (0, 0);
/// Who used what and hasn't got its effects yet: racer and number, one more than it is so that 0 is nothing.
static mut USED: [u32; 12] = [0; 12];
/// Letters to mods in Rust: how many were written so far, then the last sixteen of them: the effect's name as a number
/// and who it's for, then who used the item and the value.
static mut MAIL: [u32; 33] = [0; 33];

/// Called when the race data loads. The game's code stays as it is until a distribution brings items.
pub fn load(file: u32) {
    let n = if file != 0 && r32(file) == 0x4F57_4E49 { r32(file + 4).min(MOST) } else { 0 };
    unsafe { ITEMS = (file + 8, n); USED = [0; 12]; }
    poke(&raw const HEAD as u32 + 20, &raw const MAIL as u32);
    if n == 0 || r32(HERE[1].0) == upper(r32(HERE[1].0), table()) && r32(HERE[1].1) & 0xFFFF == table() & 0xFFFF { return; }
    for i in 0..19 * 7 { poke(table() + 4 * i, r32(OLD + 4 * i)); }
    for (a, b) in HERE { poke(a, upper(r32(a), table())); poke(b, r32(b) & 0xFFFF_0000 | table() & 0xFFFF); code_changed(a, 4); code_changed(b, 4); }
    keep(3, PICTURE);
    hook(11, &[at!(0x807A_B700)], decide as *const () as u32, 1);
    hook(12, &[PICTURE], picture as *const () as u32, 0);
}
fn table() -> u32 { &raw const TABLE as u32 }
fn upper(code: u32, to: u32) -> u32 { code & 0xFFFF_0000 | to.wrapping_add(0x8000) >> 16 }
fn item(id: u32) -> Option<u32> { let (at, n) = unsafe { ITEMS }; (id >= FIRST && id < FIRST + n).then(|| at + (id - FIRST) * SIZE) }
/// The race's own dice: a replay is the race driven again with the same buttons, and has to roll the same.
fn dice(n: u32) -> u32 {
    let r = r32(at!(0x809B_8F70)); let own = if r == 0 { 0 } else { r32(r + 4) }; if own == 0 { return 0; }
    let f: extern "C" fn(u32, u32) -> u32 = unsafe { transmute(at!(0x8054_F5AC) as usize) }; f(own, n) % n
}
/// What an item box gives. The game decides first, so that its own bookkeeping goes on.
extern "C" fn decide(slots: u32, kind: u32, place: u32, human: u32, triple: u32, player: u32) -> u32 {
    let f: extern "C" fn(u32, u32, u32, u32, u32, u32) -> u32 = unsafe { transmute(DECIDE as usize) };
    let theirs = f(slots, kind, place, human, triple, player);
    // others online may not have these items, and nothing in what's sent tells them
    if rules::now().online || unsafe { ITEMS.1 } == 0 { return theirs; }
    let ids = FIRST..FIRST + unsafe { ITEMS.1 };
    let chance = |id: u32| item(id).map_or(0, |i| if human & 0xFF == 0 && r8(i + 1) & 1 == 0 { 0 } else { r16(i + 20 + 2 * (place & 0xFF).clamp(1, 12) - 2) as u32 });
    // together more than always: then they share it
    let mut all = 0; for id in ids.clone() { all += chance(id); }
    let mut roll = dice(all.max(1000));
    for id in ids { let c = chance(id); if roll < c { return id; } roll -= c; }
    theirs
}
extern "C" fn picture(id: u32, count: u32) -> u32 {
    if let Some(i) = item(id) { return i + 4; }
    let f: extern "C" fn(u32, u32) -> u32 = unsafe { transmute((BRIDGES + 24) as usize) }; f(id, count)
}
/// The game calls this when someone uses one of them.
extern "C" fn used(player: u32) {
    let hand = player + 0x88; let (id, who) = (r32(hand + 4), r8(player + 0x18) as usize);
    if who < 12 && item(id).is_some() { unsafe { USED[who] = id; } }
    let f: extern "C" fn(u32, u32) = unsafe { transmute(at!(0x807A_DF1C) as usize) }; f(hand, 1);
}
fn info(who: u32) -> u32 { let r = r32(at!(0x809B_8F70)); if r == 0 { return 0; } let l = r32(r + 12); if l == 0 { 0 } else { r32(l + 4 * who) } }
/// The game's table of pointers to the parts of a racer's kart.
fn parts(who: u32) -> u32 { let k = r32(at!(0x809B_D110)); if k == 0 { return 0; } let l = r32(k + 0x20); if l == 0 { return 0; } let p = r32(l + 4 * who); if p == 0 { 0 } else { r32(p) } }
fn body(parts: u32) -> u32 { let b = r32(parts + 8); if b == 0 { return 0; } let c = r32(b + 0x90); if c == 0 { 0 } else { r32(c + 4) } }
/// Every frame: rows for the items, and the effects of those that were used.
pub fn think() {
    let (_, n) = unsafe { ITEMS }; if n == 0 || r32(at!(0x809B_8F70)) == 0 || r32(at!(0x809B_D110)) == 0 || r32(at!(0x809B_EE20)) == 0 { return; }
    // used at once and with nothing to carry behind, as a mushroom is
    for id in FIRST..FIRST + n { let to = table() + id * ROW; if r32(to + 24) != used as *const () as u32 { for k in 0..7 { poke(to + 4 * k, r32(table() + 4 * ROW + 4 * k)); } poke(to + 8, item(id).map_or(1, |i| r8(i).max(1) as u32)); poke(to + 24, used as *const () as u32); } }
    let racers = (rules::now().racers).min(12);
    for me in 0..racers {
        let id = unsafe { core::mem::take(&mut (*(&raw mut USED))[me as usize]) }; let Some(i) = item(id) else { continue };
        let mine = r8(info(me) + 0x20); let ahead = mine.wrapping_sub(1); let far = dice(racers.max(2) - 1);
        let effects = unsafe { ITEMS.0 } - 8 + r32(i + 44);
        for e in 0..r16(i + 2) as u32 {
            let e = effects + 4 * e; let (kind, whom, by) = (r8(e), r8(e + 1), r16(e + 2) as i16 as i32);
            for who in 0..racers {
                let place = r8(info(who) + 0x20);
                let meant = match whom { 0 => who == me, 1 => place == ahead, 2 => place < mine, 3 => who != me, 4 => place == 1, 5 => place > mine, 6 => true, _ => who == (me + 1 + far) % racers };
                if !meant { continue; }
                // the name is in the entry behind it
                if kind == 13 { let m = unsafe { &mut *(&raw mut MAIL) }; let k = m[0] as usize % 16; m[1 + 2 * k] = r32(e + 4) << 8 | who; m[2 + 2 * k] = me << 16 | r16(e + 2) as u32; m[0] += 1; } else { act(kind, by, who, me); }
            }
        }
    }
}
fn act(kind: u8, by: i32, who: u32, from: u32) {
    let p = parts(who); if p == 0 { return; } let (moves, body) = (r32(p + 0x28), body(p)); if moves == 0 || body == 0 { return; }
    let on = |f: u32, v: u32| { let f: extern "C" fn(u32, u32) = unsafe { transmute(f as usize) }; f(moves, v) };
    let add = |a: u32, v: f32| poke(a, (f32::from_bits(r32(a)) + v).to_bits());
    match kind {
        1 => { poke(body + 0x78, (by as f32).to_bits()); add(body + 0x6C, 30.); }
        2 => on(at!(0x8057_8B74), 0),
        3 => on(at!(0x8057_9A04), 0),
        4 => on(at!(0x8057_A2B0), 0),
        5 => on(at!(0x8057_B1F4), 1),
        6 => {
            let d = r32(p + 0x2C); let mut done = 0u32;
            let f: extern "C" fn(u32, u32, u32, u32, *mut u32, u32, u32) -> u32 = unsafe { transmute(at!(0x8056_325C) as usize) }; if d != 0 { f(d, by as u32, 0, 1, &mut done, from, 0); }
        }
        7 => { let c = r32(p + 0x30); let f: extern "C" fn(u32) = unsafe { transmute(at!(0x8056_ECB0) as usize) }; if c != 0 { f(c); } }
        8 => on(at!(0x8057_B8C8), by.clamp(0, 600) as u32),
        9 => { let v = (f32::from_bits(r32(moves + 0x20)) * by as f32 / 100.).clamp(-150., 150.); poke(moves + 0x20, v.to_bits()); }
        10 | 11 => { let hand = r32(r32(at!(0x809B_EE20)) + 0x14); if hand != 0 { let h = hand + who * 0x248 + 0x88; let (id, n) = (r32(h + 4), r32(h + 8)); poke(h + 4, 20); poke(h + 8, 0); if kind == 11 && n > 0 && who != from { let h = hand + from * 0x248 + 0x88; if r32(h + 8) == 0 { poke(h + 4, id); poke(h + 8, n); } } } }
        12 => { let hand = r32(r32(at!(0x809B_EE20)) + 0x14); if hand != 0 && (0..19).contains(&by) { let h = hand + who * 0x248 + 0x88; if r32(h + 8) == 0 { poke(h + 4, by as u32); poke(h + 8, r32(table() + by as u32 * ROW + 8).clamp(1, 3)); } } }
        _ => {}
    }
}
