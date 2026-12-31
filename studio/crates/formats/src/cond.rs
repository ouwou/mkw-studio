//! Objects that only appear under conditions, as tracks made for LE-CODE have them.
//! An object's flags say in their top four bits whether its second number is a condition (1) or not (0).
//! That second number is a ready-made question, or the number of a row that asks several.
use crate::kmp::{get_u16, set_u16};

pub const FLAGS: usize = 58;
const REF: usize = 2;
/// The object's number carries this when the plain game, which can't read conditions, should leave it out.
pub const HIDDEN: u16 = 0x1000;
/// Ready-made questions, in pairs: each one is followed by its opposite.
pub const READY: [(u16, &str); 58] = [
    (0x1001, "Always"), (0x1000, "Never"),
    (0x1002, "One player here"), (0x1003, "Two or more players here"),
    (0x102E, "Exactly 2 players here"), (0x102F, "1, 3 or 4 players here"), (0x1030, "Exactly 3 players here"), (0x1031, "1, 2 or 4 players here"),
    (0x1032, "4 players here"), (0x1033, "1 to 3 players here"), (0x1034, "1 or 2 players here"), (0x1035, "3 or 4 players here"),
    (0x1036, "1 or 3 players here"), (0x1037, "2 or 4 players here"), (0x1038, "1 or 4 players here"), (0x1039, "2 or 3 players here"),
    (0x1004, "Offline"), (0x1005, "Online"),
    (0x1006, "6 racers at most"), (0x1007, "7 racers or more"), (0x1008, "9 racers at most"), (0x1009, "10 racers or more"),
    (0x100A, "12 racers at most"), (0x100B, "13 racers or more"), (0x100C, "18 racers at most"), (0x100D, "19 racers or more"),
    (0x100E, "7 to 9 racers"), (0x100F, "Not 7 to 9 racers"), (0x1010, "7 to 12 racers"), (0x1011, "Not 7 to 12 racers"),
    (0x1012, "7 to 18 racers"), (0x1013, "Not 7 to 18 racers"), (0x1014, "10 to 12 racers"), (0x1015, "Not 10 to 12 racers"),
    (0x1016, "10 to 18 racers"), (0x1017, "Not 10 to 18 racers"), (0x1018, "13 to 18 racers"), (0x1019, "Not 13 to 18 racers"),
    (0x101A, "Time trial"), (0x101B, "Not a time trial"), (0x101C, "Battle"), (0x101D, "Race"),
    (0x101E, "Balloon battle"), (0x101F, "Not a balloon battle"), (0x1020, "Coin battle"), (0x1021, "Not a coin battle"),
    (0x1022, "Versus race"), (0x1023, "Not a versus race"), (0x1024, "Item rain"), (0x1025, "No item rain"),
    (0x1026, "The object's setting 5 isn't 0"), (0x1027, "The object's setting 5 is 0"), (0x1028, "The object's setting 6 isn't 0"), (0x1029, "The object's setting 6 is 0"),
    (0x102A, "The object's setting 7 isn't 0"), (0x102B, "The object's setting 7 is 0"), (0x102C, "The object's setting 8 isn't 0"), (0x102D, "The object's setting 8 is 0"),
];
/// Questions only the makers of LE-CODE itself use.
const TEST: [(u16, &str); 4] = [(0x1900, "Test build of LE-CODE"), (0x1901, "Finished build of LE-CODE"), (0x1902, "LE-CODE's test value is set"), (0x1903, "LE-CODE's test value isn't set")];
/// The bits of a question about the engine class.
pub const CLASSES: [(u8, &str); 7] = [(2, "50cc"), (4, "100cc"), (8, "150cc"), (16, "200cc"), (32, "Mirror"), (64, "Mirror 200cc"), (1, "Battle")];
/// Who races, as rows that ask about races and battles have it.
pub const WHO: [(u16, &str); 16] = [
    (1, "offline with 1 player"), (2, "offline with 2 players"), (4, "offline with 3 players"), (8, "offline with 4 players"),
    (0x10, "online, 6 racers at most, 1 here"), (0x20, "online, 6 racers at most, 2 here"), (0x40, "online, 7 to 9 racers, 1 here"), (0x80, "online, 7 to 9 racers, 2 here"),
    (0x100, "online, 10 to 12 racers, 1 here"), (0x200, "online, 10 to 12 racers, 2 here"), (0x400, "online, 13 to 18 racers, 1 here"), (0x800, "online, 13 to 18 racers, 2 here"),
    (0x1000, "online, 19 racers or more, 1 here"), (0x2000, "online, 19 racers or more, 2 here"), (0x4000, "time trial"), (0x8000, "reserved"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    /// One of the questions in `READY`.
    Ready(u16),
    /// Any of these engine classes.
    Class(u8),
    /// Any of these eight courses of events, one of which is drawn by lot before each race.
    Lot(u8),
    /// All of these.
    All(Vec<When>),
    /// At least one of these.
    Any(Vec<When>),
    /// Races of these kinds: versus, item rain.
    Race([u16; 2]),
    /// Battles and races of these kinds: balloons, coins, versus, item rain.
    Battle([u16; 4]),
    /// Something else, kept as it is.
    Other(u16),
}
use When::*;
impl When {
    fn plain(n: u16) -> When {
        match n { 0x1F00..=0x1FFF => Lot(n as u8), 0x1E00..=0x1E7F => Class(n as u8), _ if READY.iter().chain(&TEST).any(|x| x.0 == n) => Ready(n), _ => Other(n) }
    }
    /// The number of a question that needs no row of its own.
    pub fn number(&self) -> Option<u16> { match self { Ready(n) | Other(n) => Some(*n), Class(b) => Some(0x1E00 | *b as u16), Lot(b) => Some(0x1F00 | *b as u16), _ => None } }
    /// The opposite, where it can be asked without a row of its own.
    pub fn not(&self) -> Option<When> {
        match self { Ready(n) => READY.iter().position(|x| x.0 == *n).map(|i| Ready(READY[i ^ 1].0)), Class(b) => Some(Class(!b & 127)), Lot(b) => Some(Lot(!b)), _ => None }
    }
    pub fn text(&self) -> String {
        let list = |l: &[When], and: &str| if l.is_empty() { "Never".into() } else { l.iter().map(When::text).collect::<Vec<_>>().join(and) };
        let who = |b: u16| match b { 0xFFFF | 0x7FFF | 0x3FFF => "always".into(), 0 => "never".into(), 15 => "offline".into(), 0x3FF0 => "online".into(), _ => WHO.iter().filter(|x| x.0 & b != 0).map(|x| x.1).collect::<Vec<_>>().join(", ") };
        match self {
            Ready(n) => READY.iter().chain(&TEST).find(|x| x.0 == *n).map_or("?", |x| x.1).into(),
            Class(127) => "In every engine class".into(), Class(0) => "Never".into(),
            Class(b) => format!("In {}", CLASSES.iter().filter(|x| x.0 & b != 0).map(|x| x.1).collect::<Vec<_>>().join(", ")),
            Lot(255) => "In every draw".into(), Lot(0) => "Never".into(),
            Lot(b) => format!("By lot: {} of 8 ({})", b.count_ones(), (0..8).filter(|i| b >> i & 1 == 1).map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(", ")),
            All(l) => list(l, " and "), Any(l) => list(l, " or "),
            Race(m) => format!("Versus: {}. Item rain: {}", who(m[0]), who(m[1])),
            Battle(m) => format!("Balloons: {}. Coins: {}. Versus: {}. Item rain: {}", who(m[0]), who(m[1]), who(m[2]), who(m[3])),
            Other(n) => format!("Unknown condition 0x{n:X}"),
        }
    }
}
/// Rows that only hold a question for others. They are never seen in a race.
pub fn is_question(r: &[u8]) -> bool { matches!(get_u16(r, 0) >> 12, 2 | 3 | 4 | 6) && get_u16(r, FLAGS) >> 12 == 1 }
fn asked(r: &[u8]) -> When {
    let v = |i: usize| get_u16(r, 42 + 2 * i);
    match get_u16(r, 0) >> 12 {
        // a place for later kinds of races is filled with copies of the ones before
        2 => Race([v(0), v(1)]), 3 => Battle([v(0), v(1), v(2), v(3)]),
        k => { let l = (0..8).map(v).filter(|n| *n != 0).map(When::plain).collect(); if k == 4 { Any(l) } else { All(l) } }
    }
}
/// When a row's object appears. None: always, as far as conditions go.
pub fn read(rows: &[Vec<u8>], i: usize) -> Option<When> {
    let r = rows.get(i)?; if get_u16(r, FLAGS) >> 12 != 1 || is_question(r) { return None; }
    let n = get_u16(r, REF); if n == 0 { return None; }
    Some(match n >> 12 { 1 => When::plain(n), _ => rows.iter().find(|q| is_question(q) && get_u16(q, 0) == n).map_or(Other(n), |q| asked(q)) })
}
/// Whether the plain game, which can't read conditions, shows it.
pub fn in_plain(r: &[u8]) -> bool { get_u16(r, 0) & HIDDEN == 0 }
pub fn set_in_plain(r: &mut [u8], on: bool) { let n = get_u16(r, 0); set_u16(r, 0, if on { n & !HIDDEN } else { n | HIDDEN }); }
/// Sets or takes away a row's condition. A question of several parts gets a row at the end, or shares one that asks the same;
/// rows nobody asks any more go. Answers with the row's place afterwards.
pub fn write(rows: &mut Vec<Vec<u8>>, i: usize, w: Option<&When>) -> Result<usize, String> {
    let old = get_u16(rows.get(i).ok_or("There's no such object.")?, REF);
    let n = match w {
        None => 0,
        Some(w) => match w.number() {
            Some(n) => n,
            None => {
                let kind = match w { Race(_) => 2u16, Battle(_) => 3, Any(_) => 4, _ => 6 };
                let mut v = [0u16; 8];
                match w {
                    Race(m) => for (k, x) in v.iter_mut().enumerate() { *x = m[k & 1]; },
                    Battle(m) => for (k, x) in v.iter_mut().enumerate() { *x = m[k & 3]; },
                    All(l) | Any(l) => { if l.len() > 8 { return Err("One question has room for eight parts.".into()); } for (x, w) in v.iter_mut().zip(l) { *x = w.number().ok_or("A question inside a question can't be stored.")?; } }
                    _ => {}
                }
                let same = rows.iter().find(|q| is_question(q) && get_u16(q, 0) >> 12 == kind && (0..8).all(|k| get_u16(q, 42 + 2 * k) == v[k])).map(|q| get_u16(q, 0));
                match same { Some(n) => n, None => {
                    let n = (0..0x1000).map(|k| kind << 12 | k).find(|n| !rows.iter().any(|q| is_question(q) && get_u16(q, 0) == *n)).ok_or("The track has no number left for another question.")?;
                    let mut q = vec![0u8; 60]; set_u16(&mut q, 0, n); set_u16(&mut q, 40, 0xFFFF); for (k, x) in v.iter().enumerate() { set_u16(&mut q, 42 + 2 * k, *x); } set_u16(&mut q, FLAGS, 0x1000); rows.push(q); n
                } }
            }
        },
    };
    let r = &mut rows[i]; let f = get_u16(r, FLAGS) & 0xFFF; set_u16(r, REF, n); set_u16(r, FLAGS, if n == 0 { f } else { f | 0x1000 }); if n == 0 { set_in_plain(r, true); }
    let mut i = i;
    if old >> 12 > 1 && old != n && !rows.iter().any(|r| !is_question(r) && get_u16(r, FLAGS) >> 12 == 1 && get_u16(r, REF) == old) && let Some(q) = rows.iter().position(|q| is_question(q) && get_u16(q, 0) == old) { rows.remove(q); if q < i { i -= 1; } }
    Ok(i)
}
/// What a race is like, for working out what stands on the track.
#[derive(Clone, Copy, Debug)]
pub struct Situation { /** Players at this console. */ pub here: u8, pub racers: u8, pub online: bool, pub trial: bool, /** 0 a race, 1 balloons, 2 coins. */ pub battle: u8, /** One bit of `CLASSES`. */ pub class: u8, /** 0 to 7. */ pub lot: u8, pub rain: bool }
impl Default for Situation { fn default() -> Self { Self { here: 1, racers: 12, online: false, trial: false, battle: 0, class: 8, lot: 0, rain: false } } }
impl Situation {
    fn who(&self) -> u16 { if self.trial { return 0x4000; } if !self.online { return 1 << self.here.clamp(1, 4) - 1; } let k = match self.racers { ..=6 => 0, 7..=9 => 1, 10..=12 => 2, 13..=18 => 3, _ => 4 }; 0x10 << (2 * k + (self.here > 1) as u32) }
    fn met(&self, w: &When, r: &[u8]) -> bool {
        let (n, h) = (self.racers, self.here);
        match w {
            Ready(q) => { let q = *q; let set = |k: usize| get_u16(r, 42 + 2 * (k - 1)) != 0;
                match q {
                    0x1000 => false, 0x1001 => true, 0x1002 => h == 1, 0x1003 => h > 1, 0x1004 => !self.online, 0x1005 => self.online, 0x1006 => n <= 6, 0x1007 => n > 6, 0x1008 => n <= 9, 0x1009 => n > 9, 0x100A => n <= 12, 0x100B => n > 12, 0x100C => n <= 18, 0x100D => n > 18,
                    0x100E..=0x1019 => { let (a, b) = [(7, 9), (7, 12), (7, 18), (10, 12), (10, 18), (13, 18)][(q - 0x100E) as usize / 2]; (a..=b).contains(&n) == (q & 1 == 0) }
                    0x101A | 0x101B => self.trial == (q & 1 == 0), 0x101C | 0x101D => (self.battle > 0) == (q & 1 == 0), 0x101E | 0x101F => (self.battle == 1) == (q & 1 == 0), 0x1020 | 0x1021 => (self.battle == 2) == (q & 1 == 0),
                    0x1022 | 0x1023 => (self.battle == 0 && !self.trial) == (q & 1 == 0), 0x1024 | 0x1025 => self.rain == (q & 1 == 0),
                    0x1026..=0x102D => set(5 + (q - 0x1026) as usize / 2) == (q & 1 == 0),
                    0x102E..=0x1039 => { const M: [u8; 12] = [0b0010, 0b1101, 0b0100, 0b1011, 0b1000, 0b0111, 0b0011, 0b1100, 0b0101, 0b1010, 0b1001, 0b0110]; M[(q - 0x102E) as usize] >> (h.clamp(1, 4) - 1) & 1 == 1 },
                    0x1901 | 0x1903 => true, _ => false,
                } }
            Class(b) => b & if self.battle > 0 { 1 } else { self.class } != 0, Lot(b) => b >> self.lot & 1 == 1,
            All(l) => !l.is_empty() && l.iter().all(|w| self.met(w, r)), Any(l) => l.iter().any(|w| self.met(w, r)),
            Race(m) => self.battle == 0 && m[self.rain as usize] & self.who() != 0,
            Battle(m) => m[match self.battle { 1 => 0, 2 => 1, _ => 2 + self.rain as usize }] & self.who() != 0,
            Other(_) => false,
        }
    }
    /// Whether an object stands on the track.
    pub fn shows(&self, rows: &[Vec<u8>], i: usize) -> bool {
        let r = &rows[i]; if is_question(r) { return false; }
        let f = get_u16(r, FLAGS); f & [1, 2, 4, 4][self.here.clamp(1, 4) as usize - 1] != 0 && read(rows, i).map_or(true, |w| self.met(&w, r))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: u16) -> Vec<u8> { let mut r = vec![0; 60]; set_u16(&mut r, 0, id); set_u16(&mut r, FLAGS, 63); r }
    #[test]
    fn opposites_are_opposites() {
        for h in 1..=4 { for racers in [1, 6, 7, 9, 10, 12, 13, 18, 19, 24] { for online in [false, true] { for (trial, battle) in [(false, 0), (true, 0), (false, 1), (false, 2)] {
            let s = Situation { here: h, racers, online, trial, battle, rain: h == 2, ..Default::default() };
            for (n, name) in READY { let w = Ready(n); assert_ne!(s.met(&w, &row(101)), s.met(&w.not().unwrap(), &row(101)), "{name}"); }
        } } } }
    }
    #[test]
    fn conditions_come_back() {
        let mut k: Vec<Vec<u8>> = vec![row(101), row(102), row(103)]; let start = k.clone();
        for w in [Ready(0x101A), Class(8 | 32), Lot(0b11), All(vec![Class(8), Ready(0x101B)]), Any(vec![Lot(1), Ready(0x1005)]), Race([0x11, 1]), Battle([1, 2, 4, 8])] {
            for i in 0..3 { assert_eq!(write(&mut k, i, Some(&w)).unwrap(), i); assert_eq!(read(&k, i), Some(w.clone())); }
            assert_eq!(k.len(), 3 + w.number().is_none() as usize, "one question for all three, none left over"); assert!(!w.text().is_empty());
        }
        for i in 0..3 { write(&mut k, i, None).unwrap(); } assert_eq!(k, start);
        write(&mut k, 0, Some(&All(vec![Class(8), Ready(0x101B)]))).unwrap(); let q = k.pop().unwrap(); k.insert(0, q);
        assert_eq!(write(&mut k, 1, None).unwrap(), 0); assert_eq!(k, start);
    }
    #[test]
    fn a_race_shows_the_right_things() {
        let mut k = vec![row(101), row(102)]; write(&mut k, 0, Some(&All(vec![Class(4), Ready(0x101B)]))).unwrap(); write(&mut k, 1, Some(&Lot(2))).unwrap();
        let s = Situation::default(); let c = Situation { class: 4, lot: 1, ..s }; assert!(!s.shows(&k, 0) && c.shows(&k, 0) && !Situation { trial: true, ..c }.shows(&k, 0)); assert!(!s.shows(&k, 1) && c.shows(&k, 1) && !c.shows(&k, 2));
    }
}
