//! `course.lex`: settings of one track that LE-CODE reads, in parts with a name of four letters.
use crate::archive::Result;
#[derive(Clone, Debug, PartialEq)]
pub struct Lex { pub parts: Vec<([u8; 4], Vec<u8>)>, version: [u8; 4] }
/// How a cannon throws. The first three stand for the game's own three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cannon { pub speed: f32, pub height: f32, /** Where before the end it starts to slow down. */ pub slows: f32, /** The speed it slows down to, or -1. */ pub end: f32 }
pub const CANNONS: [Cannon; 3] = [Cannon { speed: 500., height: 0., slows: 6000., end: -1. }, Cannon { speed: 500., height: 5000., slows: 6000., end: -1. }, Cannon { speed: 120., height: 2000., slows: 1000., end: 45. }];
/// Where the number of your place is shown. The first rule that fits counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub offline: bool, pub online: bool, /** 0 before the start, below 0 from the last lap back, 99 every lap. */ pub lap: i8, pub from: u8, pub to: u8, pub show: bool }
fn n32(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?)) }
fn real(b: &[u8], at: usize) -> Option<f32> { n32(b, at).map(f32::from_bits) }
impl Default for Lex { fn default() -> Self { Self { parts: vec![], version: [0, 1, 0, 0] } } }
impl Lex {
    pub fn parse(b: &[u8]) -> Result<Lex> {
        if b.get(..4) != Some(b"LE-X") { return Err("This isn't a LEX file.".into()); }
        let (Some(first), Some(v)) = (n32(b, 12), b.get(4..8)) else { return Err("This LEX file ends too early.".into()); };
        let (mut at, mut parts) = (first as usize, vec![]);
        while let Some(t) = b.get(at..at + 4).filter(|t| *t != [0; 4]) {
            let n = n32(b, at + 4).ok_or("This LEX file ends too early.")? as usize;
            parts.push((t.try_into().unwrap(), b.get(at + 8..at + 8 + n).ok_or("This LEX file ends too early.")?.to_vec())); at += 8 + n.next_multiple_of(4);
        }
        Ok(Lex { parts, version: v.try_into().unwrap() })
    }
    pub fn write(&self) -> Vec<u8> {
        let mut o = b"LE-X".to_vec(); o.extend(self.version); o.extend([0, 0, 0, 0, 0, 0, 0, 16]);
        for (t, d) in &self.parts { o.extend(t); o.extend((d.len() as u32).to_be_bytes()); o.extend(d); o.resize(o.len().next_multiple_of(4), 0); }
        o.extend([0; 4]); let n = o.len() as u32; o[8..12].copy_from_slice(&n.to_be_bytes()); o
    }
    pub fn part(&self, t: &[u8; 4]) -> Option<&[u8]> { self.parts.iter().find(|p| p.0 == *t).map(|p| &p.1[..]) }
    /// Puts a part in, or takes it out.
    pub fn put(&mut self, t: &[u8; 4], d: Option<Vec<u8>>) {
        match (self.parts.iter().position(|p| p.0 == *t), d) { (Some(i), Some(d)) => self.parts[i].1 = d, (Some(i), None) => { self.parts.remove(i); } (None, Some(d)) => if t == b"SET1" { self.parts.insert(0, (*t, d)) } else { self.parts.push((*t, d)) }, _ => {} }
    }
    /// How many times further items may lie from the middle online, for each axis.
    pub fn reach(&self) -> [f32; 3] { let d = self.part(b"SET1").unwrap_or(&[]); [0, 4, 8].map(|k| real(d, k).filter(|v| *v >= 1.).unwrap_or(1.)) }
    pub fn set_reach(&mut self, v: [f32; 3]) { let mut d = self.part(b"SET1").unwrap_or(&[]).to_vec(); if d.len() < 16 { d.resize(16, 0); } for k in 0..3 { d[4 * k..4 * k + 4].copy_from_slice(&v[k].max(1.).to_be_bytes()); } self.put(b"SET1", Some(d)); }
    /// Racers may get an item before the start.
    pub fn early(&self) -> bool { self.part(b"SET1").and_then(|d| d.get(12)).is_some_and(|x| *x != 0) }
    pub fn set_early(&mut self, on: bool) { let v = self.reach(); self.set_reach(v); if let Some(p) = self.parts.iter_mut().find(|p| &p.0 == b"SET1") { p.1[12] = on as u8; } }
    pub fn cannons(&self) -> Vec<Cannon> { let d = self.part(b"CANN").unwrap_or(&[]); (0..n32(d, 0).unwrap_or(0) as usize).map_while(|i| { let a = 4 + 16 * i; Some(Cannon { speed: real(d, a)?, height: real(d, a + 4)?, slows: real(d, a + 8)?, end: real(d, a + 12)? }) }).collect() }
    pub fn set_cannons(&mut self, l: &[Cannon]) { let mut d = (l.len() as u32).to_be_bytes().to_vec(); for c in l { for v in [c.speed, c.height, c.slows, c.end] { d.extend(v.to_be_bytes()); } } self.put(b"CANN", (!l.is_empty()).then_some(d)); }
    pub fn places(&self) -> Vec<Place> { self.part(b"HIPT").unwrap_or(&[]).chunks_exact(5).filter(|r| r[0] & 3 != 0).map(|r| Place { offline: r[0] & 1 != 0, online: r[0] & 2 != 0, lap: r[1] as i8, from: r[2], to: r[3], show: r[4] != 0 }).collect() }
    pub fn set_places(&mut self, l: &[Place]) { let mut d: Vec<u8> = l.iter().flat_map(|p| [p.offline as u8 | (p.online as u8) << 1, p.lap as u8, p.from, p.to, p.show as u8]).collect(); d.resize(d.len().next_multiple_of(4), 0); self.put(b"HIPT", (!l.is_empty()).then_some(d)); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_come_back() {
        let mut x = Lex::default(); assert_eq!(Lex::parse(&x.write()).unwrap(), x);
        x.set_reach([1., 2., 3.]); x.set_early(true); let mut l = CANNONS.to_vec(); l.push(Cannon { speed: 1000., height: 9., slows: 5., end: 60. }); x.set_cannons(&l);
        let p = [Place { offline: true, online: true, lap: 99, from: 0, to: 70, show: true }, Place { offline: true, online: false, lap: -1, from: 0, to: 255, show: false }]; x.set_places(&p); x.put(b"CTDN", Some(vec![0, 60, 0, 60]));
        let b = x.write(); let y = Lex::parse(&b).unwrap(); assert_eq!(x, y); assert_eq!(y.write(), b); assert_eq!((y.reach(), y.early(), y.cannons(), y.places()), ([1., 2., 3.], true, l, p.to_vec()));
        x.set_cannons(&[]); x.set_places(&[]); assert_eq!(x.parts.len(), 2); assert!(Lex::parse(b"LE-X\0\x01\0\0").is_err() && Lex::parse(b"nope").is_err());
    }
}
