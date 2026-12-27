//! Songs (.brstm): read, turn into plain samples, and write from plain samples.
use crate::archive::{Result, be32};
use rayon::prelude::*;

#[derive(Clone, Default)]
struct Channel { coef: [[i32; 2]; 8], start: [i16; 2] }
/// A song still in the Wii's packed form.
#[derive(Clone)]
pub struct Song {
    pub rate: u32, pub samples: u32,
    /// Where it jumps back to at the end.
    pub loop_start: Option<u32>,
    /// Channels that play together, one or two for each layer of the music.
    pub layers: Vec<Vec<u8>>,
    kind: u8, chans: Vec<Channel>, data: Vec<u8>,
    blocks: u32, block: u32, per_block: u32, last: u32, last_samples: u32, last_padded: u32,
}
/// Bytes for this many samples: whole frames, then a short one.
pub(crate) fn packed(samples: u64) -> u64 { samples / 14 * 8 + if samples % 14 > 0 { 1 + (samples % 14).div_ceil(2) } else { 0 } }
fn u16_at(b: &[u8], at: usize) -> Result<u16> { b.get(at..at + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).ok_or_else(|| "The song file is cut off".into()) }
fn u8_at(b: &[u8], at: usize) -> Result<u8> { b.get(at).copied().ok_or_else(|| "The song file is cut off".into()) }

pub(crate) fn unpack(d: &[u8], coef: &[[i32; 2]; 8], a: &mut i32, b: &mut i32, out: &mut Vec<i16>) {
    for f in d.chunks(8) {
        let [p, q] = coef[(f[0] >> 4) as usize & 7];
        let shift = (f[0] & 15) as u32;
        for n in 0..(f.len() - 1) * 2 {
            let v = f[1 + n / 2];
            let v = (if n % 2 == 0 { v >> 4 } else { v & 15 }) as i32;
            let v = if v > 7 { v - 16 } else { v };
            let x = (((v << shift) << 11) + 1024 + p * *a + q * *b >> 11).clamp(-32768, 32767);
            (*b, *a) = (*a, x);
            out.push(x as i16);
        }
    }
}
impl Song {
    pub fn parse(b: &[u8]) -> Result<Self> {
        if b.get(..4) != Some(b"RSTM") { return Err("This isn't a Wii song (.brstm)".into()); }
        let head = be32(b, 0x10)? as usize + 8;
        let part = |i: usize| -> Result<usize> { Ok(head + be32(b, head + i * 8 + 4)? as usize) };
        let i = part(0)?;
        let n = |k: usize| be32(b, i + k);
        let (kind, looped, count) = (u8_at(b, i)?, u8_at(b, i + 1)? != 0, u8_at(b, i + 2)? as usize);
        if kind > 2 { return Err(format!("This song is packed in an unknown way ({kind})").into()); }
        if count == 0 || count > 16 { return Err("The song has no usable channels".into()); }
        let l = part(1)?;
        let mut layers = vec![];
        for k in 0..u8_at(b, l)? as usize {
            let at = head + be32(b, l + 4 + k * 8 + 4)? as usize;
            let skip = if u8_at(b, l + 4 + k * 8 + 1)? == 1 { 8 } else { 0 };
            let ids = (0..u8_at(b, at + skip)? as usize).map(|c| u8_at(b, at + skip + 1 + c)).collect::<Result<Vec<_>>>()?;
            let ids: Vec<u8> = ids.into_iter().filter(|c| (*c as usize) < count).collect();
            if !ids.is_empty() { layers.push(ids); }
        }
        if layers.is_empty() { layers.push((0..count.min(2) as u8).collect()); }
        let c = part(2)?;
        let mut chans = vec![Channel::default(); count];
        if kind == 2 { for (k, ch) in chans.iter_mut().enumerate() {
            let at = head + be32(b, c + 4 + k * 8 + 4)? as usize;
            let at = head + be32(b, at + 4)? as usize;
            for p in 0..16 { ch.coef[p / 2][p % 2] = u16_at(b, at + p * 2)? as i16 as i32; }
            ch.start = [u16_at(b, at + 36)? as i16, u16_at(b, at + 38)? as i16];
        } }
        let from = n(16)? as usize;
        let s = Self { rate: (n(4)? >> 16).max(1), samples: n(12)?, loop_start: looped.then_some(n(8)?).filter(|x| n(12).is_ok_and(|t| *x < t)), layers, kind, chans, data: b.get(from..).ok_or("The song file is cut off")?.to_vec(),
            blocks: n(20)?, block: n(24)?, per_block: n(28)?, last: n(32)?, last_samples: n(36)?, last_padded: n(40)? };
        let bytes = |samples: u64| match kind { 0 => samples, 1 => samples * 2, _ => packed(samples) };
        let fits = s.blocks > 0 && s.per_block > 0 && (kind != 2 || s.per_block % 14 == 0) && bytes(s.per_block as u64) <= s.block as u64 && bytes(s.last_samples as u64) <= s.last as u64
            && (s.blocks as u64 - 1) * s.per_block as u64 + s.last_samples as u64 == s.samples as u64;
        if !fits { return Err("The song's own measurements don't add up".into()); }
        Ok(s)
    }
    pub fn channels(&self) -> usize { self.chans.len() }
    pub fn seconds(&self) -> f32 { self.samples as f32 / self.rate as f32 }
    /// Every sample of one channel.
    pub fn decode(&self, c: usize) -> Vec<i16> {
        let mut out = Vec::with_capacity(self.samples as usize);
        let ch = &self.chans[c];
        let [mut a, mut b] = ch.start.map(|x| x as i32);
        for k in 0..self.blocks {
            let end = k + 1 == self.blocks;
            let (len, samples, step) = if end { (self.last, self.last_samples, self.last_padded) } else { (self.block, self.per_block, self.block) };
            let at = k as usize * self.block as usize * self.chans.len() + c * step as usize;
            let Some(d) = self.data.get(at..(at + len as usize).min(self.data.len())) else { break };
            let want = out.len() + samples as usize;
            match self.kind {
                0 => out.extend(d.iter().map(|x| (*x as i8 as i16) << 8)),
                1 => out.extend(d.as_chunks::<2>().0.iter().map(|x| i16::from_be_bytes(*x))),
                _ => unpack(d, &ch.coef, &mut a, &mut b, &mut out),
            }
            out.truncate(want);
        }
        out.resize(self.samples as usize, 0);
        out
    }
    /// The chosen layers mixed to left and right.
    pub fn stereo(&self, layers: &[usize]) -> Vec<[i16; 2]> {
        let mut sum = vec![[0i32; 2]; self.samples as usize];
        let ids: Vec<Vec<u8>> = layers.iter().filter_map(|l| self.layers.get(*l)).cloned().collect();
        let done: Vec<Vec<Vec<i16>>> = ids.par_iter().map(|l| l.par_iter().take(2).map(|c| self.decode(*c as usize)).collect()).collect();
        for l in &done { for (i, s) in sum.iter_mut().enumerate() { s[0] += l[0][i] as i32; s[1] += l[l.len() - 1][i] as i32; } }
        sum.into_iter().map(|s| s.map(|x| x.clamp(-32768, 32767) as i16)).collect()
    }
}
/// The same song played faster and higher, as the game does on the last lap.
pub fn faster(b: &[u8], by: f32) -> Result<Vec<u8>> {
    Song::parse(b)?;
    let mut b = b.to_vec();
    let head = be32(&b, 0x10)? as usize + 8;
    let at = head + be32(&b, head + 4)? as usize + 4;
    let r = (u16_at(&b, at)? as f32 * by).min(65535.) as u16;
    b[at..at + 2].copy_from_slice(&r.to_be_bytes());
    Ok(b)
}

/// Least-squares sums of one frame: how well two earlier samples foretell the next.
#[derive(Clone, Copy, Default)]
struct Fit { aa: f64, ab: f64, bb: f64, xa: f64, xb: f64 }
impl Fit {
    fn of(s: &[i16], at: usize) -> Self {
        let g = |i: isize| if i < 0 { 0. } else { s[i as usize] as f64 };
        let mut f = Self::default();
        for i in at..(at + 14).min(s.len()) { let (x, a, b) = (g(i as isize), g(i as isize - 1), g(i as isize - 2)); f.aa += a * a; f.ab += a * b; f.bb += b * b; f.xa += x * a; f.xb += x * b; }
        f
    }
    fn add(&mut self, o: &Self, w: f64) { self.aa += o.aa * w; self.ab += o.ab * w; self.bb += o.bb * w; self.xa += o.xa * w; self.xb += o.xb * w; }
    fn best(&self) -> [f64; 2] {
        let e = 1e-6 * (self.aa + self.bb) + 1e-9;
        let (aa, bb) = (self.aa + e, self.bb + e);
        let d = aa * bb - self.ab * self.ab;
        if d.abs() < 1e-12 { return [0., 0.]; }
        [(self.xa * bb - self.xb * self.ab) / d, (self.xb * aa - self.xa * self.ab) / d].map(|v| v.clamp(-15.9, 15.9))
    }
    /// The error a pair of factors leaves, apart from a part that is the same for all.
    fn cost(&self, [p, q]: [f64; 2]) -> f64 { p * p * self.aa + 2. * p * q * self.ab + q * q * self.bb - 2. * p * self.xa - 2. * q * self.xb }
}
/// Eight pairs of factors that together suit the whole channel.
pub(crate) fn factors(s: &[i16]) -> [[i32; 2]; 8] {
    // quiet frames matter as much to the ear as loud ones
    let fits: Vec<Fit> = (0..s.len()).step_by(14).map(|i| { let f = Fit::of(s, i); let mut g = Fit::default(); g.add(&f, 1. / (f.aa + 1000.)); g }).collect();
    let mut set: [[f64; 2]; 8] = [[0., 0.], [0.95, 0.], [1.8, -0.82], [1.5, -0.6], [1.92, -0.95], [1.2, -0.3], [0.5, 0.2], [1.7, -0.9]];
    let few: Vec<&Fit> = fits.iter().step_by((fits.len() / 20000).max(1)).collect();
    for _ in 0..12 {
        let mut sums = [Fit::default(); 8];
        for f in &few { let k = (0..8).min_by(|a, b| f.cost(set[*a]).total_cmp(&f.cost(set[*b]))).unwrap(); sums[k].add(f, 1.); }
        for k in 1..8 { if sums[k].aa > 0. { set[k] = sums[k].best(); } }
    }
    set.map(|p| p.map(|v| (v * 2048.).round().clamp(-32768., 32767.) as i32))
}
/// One frame of 14 samples in 8 bytes, with the pair and size that lose the least.
pub(crate) fn frame(s: &[i16], coef: &[[i32; 2]; 8], past: &mut [i32; 2]) -> [u8; 8] {
    let mut best = (i64::MAX, [0u8; 8], *past);
    for (k, [p, q]) in coef.iter().enumerate() {
        let [mut a, mut b] = *past;
        let mut most = 0;
        for x in s { let x = *x as i32; most = most.max((x - (p * a + q * b >> 11)).abs()); (b, a) = (a, x); }
        let mut first = 0u32;
        while first < 12 && most > 7 << first { first += 1; }
        for shift in first.saturating_sub(1)..=(first + 1).min(12) {
            let [mut a, mut b] = *past;
            let (mut lost, mut out) = (0i64, [0u8; 8]);
            out[0] = (k as u8) << 4 | shift as u8;
            for (i, x) in s.iter().enumerate() {
                let guess = p * a + q * b;
                let v = (((*x as i32) << 11) - guess + (1024 << shift) >> (11 + shift)).clamp(-8, 7);
                let y = (((v << shift) << 11) + 1024 + guess >> 11).clamp(-32768, 32767);
                lost += (*x as i64 - y as i64).pow(2);
                out[1 + i / 2] |= ((v & 15) as u8) << if i % 2 == 0 { 4 } else { 0 };
                (b, a) = (a, y);
            }
            if lost < best.0 { best = (lost, out, [a, b]); }
        }
    }
    *past = best.2;
    best.1
}
/// Packs a song for the game. It repeats from `loop_start`, moved to the nearest place where the format can jump to.
pub fn encode(chans: &[Vec<i16>], rate: u32, loop_start: Option<u32>) -> Result<Vec<u8>> {
    const BLOCK: usize = 0x2000;
    const PER: usize = BLOCK / 8 * 14;
    let n = chans.first().map_or(0, Vec::len);
    if n < 14 || chans.len() > 2 || chans.iter().any(|c| c.len() != n) { return Err("There is no sound in this file".into()); }
    if !(4000..=48000).contains(&rate) || n > u32::MAX as usize / 2 { return Err("The song's speed doesn't suit the game".into()); }
    let jump = loop_start.map(|l| ((l as usize + PER / 2) / PER * PER).min((n - 1) / PER * PER));
    struct Done { coef: [[i32; 2]; 8], data: Vec<u8>, past: Vec<[i16; 2]>, at_loop: (u8, [i32; 2]) }
    let done: Vec<Done> = chans.par_iter().map(|s| {
        let coef = factors(s);
        let (mut data, mut past, mut p, mut at_loop) = (Vec::with_capacity(n / 14 * 8 + 8), vec![], [0i32; 2], (0, [0; 2]));
        for (i, f) in s.chunks(14).enumerate() {
            if i * 14 % PER == 0 { past.push(p.map(|x| x as i16)); }
            let before = p;
            let b = frame(f, &coef, &mut p);
            if jump == Some(i * 14) { at_loop = (b[0], before); }
            data.extend(b);
        }
        Done { coef, data, past, at_loop }
    }).collect();
    let blocks = n.div_ceil(PER);
    let last_samples = n - (blocks - 1) * PER;
    let last = packed(last_samples as u64) as usize;
    let padded = last.next_multiple_of(32);
    let c = chans.len();
    let (mut head, w16, w32) = (vec![], |o: &mut Vec<u8>, v: u32| o.extend((v as u16).to_be_bytes()), |o: &mut Vec<u8>, v: u32| o.extend(v.to_be_bytes()));
    // offsets count from here
    let (one, two) = (0x18u32, 0x18 + 0x34u32);
    let three = two + 4 + 8 + 12;
    for at in [one, two, three] { w32(&mut head, 0x0100_0000); w32(&mut head, at); }
    let adpc = (8 + blocks * c * 4).next_multiple_of(32);
    let list = three + 4 + 8 * c as u32;
    let heads = (8 + list as usize + c * (8 + 0x30)).next_multiple_of(32);
    let data_at = 0x40 + heads + adpc + 0x20;
    head.extend([2, jump.is_some() as u8, c as u8, 0]);
    w16(&mut head, rate); w16(&mut head, 0);
    for v in [jump.unwrap_or(0), n, data_at, blocks, BLOCK, PER, last, last_samples, padded, PER, 4] { w32(&mut head, v as u32); }
    head.extend([1, 1, 0, 0]);
    w32(&mut head, 0x0101_0000); w32(&mut head, two + 12);
    head.extend([127, 64, 0, 0, 0, 0, 0, 0, c as u8, 0, if c > 1 { 1 } else { 0 }, 0]);
    head.extend([c as u8, 0, 0, 0]);
    for k in 0..c as u32 { w32(&mut head, 0x0100_0000); w32(&mut head, list + k * 0x38); }
    for (k, d) in done.iter().enumerate() {
        w32(&mut head, 0x0100_0000); w32(&mut head, list + k as u32 * 0x38 + 8);
        for v in d.coef.iter().flatten() { w16(&mut head, *v as u32); }
        for v in [0, d.data[0] as u32, 0, 0, d.at_loop.0 as u32, d.at_loop.1[0] as u32, d.at_loop.1[1] as u32, 0] { w16(&mut head, v); }
    }
    let total = data_at + ((blocks - 1) * BLOCK + padded) * c;
    let mut out = Vec::with_capacity(total);
    out.extend(b"RSTM\xFE\xFF\x01\x00");
    w32(&mut out, total as u32); w16(&mut out, 0x40); w16(&mut out, 2);
    for v in [0x40, heads, 0x40 + heads, adpc, 0x40 + heads + adpc, total - 0x40 - heads - adpc] { w32(&mut out, v as u32); }
    out.resize(0x40, 0);
    out.extend(b"HEAD"); w32(&mut out, heads as u32); out.extend(head); out.resize(0x40 + heads, 0);
    out.extend(b"ADPC"); w32(&mut out, adpc as u32);
    for b in 0..blocks { for d in &done { for v in d.past[b] { w16(&mut out, v as u16 as u32); } } }
    out.resize(0x40 + heads + adpc, 0);
    out.extend(b"DATA"); w32(&mut out, (total - 0x40 - heads - adpc) as u32); w32(&mut out, 0x18);
    out.resize(data_at, 0);
    for b in 0..blocks { for d in &done {
        let from = b * BLOCK;
        let end = b + 1 == blocks;
        out.extend(&d.data[from..from + if end { last } else { BLOCK }]);
        if end { out.resize(out.len() + padded - last, 0); }
    } }
    debug_assert_eq!(out.len(), total);
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_song_survives() {
        let n = 100_003;
        let s: Vec<Vec<i16>> = (1..3).map(|c| (0..n).map(|i| { let t = i as f32 / 32000.; ((t * 440. * c as f32 * 6.283).sin() * 9000. + (t * 1230. * 6.283).sin() * 4000. * (t * 3.).sin()) as i16 }).collect()).collect();
        let b = encode(&s, 32000, Some(20_000)).unwrap();
        let g = Song::parse(&b).unwrap();
        assert_eq!((g.samples, g.rate, g.loop_start, g.layers.clone()), (n as u32, 32000, Some(14336), vec![vec![0, 1]]));
        for c in 0..2 {
            let d = g.decode(c);
            let (mut sig, mut err) = (0f64, 0f64);
            for (a, b) in s[c].iter().zip(&d) { sig += (*a as f64).powi(2); err += (*a as f64 - *b as f64).powi(2); }
            let db = 10. * (sig / err.max(1.)).log10();
            assert!(db > 35., "channel {c}: {db} dB");
        }
    }
}
