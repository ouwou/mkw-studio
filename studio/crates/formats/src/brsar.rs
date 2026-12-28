//! The archive of all sound effects and voices (.brsar): which recordings each sound plays, and changing them in place.
//!
//! Recordings keep the room they have, so the archive never grows and the game's memory always suffices.
use std::collections::{BTreeMap, BTreeSet};

use crate::archive::{Result, be32};
use crate::brstm::{factors, frame, packed, unpack};

/// One recording: a file in the archive and the place in it.
pub type Id = (u32, u32);
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Notes, Song, Recording }
#[derive(Clone, Debug)]
pub struct Effect { pub name: String, pub kind: Kind, /// What it plays and how many times faster than recorded.
    pub plays: Vec<(Id, f32)> }
#[derive(Clone, Copy, Debug)]
pub struct Wave { pub rate: u32, pub samples: u32, pub channels: usize, pub loops: Option<u32>, /// Bytes for each channel.
    pub room: usize }
pub struct Brsar { pub data: Vec<u8>, pub effects: Vec<Effect>, /// Where each recording is; the same one can be stored several times.
    waves: BTreeMap<Id, Vec<usize>> }

const CUT: &str = "The sound archive is damaged";
fn n(b: &[u8], at: usize) -> Result<usize> { be32(b, at).map(|x| x as usize).map_err(|_| CUT.into()) }
fn byte(b: &[u8], at: usize) -> Result<u8> { b.get(at).copied().ok_or_else(|| CUT.into()) }
fn f32_at(b: &[u8], at: usize) -> f32 { be32(b, at).map_or(1., f32::from_bits) }
/// The recording and speed for a key of an instrument.
fn instrument(b: &[u8], bank: usize, program: usize, key: u8) -> Option<(u32, f32)> {
    let base = bank + n(b, bank + 16).ok()? + 8;
    if program >= n(b, base).ok()? { return None; }
    let mut at = base + 4 + program * 8;
    // first split by key, then by how hard it's struck
    for value in [key, 100, 100] {
        let to = base + n(b, at + 4).ok()?;
        match byte(b, at + 1).ok()? {
            1 => {
                let own = byte(b, to + 12).ok()?;
                let tune = f32_at(b, to + 16);
                return Some((n(b, to).ok()? as u32, 2f32.powf((key as f32 - own as f32) / 12.) * if tune.is_finite() && tune > 0.1 && tune < 10. { tune } else { 1. }));
            }
            2 => { let c = byte(b, to).ok()? as usize; let k = (0..c).find(|k| b.get(to + 1 + k).is_some_and(|x| value <= *x))?; at = to + (1 + c).next_multiple_of(4) + k * 8; }
            3 => { let (lo, hi) = (byte(b, to).ok()?, byte(b, to + 1).ok()?); if value < lo || value > hi { return None; } at = to + 4 + (value - lo) as usize * 8; }
            _ => return None,
        }
    }
    None
}
/// Every (instrument, key) a sequence can play, following all of its branches.
fn notes(b: &[u8], from: usize, end: usize, start: usize) -> BTreeSet<(usize, u8)> {
    let mut out = BTreeSet::new();
    let mut todo = vec![(start, 0usize)];
    let mut seen = BTreeSet::new();
    let g = |at: usize| if at < end { b.get(at).copied().unwrap_or(0xFF) } else { 0xFF };
    let var = |at: &mut usize| { let mut v = 0usize; for _ in 0..4 { let x = g(*at); *at += 1; v = v << 7 | (x & 127) as usize; if x < 128 { break; } } v };
    while let Some((mut at, mut program)) = todo.pop() {
        for _ in 0..4000 {
            if at >= end || !seen.insert((at, program)) { break; }
            let mut c = g(at);
            at += 1;
            let (mut chance, mut random, mut given) = (false, false, false);
            while (0xA0..=0xA5).contains(&c) { match c { 0xA0 => random = true, 0xA1 => given = true, 0xA2 => chance = true, _ => {} } if c == 0xA3 || c == 0xA4 || c == 0xA5 { given = true; } c = g(at); at += 1; }
            // a random or stored value takes the place of the last number
            let last = |at: &mut usize, plain: &mut dyn FnMut(&mut usize)| if random { *at += 4 } else if given { *at += 1 } else { plain(at) };
            match c {
                0..=0x7F => { out.insert((program, c)); at += 1; last(&mut at, &mut |at| { var(at); }); }
                0x80 => last(&mut at, &mut |at| { var(at); }),
                0x81 => if random { let (lo, hi) = ((g(at) as usize) << 8 | g(at + 1) as usize, (g(at + 2) as usize) << 8 | g(at + 3) as usize); at += 4; for p in lo..=hi.min(lo + 64) { todo.push((at, p)); } if hi >= lo { break; } } else if given { at += 1 } else { program = var(&mut at) },
                0x88 | 0x89 | 0x8A => {
                    if c == 0x88 { at += 1; }
                    let to = from + ((g(at) as usize) << 16 | (g(at + 1) as usize) << 8 | g(at + 2) as usize);
                    at += 3;
                    todo.push((to, program));
                    if c == 0x89 && !chance { break; }
                }
                0xB0..=0xDF => last(&mut at, &mut |at| *at += 1),
                0xE0..=0xEF => last(&mut at, &mut |at| *at += 2),
                0xF0 => { let s = g(at); at += 2; if s >= 0xE0 { at += 1 } else { last(&mut at, &mut |at| *at += 2) } }
                0xFD | 0xFF if !chance => break,
                0xFE => at += 2,
                _ => {}
            }
        }
    }
    out
}
impl Brsar {
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let b = &data[..];
        if b.get(..4) != Some(b"RSAR") { return Err("This isn't a sound archive (.brsar)".into()); }
        let (sym, info) = (n(b, 0x10)? + 8, n(b, 0x18)? + 8);
        let list = sym + n(b, sym)?;
        let name = |i: usize| -> String { if i >= n(b, list).unwrap_or(0) { return String::new(); } let at = sym + n(b, list + 4 + i * 4).unwrap_or(0); b.get(at..).map_or(String::new(), |s| s.iter().take(64).take_while(|c| **c > 0).map(|c| *c as char).collect()) };
        let to = |at: usize| -> Result<usize> { Ok(info + n(b, at + 4)?) };
        let table = |k: usize| to(info + k * 8);
        let row = |t: usize, i: usize| to(t + 4 + i * 8);
        let (sounds, banks, groups) = (table(0)?, table(1)?, table(4)?);
        // each file, and where it and its recordings are in every group that carries it
        let mut files = BTreeMap::<u32, Vec<(usize, usize)>>::new();
        for g in 0..n(b, groups)? {
            let o = row(groups, g)?;
            let (at, waves, l) = (n(b, o + 16)?, n(b, o + 24)?, to(o + 32)?);
            for k in 0..n(b, l)? { let e = row(l, k)?; files.entry(n(b, e)? as u32).or_default().push((at + n(b, e + 4)?, waves + n(b, e + 12)?)); }
        }
        let mut waves = BTreeMap::<Id, Vec<usize>>::new();
        for (f, places) in &files {
            for (_, w) in places {
                if b.get(*w..w + 4) != Some(b"RWAR") { continue; }
                let (t, d) = (w + n(b, w + 16)?, w + n(b, w + 24)?);
                for i in 0..n(b, t + 8)? { let at = d + n(b, t + 12 + i * 12 + 4)?; if b.get(at..at + 4) == Some(b"RWAV") { waves.entry((*f, i as u32)).or_default().push(at); } }
            }
        }
        let mut effects = vec![];
        for i in 0..n(b, sounds)? {
            let o = row(sounds, i)?;
            let (file, d) = (n(b, o + 4)? as u32, to(o + 24)?);
            let mut plays = vec![];
            let kind = match byte(b, o + 22)? { 1 => Kind::Notes, 2 => Kind::Song, _ => Kind::Recording };
            if let Some((at, _)) = files.get(&file).and_then(|f| f.first()).copied() {
                let base = at + n(b, at + 16)? + 8;
                if kind == Kind::Recording && b.get(at..at + 4) == Some(b"RWSD") {
                    let k = n(b, d)?;
                    if k < n(b, base)? {
                        let w = base + n(b, base + 4 + k * 8 + 4)?;
                        let l = base + n(b, w + 20)?;
                        for j in 0..n(b, l)?.min(16) { let e = base + n(b, l + 4 + j * 8 + 4)?; let speed = f32_at(b, base + n(b, w + 4)?); plays.push(((file, n(b, e)? as u32), if speed > 0.1 && speed < 10. { speed } else { 1. })); }
                    }
                } else if kind == Kind::Notes && b.get(at..at + 4) == Some(b"RSEQ") {
                    let base = base - 8 + n(b, base)?;
                    let bank = n(b, row(banks, n(b, d + 4)?)? + 4)? as u32;
                    if let Some((bank_at, _)) = files.get(&bank).and_then(|f| f.first()) {
                        for (program, key) in notes(b, base, at + n(b, at + 16)? + n(b, at + 20)?, base + n(b, d)?) { if let Some((w, speed)) = instrument(b, *bank_at, program, key) { plays.push(((bank, w), speed)); } }
                    }
                }
            }
            plays.retain(|p| waves.contains_key(&p.0));
            let mut seen = BTreeSet::new();
            plays.retain(|p| seen.insert(p.0));
            effects.push(Effect { name: name(n(b, o)?), kind, plays });
        }
        Ok(Self { effects, waves, data })
    }
    pub fn recordings(&self) -> usize { self.waves.len() }
    fn at(&self, id: Id) -> Result<usize> { self.waves.get(&id).map(|w| w[0]).ok_or_else(|| "There is no such recording".into()) }
    /// Beginning of the description, and of each channel's description and samples.
    fn parts(&self, at: usize) -> Result<(usize, Vec<(usize, usize)>)> {
        let b = &self.data;
        let info = at + n(b, at + 16)? + 8;
        let table = info + n(b, info + 16)?;
        let data = at + n(b, at + 24)? + 8;
        (0..byte(b, info + 2)? as usize).map(|c| { let ch = info + n(b, table + c * 4)?; Ok((info + n(b, ch + 4)?, data + n(b, ch)?)) }).collect::<Result<Vec<_>>>().map(|l| (info, l))
    }
    pub fn wave(&self, id: Id) -> Result<Wave> {
        let at = self.at(id)?;
        let b = &self.data;
        let (info, ch) = self.parts(at)?;
        let end = at + n(b, at + 24)? + n(b, at + 28)?;
        if ch.is_empty() || byte(b, info)? != 2 { return Err("This recording is stored in a way the studio doesn't know".into()); }
        let count = |nib: usize| (nib / 16 * 14 + (nib % 16).saturating_sub(1)) as u32;
        let starts: Vec<usize> = ch.iter().map(|c| c.1).collect();
        let room = starts.iter().map(|s| starts.iter().filter(|x| *x > s).min().unwrap_or(&end) - s).min().unwrap_or(0) / 8 * 8;
        Ok(Wave { rate: n(b, info + 4)? as u32 >> 16, samples: count(n(b, info + 12)?).min((room / 8 * 14) as u32), channels: ch.len(), loops: (byte(b, info + 1)? > 0).then_some(count((n(b, info + 8)?).saturating_sub(1))), room })
    }
    /// Left and right samples.
    pub fn decode(&self, id: Id) -> Result<(Wave, Vec<[i16; 2]>)> {
        let w = self.wave(id)?;
        let (_, ch) = self.parts(self.at(id)?)?;
        let mut c = ch.iter().map(|(info, at)| {
            let b = &self.data;
            let i16_at = |o: usize| b.get(o..o + 2).map_or(0, |x| i16::from_be_bytes([x[0], x[1]]) as i32);
            let coef = std::array::from_fn(|k| [i16_at(info + k * 4), i16_at(info + k * 4 + 2)]);
            let (mut a, mut p, mut out) = (i16_at(info + 36), i16_at(info + 38), vec![]);
            unpack(b.get(*at..at + packed(w.samples as u64) as usize).ok_or(CUT)?, &coef, &mut a, &mut p, &mut out);
            out.resize(w.samples as usize, 0);
            Ok(out)
        }).collect::<Result<Vec<Vec<i16>>>>()?.into_iter();
        let l = c.next().unwrap_or_default();
        let r = c.next();
        Ok((w, l.iter().enumerate().map(|(i, x)| [*x, r.as_ref().map_or(*x, |r| r[i])]).collect()))
    }
    /// The recording as it is stored: the channels' descriptions and samples.
    pub fn stored(&self, id: Id) -> Result<Vec<u8>> {
        let w = self.wave(id)?; let (info, ch) = self.parts(self.at(id)?)?; let mut out = self.data.get(info..info + 16).ok_or(CUT)?.to_vec();
        for (ad, at) in ch { out.extend(self.data.get(ad..ad + 46).ok_or(CUT)?); out.extend(self.data.get(at..at + w.room).ok_or(CUT)?); } Ok(out)
    }
    /// Takes a recording over from another copy of the same archive, exactly as it is there.
    pub fn copy_from(&mut self, from: &Self, id: Id) -> Result<()> {
        let b = from.stored(id)?; for at in self.waves.get(&id).ok_or("There is no such recording")?.clone() {
            let (info, ch) = self.parts(at)?; let room = (b.len() - 16) / ch.len().max(1); if ch.is_empty() || (b.len() - 16) % ch.len() > 0 || room < 46 { return Err("The two archives hold different recordings".into()); }
            self.data[info..info + 16].copy_from_slice(&b[..16]); for (c, (ad, to)) in b[16..].chunks_exact(room).zip(ch) { self.data[ad..ad + 46].copy_from_slice(&c[..46]); self.data.get_mut(to..to + room - 46).ok_or(CUT)?.copy_from_slice(&c[46..]); }
        } Ok(())
    }
    /// How many samples fit into a recording's place.
    pub fn fits(&self, id: Id) -> Result<usize> { Ok(self.wave(id)?.room / 8 * 14) }
    /// Puts other samples in a recording's place, wherever it's stored. A looping one repeats as a whole.
    pub fn replace(&mut self, id: Id, rate: u32, s: &[[i16; 2]]) -> Result<()> {
        let w = self.wave(id)?;
        if s.is_empty() || s.len() > self.fits(id)? || !(2000..=48000).contains(&rate) { return Err("This sound doesn't fit in the place of the original".into()); }
        let nib = (s.len() / 14 * 16 + if s.len() % 14 > 0 { s.len() % 14 + 1 } else { 0 }) as u32 - (s.len() % 14 == 0) as u32;
        let done: Vec<_> = (0..w.channels).map(|c| {
            let v: Vec<i16> = s.iter().map(|x| if w.channels > 1 { x[c] } else { ((x[0] as i32 + x[1] as i32) / 2) as i16 }).collect();
            let coef = factors(&v);
            let mut p = [0i32; 2];
            (coef, v.chunks(14).flat_map(|f| frame(f, &coef, &mut p)).collect::<Vec<u8>>())
        }).collect();
        for at in self.waves[&id].clone() {
            let (info, ch) = self.parts(at)?;
            self.data[info + 4..info + 6].copy_from_slice(&(rate as u16).to_be_bytes());
            self.data[info + 8..info + 12].copy_from_slice(&2u32.to_be_bytes());
            self.data[info + 12..info + 16].copy_from_slice(&nib.to_be_bytes());
            for ((coef, d), (ad, to)) in done.iter().zip(ch) {
                for (k, v) in coef.iter().flatten().enumerate() { self.data[ad + k * 2..ad + k * 2 + 2].copy_from_slice(&(*v as i16).to_be_bytes()); }
                for (k, v) in [0u16, d[0] as u16, 0, 0, d[0] as u16, 0, 0].iter().enumerate() { self.data[ad + 32 + k * 2..ad + 34 + k * 2].copy_from_slice(&v.to_be_bytes()); }
                let end = to + w.room;
                self.data[to..end].fill(0);
                self.data[to..to + d.len()].copy_from_slice(d);
            }
        }
        Ok(())
    }
}
