//! `lecode-*.bin`: the part of an LE-CODE mod that says which tracks its cups have, and what each track stands for.
//! Tracks keep their number wherever they are: `Race/Course/1a4.szs` is always track 0x1A4.
use crate::archive::{Result, be32};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track { /// The course whose rules it follows, 0 to 31.
    pub slot: u8, /// Number of its song in the sound archive, or 0 to 31 for a course's.
    pub music: u8, pub flags: u16 }
/// Other tracks follow it, one of which is picked by chance.
pub const HEAD: u16 = 2;
/// One of those that follow.
pub const NEXT: u16 = 4;
const FIRST: u16 = 0x0800; const LATER: u16 = 0x1000; const IN_CUP: u16 = 0x0400; const TRACK: u16 = 0x0200;
#[derive(Clone, Debug, PartialEq)]
pub struct Lecode { raw: Vec<u8>, at: usize, cups: usize, rows: usize, count: usize, slots: usize, music: usize, flags: usize, room: usize }

impl Lecode {
    pub fn parse(b: &[u8]) -> Result<Self> {
        let bad = || "This LE-CODE file is damaged.".to_owned(); if !b.starts_with(b"LECT") { return Err("This isn't an LE-CODE file.".into()); }
        let at = be32(b, 24)? as usize; if b.get(at..at + 4) != Some(b"LPAR") { return Err("This LE-CODE file has no list of tracks.".into()); }
        let o = |i: usize| be32(b, at + i).map(|x| at + x as usize); let (cups, rows, end, tracks) = (o(0x14)?, o(0x18)?, o(0x1C)?, o(0x20)?); let (slots, music, flags) = (o(0x24)?, o(0x28)?, o(0x2C)?);
        if b.get(cups..cups + 4) != Some(b"CUP2") || b.get(tracks..tracks + 4) != Some(b"CRS2") { return Err("This mod was made with a version of LE-CODE the studio doesn't know.".into()); }
        if end <= rows || music <= slots || flags <= music || b.len() < flags + (music - slots) * 2 { return Err(bad()); }
        let l = Self { raw: b.to_vec(), at, cups: cups + 4, rows, count: tracks + 4, slots, music, flags, room: music - slots }; if l.cup_count() * 16 > end - rows || l.track_count() > l.room { return Err(bad()); } Ok(l)
    }
    fn n(&self, at: usize) -> usize { be32(&self.raw, at).unwrap_or(0) as usize }
    fn put(&mut self, at: usize, v: u32) { self.raw[at..at + 4].copy_from_slice(&v.to_be_bytes()); }
    pub fn cup_count(&self) -> usize { self.n(self.cups) }
    pub fn most_cups(&self) -> usize { (self.n(self.at + 0x1C) - self.n(self.at + 0x18)) / 16 }
    pub fn track_count(&self) -> usize { self.n(self.count) }
    pub fn most_tracks(&self) -> usize { self.room }
    pub fn cups(&self) -> Vec<[u32; 4]> { (0..self.cup_count()).map(|c| std::array::from_fn(|i| self.n(self.rows + c * 16 + i * 4) as u32)).collect() }
    pub fn track(&self, i: usize) -> Track { if i >= self.room { return Track::default(); } let f = self.flags + i * 2; Track { slot: self.raw[self.slots + i], music: self.raw[self.music + i], flags: u16::from_be_bytes([self.raw[f], self.raw[f + 1]]) } }
    /// Writes one track down; the list grows if it's a new one.
    pub fn set_track(&mut self, i: usize, t: Track) -> Result<()> {
        if i >= self.room { return Err(format!("An LE-CODE mod has room for {} tracks.", self.room)); } if i >= self.track_count() { self.put(self.count, i as u32 + 1); }
        self.raw[self.slots + i] = t.slot; self.raw[self.music + i] = t.music; let f = self.flags + i * 2; self.raw[f..f + 2].copy_from_slice(&t.flags.to_be_bytes()); Ok(())
    }
    /// The tracks that are picked by chance instead of this one.
    pub fn others(&self, i: usize) -> Vec<usize> { if self.track(i).flags & HEAD == 0 { return vec![]; } (i + 1..self.track_count()).take_while(|k| self.track(*k).flags & NEXT != 0).collect() }
    /// Gives the mod these cups. Tracks that are in no cup any more lose their mark.
    pub fn set_cups(&mut self, l: &[[u32; 4]]) -> Result<()> {
        if l.is_empty() || l.len() > self.most_cups() { return Err(format!("An LE-CODE mod needs between 1 and {} cups.", self.most_cups())); }
        // only what moves in, out or between the first eight cups and the rest is marked anew
        let place = |l: &[[u32; 4]]| -> std::collections::HashMap<u32, bool> { l.iter().enumerate().rev().flat_map(|(c, r)| r.iter().map(move |t| (*t, c < 8))).collect() }; let (before, after) = (place(&self.cups()), place(l));
        for c in 0..self.cup_count().max(l.len()) { for i in 0..4 { self.put(self.rows + c * 16 + i * 4, l.get(c).map_or(0, |r| r[i])); } }
        self.put(self.cups, l.len() as u32);
        for t in before.keys().filter(|t| !after.contains_key(t)) { let mut x = self.track(*t as usize); x.flags &= !(FIRST | LATER | IN_CUP); self.set_track(*t as usize, x)?; }
        for (t, first) in after.iter().filter(|(t, f)| before.get(t) != Some(f)) { let mut x = self.track(*t as usize); x.flags = x.flags & !(FIRST | LATER) | TRACK | IN_CUP | if *first { FIRST } else { LATER }; self.set_track(*t as usize, x)?; } Ok(())
    }
    pub fn write(&self) -> Vec<u8> { self.raw.clone() }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn small() -> Vec<u8> {
        let (cups, tracks) = (16usize, 64usize); let mut b = b"LECT".to_vec(); b.resize(0x3C, 0); b[27] = 0x3C; let rows = 0x40 + 16; let crs = rows + cups * 16; let slots = crs + 16; let at = [rows - 16, rows, crs, crs, slots, slots + tracks, slots + tracks * 2];
        let mut p = b"LPAR".to_vec(); p.resize(0x14, 0); for x in at { p.extend((x as u32).to_be_bytes()); } p.resize(0x40, 0); p.extend(b"CUP2"); p.extend([0, 0, 0, 2]); p.resize(crs, 0); for i in 0..8 { p[rows + i * 4 + 3] = i as u8; }
         p.extend(b"CRS2"); p.extend([0, 0, 0, 10]); p.resize(slots + tracks * 4, 0); b.extend(p); b
    }
    #[test]
    fn cups_and_tracks_change_and_the_rest_stays() {
        let b = small(); let mut l = Lecode::parse(&b).unwrap(); assert_eq!(l.write(), b); assert_eq!(l.cups(), [[0, 1, 2, 3], [4, 5, 6, 7]]); assert_eq!((l.most_cups(), l.track_count(), l.most_tracks()), (16, 10, 64));
        l.set_track(12, Track { slot: 8, music: 117, flags: 0 }).unwrap(); assert_eq!(l.track_count(), 13); l.set_cups(&[[4, 5, 6, 12], [0, 1, 2, 3], [7, 7, 7, 7]]).unwrap(); let k = Lecode::parse(&l.write()).unwrap();
        assert_eq!(k.cups()[0], [4, 5, 6, 12]); assert_eq!(k.track(12), Track { slot: 8, music: 117, flags: 0xE00 }); l.set_cups(&[[0, 1, 2, 3]]).unwrap(); assert_eq!(l.track(12).flags, 0x200); assert_eq!(l.cup_count(), 1); assert!(l.set_track(64, Track::default()).is_err());
    }
    /// A real mod with its own cups set again is the same file.
    #[test]
    fn a_real_mod_survives() { let Some(p) = std::env::var_os("MKW_LECODE") else { return }; let b = std::fs::read(p).unwrap(); let mut l = Lecode::parse(&b).unwrap(); let c = l.cups(); l.set_cups(&c).unwrap(); let w = l.write(); let d: Vec<String> = (0..b.len()).filter(|i| w[*i] != b[*i]).map(|i| format!("{i:x}: {:x} {:x}", b[i], w[i])).collect(); println!("{} cups, {} tracks, different: {d:?}", c.len(), l.track_count()); assert!(d.is_empty()); }
}
