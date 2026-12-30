//! Time trial ghosts (.rkg): who drove what, the times, and every button for every sixtieth of a second.
type Result<T> = std::result::Result<T, String>;
use crate::archive::{be32, yaz0_pack, yaz0_unpack};

/// What was held for one sixtieth of a second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame { /** See the constants. */ pub on: u8, /** 0 to 14, 7 is the middle. */ pub x: u8, pub y: u8, /** 1 up, 2 down, 3 left, 4 right. */ pub trick: u8 }
impl Default for Frame { fn default() -> Self { Self { on: 0, x: 7, y: 7, trick: 0 } } }
pub const GAS: u8 = 1;
pub const BRAKE: u8 = 2;
pub const ITEM: u8 = 4;
pub const DRIFT: u8 = 8;
#[derive(Clone, PartialEq, Debug)]
pub struct Ghost {
    /// The first part of the file as it was: it also holds the driver's Mii and things only the online rankings use.
    head: Vec<u8>,
    pub frames: Vec<Frame>,
}
pub const HEAD: usize = 0x88;
/// The game sets this much aside for a ghost that isn't packed.
pub const ROOM: usize = 0x2800;
fn crc16(b: &[u8]) -> u16 { b.iter().fold(0u16, |c, x| (0..8).fold(c ^ (*x as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 })) }
fn crc32(b: &[u8]) -> u32 { !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
/// Runs of equal values, each with how long it lasts.
fn runs(v: impl Iterator<Item = u8>, most: usize) -> Vec<(u8, usize)> {
    let mut out: Vec<(u8, usize)> = vec![];
    for x in v { match out.last_mut() { Some(l) if l.0 == x && l.1 < most => l.1 += 1, _ => out.push((x, 1)) } }
    out
}
impl Ghost {
    /// Someone who hasn't driven yet.
    pub fn new(character: u8, vehicle: u8) -> Self { let mut head = vec![0; HEAD]; head[..4].copy_from_slice(b"RKGD"); let mut g = Self { head, frames: vec![] }; g.set_driver(character, vehicle); g.set_name("Player"); g.set_laps(&[60_000; 3]); g.bits(8, 9, 4, 3); g.bits(12, 18, 7, 1); g }
    pub fn parse(b: &[u8]) -> Result<Self> {
        if b.len() < HEAD + 8 || &b[..4] != b"RKGD" { return Err("This isn't a ghost (.rkg).".into()); }
        let head = b[..HEAD].to_vec(); let info = be32(b, 12)?;
        let own; let i: &[u8] = if info >> 27 & 1 == 1 { let n = be32(b, HEAD)? as usize; let mut z = b.get(HEAD + 4..HEAD + 4 + n).ok_or("The ghost's buttons are cut off.")?.to_vec(); if z.starts_with(b"Yaz1") { z[3] = b'0'; } own = yaz0_unpack(&z)?; &own } else { b.get(HEAD..HEAD + (info & 0xFFFF) as usize).ok_or("The ghost's buttons are cut off.")? };
        let n: Vec<usize> = i.get(..6).ok_or("The ghost has no buttons.")?.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]]) as usize).collect();
        let mut at = 8; let mut part = |n: usize, long: bool| -> Result<Vec<u8>> { let r = i.get(at..at + 2 * n).ok_or("The ghost's buttons are cut off.")?; at += 2 * n; Ok(r.chunks(2).flat_map(|c| if long { std::iter::repeat_n(c[0] >> 4, ((c[0] & 15) as usize) << 8 | c[1] as usize) } else { std::iter::repeat_n(c[0], c[1] as usize) }).collect()) };
        let (on, stick, trick) = (part(n[0], false)?, part(n[1], false)?, part(n[2], true)?);
        let frames = (0..on.len().max(stick.len()).max(trick.len())).map(|k| { let s = stick.get(k).copied().unwrap_or(0x77); Frame { on: on.get(k).copied().unwrap_or(0), x: s >> 4, y: s & 15, trick: trick.get(k).copied().unwrap_or(0) } }).collect();
        Ok(Self { head, frames })
    }
    fn inputs(&self) -> Vec<u8> {
        let (a, b, c) = (runs(self.frames.iter().map(|f| f.on), 255), runs(self.frames.iter().map(|f| f.x << 4 | f.y & 15), 255), runs(self.frames.iter().map(|f| f.trick), 4095));
        let mut o: Vec<u8> = [a.len(), b.len(), c.len(), 0].iter().flat_map(|n| (*n as u16).to_be_bytes()).collect();
        for (v, n) in a.into_iter().chain(b) { o.extend([v, n as u8]); } for (v, n) in c { o.extend([v << 4 | (n >> 8) as u8, n as u8]); } o
    }
    fn done(&self, body: Vec<u8>, packed: bool, inputs: usize) -> Vec<u8> {
        let mut o = self.head.clone(); let i = u32::from_be_bytes(o[12..16].try_into().unwrap()) & !0x0800_FFFF | (packed as u32) << 27 | inputs as u32; o[12..16].copy_from_slice(&i.to_be_bytes()); let c = crc16(&o[0x3C..0x86]); o[0x86..0x88].copy_from_slice(&c.to_be_bytes()); o.extend(body); let c = crc32(&o); o.extend(c.to_be_bytes()); o
    }
    /// The file, packed as the game's own are.
    pub fn write(&self) -> Vec<u8> { let i = self.inputs(); let n = i.len(); let mut p = yaz0_pack(&i, 256); p[3] = b'1'; p.resize(p.len().next_multiple_of(4), 0); let mut b = (p.len() as u32).to_be_bytes().to_vec(); b.extend(p); self.done(b, true, n) }
    /// As the running game keeps it.
    pub fn plain(&self) -> Result<Vec<u8>> { let mut i = self.inputs(); let n = i.len(); i.resize(n.next_multiple_of(4), 0); let b = self.done(i, false, n); if b.len() > ROOM { return Err(format!("This ghost has too many changes of buttons for the game: {} bytes of {ROOM}.", b.len())); } Ok(b) }
    fn get(&self, at: usize, low: u32, n: u32) -> u32 { be32(&self.head, at).unwrap_or(0) >> low & ((1 << n) - 1) }
    fn bits(&mut self, at: usize, low: u32, n: u32, v: u32) { let m = ((1u32 << n) - 1) << low; let w = be32(&self.head, at).unwrap_or(0) & !m | v << low & m; self.head[at..at + 4].copy_from_slice(&w.to_be_bytes()); }
    /// In thousandths of a second.
    pub fn time(&self) -> u32 { (self.get(4, 25, 7) * 60 + self.get(4, 18, 7)) * 1000 + self.get(4, 8, 10) }
    pub fn course(&self) -> u32 { self.get(4, 2, 6) }
    pub fn set_course(&mut self, c: u32) { self.bits(4, 2, 6, c); }
    pub fn vehicle(&self) -> u32 { self.get(8, 26, 6) }
    pub fn character(&self) -> u32 { self.get(8, 20, 6) }
    pub fn set_driver(&mut self, character: u8, vehicle: u8) { self.bits(8, 26, 6, vehicle as u32); self.bits(8, 20, 6, character as u32); }
    /// Year, month, day.
    pub fn date(&self) -> (u32, u32, u32) { (2000 + self.get(8, 13, 7), self.get(8, 9, 4), self.get(8, 4, 5)) }
    pub fn set_date(&mut self, y: u32, m: u32, d: u32) { self.bits(8, 13, 7, y.saturating_sub(2000)); self.bits(8, 9, 4, m); self.bits(8, 4, 5, d); }
    pub fn controller(&self) -> &'static str { ["Wii Wheel", "Wii Remote and Nunchuk", "Classic Controller", "GameCube controller"].get(self.get(8, 0, 4) as usize).copied().unwrap_or("Unknown") }
    pub fn auto_drift(&self) -> bool { self.get(12, 17, 1) == 1 }
    pub fn set_auto_drift(&mut self, on: bool) { self.bits(12, 17, 1, on as u32); }
    /// 37 and 38 are the staff ghosts, which the game treats like any other.
    pub fn kind(&self) -> u32 { self.get(12, 18, 7) }
    pub fn set_kind(&mut self, k: u32) { self.bits(12, 18, 7, k); }
    pub fn laps(&self) -> Vec<u32> { (0..(self.head[16] as usize).min(5)).map(|i| { let b = &self.head[17 + 3 * i..]; let v = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32; ((v >> 17) * 60 + (v >> 10 & 127)) * 1000 + (v & 1023) }).collect() }
    /// Also makes the whole time what the laps add up to.
    pub fn set_laps(&mut self, l: &[u32]) {
        let l = &l[..l.len().min(5)]; self.head[16] = l.len() as u8;
        for i in 0..5 { let v = l.get(i).map_or(0, |t| (t / 60_000) << 17 | (t / 1000 % 60) << 10 | t % 1000); self.head[17 + 3 * i..20 + 3 * i].copy_from_slice(&v.to_be_bytes()[1..]); }
        self.set_time(l.iter().sum());
    }
    pub fn set_time(&mut self, t: u32) { self.bits(4, 25, 7, t / 60_000); self.bits(4, 18, 7, t / 1000 % 60); self.bits(4, 8, 10, t % 1000); }
    pub fn name(&self) -> String { let u: Vec<u16> = self.head[0x3E..0x52].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).take_while(|c| *c > 0).collect(); String::from_utf16_lossy(&u) }
    pub fn set_name(&mut self, n: &str) { let u: Vec<u16> = n.encode_utf16().take(10).chain([0; 10]).take(10).collect(); for (i, c) in u.into_iter().enumerate() { self.head[0x3E + 2 * i..0x40 + 2 * i].copy_from_slice(&c.to_be_bytes()); } }
}
/// 1:23.456
pub fn clock(t: u32) -> String { format!("{}:{:02}.{:03}", t / 60_000, t / 1000 % 60, t % 1000) }
/// The other way round. Also takes plain seconds.
pub fn from_clock(s: &str) -> Option<u32> { let s = s.trim(); let (m, r) = s.split_once(':').unwrap_or(("0", s)); let (m, r): (u32, f64) = (m.parse().ok()?, r.parse().ok()?); (m < 100 && (0. ..60.).contains(&r)).then(|| m * 60_000 + (r * 1000.).round() as u32) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_made_up_ghost_comes_back() {
        let mut g = Ghost::new(22, 28); g.frames = (0..5000).map(|i| Frame { on: if i % 700 < 500 { GAS } else { GAS | DRIFT }, x: (i / 90 % 15) as u8, y: 7, trick: if i % 900 == 0 { 1 } else { 0 } }).collect(); g.set_laps(&[31_234, 29_001, 28_999]); g.set_name("Zoë"); g.set_date(2026, 12, 30);
        for b in [g.write(), g.plain().unwrap()] { let r = Ghost::parse(&b).unwrap(); assert_eq!((r.frames.len(), r.time(), r.laps(), r.name(), r.character(), r.vehicle(), r.date()), (5000, 89_234, vec![31_234, 29_001, 28_999], "Zoë".into(), 22, 28, (2026, 12, 30))); assert_eq!(r.frames, g.frames); }
        assert_eq!(from_clock(&clock(89_234)), Some(89_234)); assert_eq!(from_clock("7:61"), None); assert!(Ghost::parse(b"RKGD").is_err());
    }
    #[test]
    fn the_games_own_ghosts_come_back() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/TimeAttack"); let mut n = 0;
        for f in ["ghost1", "ghost2"].iter().flat_map(|k| std::fs::read_dir(d.join(k)).into_iter().flatten().flatten()).filter(|f| f.path().extension().is_some_and(|x| x == "rkg")) {
            let b = std::fs::read(f.path()).unwrap(); let g = Ghost::parse(&b).unwrap(); let r = Ghost::parse(&g.write()).unwrap(); assert_eq!(r.frames, g.frames); assert_eq!(g.write()[..HEAD], b[..HEAD], "{:?}", f.path()); g.plain().unwrap(); assert!((g.laps().iter().sum::<u32>() as i32 - g.time() as i32).abs() <= 3); n += 1;
        }
        eprintln!("{n} ghosts read");
    }
}
