//! `Config.pul`: the cups, tracks, names and authors of a mod made with Pulsar, versions 2 and 3.
//! Every track is known by its place: `Tracks/5.szs` is the second track of the second cup.
use crate::{archive::{Result, be32}, bmg::Bmg};

/// Another version of a track that the mod picks by chance: `Tracks/5_1.szs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variant { pub name: String, pub by: String, pub slot: u8, pub music: u8, line: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub name: String, pub by: String,
    /// The course whose rules it follows and the one whose music it has, 0 to 31.
    pub slot: u8, pub music: u8,
    /// Of the whole track file. Ghosts are kept under it, and the game compares it online.
    pub crc: u32,
    pub variants: Vec<Variant>,
    /// What to call it as long as it isn't known which variant it will be.
    pub common: Option<String>,
    /// A note of the program that made the pack: the file's old name and its ghosts.
    pub line: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cup { pub name: String, /// The picture's old name, again only a note.
    pub icon: String, pub tracks: Vec<Track> }
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub version: u32,
    /// The mod's folder on the card, like `/MyMod`.
    pub folder: String,
    /// Chances and settings, as they are in the file.
    info: Vec<u8>,
    /// How the game's own tracks are shown, and what's behind it.
    regs: [u8; 2],
    /// How many ghosts of experts there are for 150cc, 200cc and both with feathers.
    pub trophies: [u16; 4],
    pub cups: Vec<Cup>,
    pub texts: Bmg,
    /// Lines of the note that belong to no cup.
    rest: Vec<String>, noted: bool,
    /// The names as they were and their places in the alphabet: programs sort in different ways, so theirs stays if no name changes.
    sorted: (Vec<String>, Vec<u16>),
}
const CUP: u32 = 0x1_0000;
const TRACK: u32 = 0x2_0000;
const BY: u32 = 0x3_0000;
const COMMON: u32 = 0x2_8000;
/// More cups than this, and the numbers of the names run into each other.
const MOST: usize = 0x1000;
fn be16(b: &[u8], at: usize) -> Result<u16> { b.get(at..at + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).ok_or_else(|| "The settings of this mod end too early.".into()) }
fn cups_names(c: &[Cup]) -> Vec<String> { c.iter().flat_map(|c| &c.tracks).map(|t| t.name.clone()).collect() }
pub fn crc32(b: &[u8]) -> u32 {
    static T: std::sync::LazyLock<[u32; 256]> = std::sync::LazyLock::new(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })));
    !b.iter().fold(!0u32, |c, x| T[((c ^ *x as u32) & 0xFF) as usize] ^ c >> 8)
}
impl Config {
    pub fn parse(b: &[u8]) -> Result<Self> {
        let bad = || "The settings of this mod (Config.pul) are damaged.".to_owned();
        if !b.starts_with(b"PULS") { return Err("This isn't the settings file of a Pulsar mod.".into()); }
        let version = be32(b, 4)?; if !(2..=3).contains(&version) { return Err(format!("This mod was made with a version of Pulsar the studio doesn't know ({}).", version as i32)); }
        let (info, cups, texts) = (be32(b, 8)? as usize, be32(b, 12)? as usize, be32(b, 16)? as usize);
        let name = b.get(20..info).ok_or_else(bad)?; let folder = String::from_utf8_lossy(name.split(|c| *c == 0).next().unwrap_or_default()).into_owned();
        let c = b.get(cups..texts).filter(|c| c.starts_with(b"CUPS")).ok_or_else(bad)?; let n = be16(c, 12)? as usize; if be32(c, 4)? != version || n > MOST { return Err(bad()); }
        let (first, step, more) = if version == 2 { (24, 6, 0) } else { (28, 8, be32(c, 24)? as usize) };
        // an odd number of cups is made even with the first cup once again
        let all = n.next_multiple_of(2) * 4; if c.len() < first + all * step + more * 2 + n * 8 { return Err(bad()); }
        let end = texts + be32(b, texts + 8)? as usize; let words = Bmg::parse(b.get(texts..end).ok_or_else(bad)?)?;
        let by_id: std::collections::HashMap<u32, &str> = words.list.iter().filter_map(|m| Some((m.id, m.text.as_deref()?))).collect(); let word = |id: u32| by_id.get(&id).map(|s| s.to_string()).unwrap_or_default();
        let tail = String::from_utf8_lossy(&b[end..]); let noted = tail.trim_start_matches('\0').starts_with("FILE"); let mut lines = std::collections::HashMap::new(); let mut rest = vec![]; let mut icons = std::collections::HashMap::new();
        let mut own = true;
        for l in tail.trim_start_matches('\0').lines().skip(1) {
            // the game's own tracks come after ours and are counted from 0 again
            if let Some((k, v)) = l.split_once('?').filter(|x| own && u32::from_str_radix(x.0, 16).is_ok()) { icons.insert(u32::from_str_radix(k, 16).unwrap_or(0), v.to_owned()); continue; }
            match l.split_once('=').and_then(|(k, v)| Some((u32::from_str_radix(k, 16).ok()?, v))) { Some((k, v)) if own && !lines.contains_key(&k) && (k & 0xFFF) < n as u32 * 4 => { lines.insert(k, v.to_owned()); } _ => { own = false; rest.push(l.to_owned()); } }
        }
        let mut at = first + all * step; let mut list = Vec::with_capacity(n);
        for i in 0..all {
            let r = &c[first + i * step..][..step]; let k = i as u32; let (many, crc) = if version == 2 { (0, be32(r, 2)?) } else { (be16(r, 2)?, be32(r, 4)?) };
            let variants = (1..=many as u32).map(|v| { let x = c.get(at..at + 2).ok_or_else(bad)?; at += 2; Ok(Variant { name: word(TRACK + (v << 12) + k), by: word(BY + (v << 12) + k), slot: x[0], music: x[1], line: lines.get(&((v << 12) + k)).cloned().unwrap_or_default() }) }).collect::<Result<Vec<_>>>()?;
            if i < n * 4 { list.push(Track { name: word(TRACK + k), by: word(BY + k), slot: r[0], music: r[1], crc, common: by_id.get(&(COMMON + k)).map(|s| s.to_string()), variants, line: lines.get(&k).cloned().unwrap_or_default() }); }
        }
        let mut list = list.into_iter(); let cups: Vec<Cup> = (0..n as u32).map(|i| Cup { name: word(CUP + i), icon: icons.get(&i).cloned().unwrap_or_default(), tracks: list.by_ref().take(4).collect() }).collect();
        Ok(Self { version, folder, info: b[info..info + (be32(b, 12)? as usize).saturating_sub(info)].to_vec(), regs: [c[14], c[15]], trophies: [be16(c, 16)?, be16(c, 18)?, be16(c, 20)?, be16(c, 22)?], sorted: (cups_names(&cups), (0..n * 4).filter_map(|i| be16(c, first + all * step + more * 2 + i * 2).ok()).collect()), cups, texts: words, rest, noted })
    }
    /// How many cups have a picture of their own.
    pub fn icons(&self) -> usize { be16(&self.info, 12 + 25).unwrap_or(0) as usize }
    pub fn set_icons(&mut self, n: usize) { if let Some(x) = self.info.get_mut(37..39) { x.copy_from_slice(&(n as u16).to_be_bytes()); } }
    pub fn tracks(&self) -> impl Iterator<Item = &Track> { self.cups.iter().flat_map(|c| &c.tracks) }
    pub fn write(&self) -> Result<Vec<u8>> {
        let n = self.cups.len(); if n == 0 || n > MOST { return Err(format!("A mod needs between 1 and {MOST} cups.")); }
        if n > 0x400 && let Some(t) = self.tracks().find(|t| !t.variants.is_empty()) { return Err(format!("{} has other versions. A mod with more than 1,024 cups has no numbers left for them.", t.name)); }
        if let Some(c) = self.cups.iter().find(|c| c.tracks.len() != 4) { return Err(format!("{} has {} tracks. Every cup needs exactly four.", crate::bmg::plain(&c.name), c.tracks.len())); }
        let mut words = self.texts.clone(); let style = words.list.iter().find(|m| m.id >> 16 == 2).or(words.list.first()).map_or(vec![1, 0, 0, 0], |m| m.style.clone());
        let ours = |id: u32| (CUP..CUP + 0x1000).contains(&id) || (TRACK..BY + 0x1_0000).contains(&id); words.list.retain(|m| !ours(m.id));
        let mut add = |id: u32, t: &str| words.list.push(crate::bmg::Message { id, text: Some(t.to_owned()), style: style.clone() });
        let mut note = vec!["FILE".to_owned()];
        for (i, c) in self.cups.iter().enumerate() {
            add(CUP + i as u32, &c.name); note.push(format!("{i:X}?{}", c.icon));
            for (j, t) in c.tracks.iter().enumerate() {
                let k = (i * 4 + j) as u32; add(TRACK + k, &t.name); add(BY + k, &t.by); note.push(format!("{k:X}={}", if t.line.is_empty() { "track||||" } else { &t.line })); if let Some(c) = &t.common && !t.variants.is_empty() { add(COMMON + k, c); }
                for (v, x) in t.variants.iter().enumerate() { let v = (v as u32 + 1) << 12; add(TRACK + v + k, &x.name); add(BY + v + k, &x.by); note.push(format!("{:X}={}", v + k, if x.line.is_empty() { "track||||" } else { &x.line })); }
            }
        }
        words.list.sort_by_key(|m| m.id); note.extend(self.rest.iter().cloned());
        let all: Vec<&Track> = self.tracks().chain(self.cups.iter().take(n % 2).flat_map(|c| &c.tracks)).collect(); let mut c = b"CUPS".to_vec(); let mut variants = vec![];
        c.extend(self.version.to_be_bytes()); c.extend([0; 4]); c.extend((n as u16).to_be_bytes()); c.extend(self.regs); for t in self.trophies { c.extend(t.to_be_bytes()); }
        if self.version > 2 { c.extend((all.iter().map(|t| t.variants.len()).sum::<usize>() as u32).to_be_bytes()); } else if let Some(t) = self.tracks().find(|t| !t.variants.is_empty()) { return Err(format!("{} has other versions, and this mod's Pulsar is too old for that.", t.name)); }
        for t in &all { c.extend([t.slot, t.music]); if self.version > 2 { c.extend((t.variants.len() as u16).to_be_bytes()); } c.extend(t.crc.to_be_bytes()); variants.extend(t.variants.iter().flat_map(|v| [v.slot, v.music])); }
        c.extend(variants);
        // which track comes first in the alphabet, which second, and so on
        let names: Vec<String> = self.tracks().map(|t| crate::bmg::plain(&t.name).to_lowercase()).collect(); let mut order: Vec<usize> = (0..n * 4).collect(); order.sort_by(|a, b| names[*a].cmp(&names[*b]));
        if self.sorted.0 == cups_names(&self.cups) { order = self.sorted.1.iter().map(|i| *i as usize).collect(); }
        for i in order.iter().chain(order.iter().take(n % 2 * 4)) { c.extend((*i as u16).to_be_bytes()); }
        let size = c.len() as u32; let size = if self.version == 2 { size - 12 } else { size }; c[8..12].copy_from_slice(&size.to_be_bytes()); c.resize(c.len().next_multiple_of(4), 0);
        let head = (20 + self.folder.len() + 1).next_multiple_of(4).max(0x24); let mut out = b"PULS".to_vec(); out.extend(self.version.to_be_bytes());
        for at in [head, head + self.info.len(), head + self.info.len() + c.len()] { out.extend((at as u32).to_be_bytes()); } out.extend(self.folder.as_bytes()); out.resize(head, 0); out.extend(&self.info); out.extend(c); out.extend(words.write());
        if self.noted { for l in note { out.extend(l.as_bytes()); out.extend(b"\r\n"); } } Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A small mod: version 3, three cups, one track with another version of itself.
    fn small() -> Config {
        let mut info = b"INFO".to_vec(); info.extend([0, 0, 0, 1, 0, 0, 0, 0x44]); info.resize(0x50, 0); let mut m = Bmg::parse(&empty()).unwrap(); m.set(0x100, "Settings {{x}");
        let t = |i: usize| Track { name: format!("Track {}", 90 - i), by: "Somebody".into(), slot: i as u8, music: 31 - i as u8, crc: i as u32 * 77, ..Default::default() };
        let mut c = Config { version: 3, folder: "/Small".into(), info, regs: [0, 0], trophies: [1, 0, 0, 0], cups: (0..3).map(|c| Cup { name: format!("Cup {c}"), icon: String::new(), tracks: (0..4).map(|i| t(c * 4 + i)).collect() }).collect(), texts: m, rest: vec!["0=***".into()], noted: true, sorted: Default::default() };
        c.cups[1].tracks[2].variants.push(Variant { name: "Track by night".into(), by: "Else".into(), slot: 3, music: 4, line: String::new() }); c.cups[1].tracks[2].common = Some("Track day and night".into()); c
    }
    fn empty() -> Vec<u8> { let mut b = b"MESGbmg1".to_vec(); b.extend([0, 0, 0, 0, 0, 0, 0, 3, 2]); b.resize(32, 0); for (t, d) in [(b"INF1", vec![0, 0, 0, 8, 0, 0, 0, 0]), (b"DAT1", vec![0, 0]), (b"MID1", vec![0, 0, 0x10, 0, 0, 0, 0, 0])] { let mut d = d; d.resize(24, 0); b.extend(t); b.extend(32u32.to_be_bytes()); b.extend(d); } b }
    #[test]
    fn a_mod_comes_back_as_it_was() {
        let mut c = small(); c.set_icons(3); assert_eq!(c.icons(), 3); let b = c.write().unwrap(); let d = Config::parse(&b).unwrap(); assert_eq!(d.cups.len(), 3); assert_eq!(d.icons(), 3); assert_eq!(d.folder, "/Small");
        let (x, y) = (&d.cups[1].tracks[2], &c.cups[1].tracks[2]); assert_eq!((&x.name, x.slot, x.music, x.crc, &x.common, x.variants.len()), (&y.name, y.slot, y.music, y.crc, &y.common, 1)); assert_eq!(x.variants[0].name, "Track by night"); assert_eq!((x.variants[0].slot, x.variants[0].music), (3, 4));
        assert_eq!(d.texts.get(0x100), Some("Settings {{x}")); assert_eq!(d.write().unwrap(), b);
        let mut d = d; d.cups[0].tracks.pop(); assert!(d.write().unwrap_err().contains("exactly four")); assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
    /// With a real mod at hand, writing it unchanged gives the same file.
    #[test]
    fn a_real_mod_survives() {
        let Some(p) = std::env::var_os("MKW_PULSAR") else { return }; let b = std::fs::read(std::path::Path::new(&p).join("Binaries/Config.pul")).unwrap(); let c = Config::parse(&b).unwrap(); let w = c.write().unwrap();
        assert!(w == b);
        println!("{} cups, {} icons, trophies {:?}, first {:?}", c.cups.len(), c.icons(), c.trophies, c.cups[0].tracks[0]); for (i, t) in c.tracks().enumerate().step_by(97) { assert_eq!(crc32(&std::fs::read(std::path::Path::new(&p).join(format!("Tracks/{i}.szs"))).unwrap()), t.crc, "{}", t.name); }
    }
}
