//! The game's videos (.thp): small photographs in a row, with sound in between.
use mkw_formats::brstm;
use rayon::prelude::*;

use crate::{layout::{w16, w32, wf}, tex::Image};
type Res<T> = Result<T, String>;
pub struct Movie { data: Vec<u8>, frames: Vec<(usize, usize, usize)>, pub w: u32, pub h: u32, pub fps: f32, pub channels: u16, pub rate: u32, pub tracks: u32, parts: usize }
impl Movie {
    pub fn parse(data: Vec<u8>) -> Res<Self> {
        let b = &data; let v = w32(b, 4);
        if !b.starts_with(b"THP\0") || !matches!(v, 0x10000 | 0x11000) { return Err("This isn't a video of the game (THP).".into()); }
        let c = w32(b, 0x20); let parts = w32(b, c); let mut at = c + 20;
        let (mut w, mut h, mut channels, mut rate, mut tracks) = (0, 0, 0, 0, 0);
        for k in b.get(c + 4..c + 4 + parts.min(16)).ok_or("The video is cut short.")? {
            if *k == 0 { (w, h) = (w32(b, at) as u32, w32(b, at + 4) as u32); at += if v == 0x11000 { 12 } else { 8 }; }
            else { (channels, rate) = (w32(b, at) as u16, w32(b, at + 4) as u32); tracks = if v == 0x11000 { w32(b, at + 12) as u32 } else { 1 }; at += if v == 0x11000 { 16 } else { 12 }; }
        }
        let head = if channels > 0 { 16 } else { 12 }; let (mut frames, mut at, mut len) = (vec![], w32(b, 0x28), w32(b, 0x18));
        for _ in 0..w32(b, 0x14) { if at + len > b.len() || len < head { break; } let n = w32(b, at + 8); if head + n > len { break; } frames.push((at + head, n, if channels > 0 { w32(b, at + 12) } else { 0 })); let next = w32(b, at); at += len; len = next; }
        if frames.is_empty() || w == 0 || h == 0 || w > 4096 || h > 4096 { return Err("The video has no pictures.".into()); }
        Ok(Self { fps: wf(b, 0x10), frames, w, h, channels, rate, tracks: tracks.max(1), parts, data })
    }
    pub fn len(&self) -> usize { self.frames.len() }
    pub fn is_empty(&self) -> bool { self.frames.is_empty() }
    pub fn seconds(&self) -> f32 { self.len() as f32 / self.fps.max(1.) }
    pub fn picture(&self, i: usize) -> Res<Image> {
        let (at, n, _) = *self.frames.get(i).ok_or("There's no such moment in the video.")?; let b = self.data.get(at..at + n).ok_or("The video is cut short.")?;
        // the game leaves out the marks that ordinary pictures need after every 255
        let mut k = 2; while b.get(k) == Some(&255) && b.get(k + 1) != Some(&0xDA) { k += 2 + w16(b, k + 2); if k + 4 > b.len() { return Err("The picture is broken.".into()); } }
        let from = (k + 2 + w16(b, k + 2)).min(b.len()); let end = b.windows(2).rposition(|x| x == [255, 0xD9]).filter(|e| *e >= from).unwrap_or(b.len());
        let mut o = Vec::with_capacity(n + n / 50); o.extend(&b[..from]); for x in &b[from..end] { o.push(*x); if *x == 255 { o.push(0); } } o.extend([255, 0xD9]);
        let i = image::load_from_memory_with_format(&o, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?.to_rgba8(); Ok(Image { w: i.width(), h: i.height(), rgba: i.into_raw() })
    }
    /// The first sound track, left and right.
    pub fn sound(&self) -> Vec<[i16; 2]> {
        let mut o = vec![];
        for (at, n, a) in &self.frames { if *a < 80 { continue; } let Some(b) = self.data.get(at + n..at + n + a) else { break };
            let (size, count) = (w32(b, 0), w32(b, 4)); let mut ch: Vec<Vec<i16>> = vec![];
            for c in 0..self.channels.min(2) as usize { let coef: [[i32; 2]; 8] = std::array::from_fn(|i| [0, 1].map(|k| w16(b, 8 + c * 32 + i * 4 + k * 2) as i16 as i32)); let mut p = [0, 1].map(|k| w16(b, 72 + c * 4 + k * 2) as i16 as i32); let mut l = vec![]; if let Some(d) = b.get(80 + c * size..80 + (c + 1) * size) { let [x, y] = &mut p; brstm::unpack(d, &coef, x, y, &mut l); } l.resize(count, 0); ch.push(l); }
            o.extend((0..count).map(|i| [ch[0][i], ch[ch.len() - 1][i]]));
        }
        o
    }
}
/// One picture packed as the game reads it. Sides must be multiples of 16.
pub fn pack_picture(i: &Image, quality: u8) -> Vec<u8> {
    const ZIG: [usize; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
    const LUM: [u16; 64] = [16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99];
    const CHR: [u16; 64] = [17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99];
    let q = quality.clamp(1, 100) as u32; let s = if q < 50 { 5000 / q } else { 200 - q * 2 }; let tables = [LUM, CHR].map(|t| t.map(|v| ((v as u32 * s + 50) / 100).clamp(1, 255) as u8));
    let (w, h) = (i.w as usize, i.h as usize); let px = |x: usize, y: usize| { let p = (y.min(h - 1) * w + x.min(w - 1)) * 4; [i.rgba[p] as f32, i.rgba[p + 1] as f32, i.rgba[p + 2] as f32] };
    let cos: [[f32; 8]; 8] = std::array::from_fn(|u| std::array::from_fn(|x| (std::f32::consts::PI * (2 * x + 1) as f32 * u as f32 / 16.).cos() * if u == 0 { 0.125f32.sqrt() } else { 0.5 }));
    let code = |b: &[f32; 64], t: &[u8; 64]| -> [i32; 64] {
        let mut m = [0f32; 64]; for y in 0..8 { for u in 0..8 { m[y * 8 + u] = (0..8).map(|x| b[y * 8 + x] * cos[u][x]).sum(); } }
        let mut o = [0; 64]; for (k, z) in ZIG.iter().enumerate() { let (v, u) = (z / 8, z % 8); o[k] = ((0..8).map(|y| m[y * 8 + u] * cos[v][y]).sum::<f32>() / t[*z] as f32).round() as i32; } o
    };
    let mut blocks: Vec<(usize, [i32; 64])> = vec![];
    for my in (0..h).step_by(16) { for mx in (0..w).step_by(16) {
        let mut yy = [[0f32; 64]; 4]; let (mut cb, mut cr) = ([0f32; 64], [0f32; 64]);
        for y in 0..16 { for x in 0..16 { let [r, g, b] = px(mx + x, my + y); yy[y / 8 * 2 + x / 8][y % 8 * 8 + x % 8] = 0.299 * r + 0.587 * g + 0.114 * b - 128.; let k = y / 2 * 8 + x / 2; cb[k] += (-0.168_736 * r - 0.331_264 * g + 0.5 * b) / 4.; cr[k] += (0.5 * r - 0.418_688 * g - 0.081_312 * b) / 4.; } }
        for b in &yy { blocks.push((0, code(b, &tables[0]))); } blocks.push((1, code(&cb, &tables[1]))); blocks.push((2, code(&cr, &tables[1])));
    } }
    // every block as (code, bits, how many), first counted, then written
    let mut last = [0; 3]; let mut words: Vec<(usize, u8, u32, u8)> = vec![]; let mut freq = [[0u32; 257]; 4];
    let mut say = |t: usize, run: u8, v: i32| { let n = (32 - v.unsigned_abs().leading_zeros()) as u8; let bits = if v < 0 { (v - 1) as u32 & (1 << n) - 1 } else { v as u32 }; let c = run << 4 | n; freq[t][c as usize] += 1; words.push((t, c, bits, n)); };
    for (c, b) in &blocks {
        let t = (*c > 0) as usize; say(t, 0, b[0] - last[*c]); last[*c] = b[0]; let mut run = 0; let end = b.iter().rposition(|v| *v != 0).unwrap_or(0);
        for v in &b[1..=end.max(1)] { if end == 0 { break; } if *v == 0 { run += 1; continue; } while run > 15 { say(2 + t, 15, 0); run -= 16; } say(2 + t, run, *v); run = 0; }
        if end < 63 { say(2 + t, 0, 0); }
    }
    let huff: Vec<([u8; 16], Vec<u8>, Vec<(u32, u8)>)> = freq.iter().map(|f| {
        let mut f = *f; f[256] = 1; let mut len = [0u8; 257]; let mut other = [usize::MAX; 257];
        loop { let mut l: Vec<usize> = (0..257).filter(|i| f[*i] > 0).collect(); if l.len() < 2 { break; } l.sort_by_key(|i| (f[*i], std::cmp::Reverse(*i))); let (a, b) = (l[0], l[1]); f[a] += f[b]; f[b] = 0;
            let mut x = a; len[x] += 1; while other[x] != usize::MAX { x = other[x]; len[x] += 1; } other[x] = b; x = b; len[x] += 1; while other[x] != usize::MAX { x = other[x]; len[x] += 1; } }
        let mut n = [0i32; 64]; for l in &len { n[(*l).min(63) as usize] += 1; } n[0] = 0;
        for i in (17..64).rev() { while n[i] > 0 { let mut j = i - 2; while n[j] == 0 { j -= 1; } n[i] -= 2; n[i - 1] += 1; n[j + 1] += 2; n[j] -= 1; } }
        let mut i = 16; while n[i] == 0 { i -= 1; } n[i] -= 1; // the longest one, all ones, may not be used
        let mut vals: Vec<u8> = (0..256).filter(|i| len[*i] > 0).map(|i| i as u8).collect(); vals.sort_by_key(|v| (len[*v as usize], *v));
        let counts: [u8; 16] = std::array::from_fn(|k| n[k + 1] as u8); let mut codes = vec![(0, 0); 256]; let (mut c, mut k) = (0u32, 0); for (b, x) in counts.iter().enumerate() { for _ in 0..*x { codes[vals[k] as usize] = (c, b as u8 + 1); c += 1; k += 1; } c <<= 1; }
        (counts, vals, codes)
    }).collect();
    let mut o = vec![255, 0xD8]; for (k, t) in tables.iter().enumerate() { o.extend([255, 0xDB, 0, 67, k as u8]); o.extend(ZIG.map(|z| t[z])); }
    o.extend([255, 0xC0, 0, 17, 8]); o.extend((h as u16).to_be_bytes()); o.extend((w as u16).to_be_bytes()); o.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    for (k, id) in [(0, 0x00), (2, 0x10), (1, 0x01), (3, 0x11)] { let (n, v, _) = &huff[k]; o.extend([255, 0xC4]); o.extend((19 + v.len() as u16).to_be_bytes()); o.push(id); o.extend(n); o.extend(v); }
    o.extend([255, 0xDA, 0, 12, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
    let (mut acc, mut n) = (0u64, 0u32); let mut put = |v: u32, bits: u8, o: &mut Vec<u8>| { acc = acc << bits | v as u64; n += bits as u32; while n >= 8 { o.push((acc >> (n - 8)) as u8); n -= 8; } };
    for (t, c, v, bits) in words { let (code, len) = huff[t].2[c as usize]; put(code, len, &mut o); put(v, bits, &mut o); }
    put(0x7F, 7, &mut o); o.extend([255, 0xD9]); o
}
/// A video like `like` (same size and speed, with sound if that one has it) from packed pictures and sound at any speed `sound.1`.
pub fn write(like: &Movie, pictures: &[Vec<u8>], sound: &[[i16; 2]], rate: u32) -> Res<Vec<u8>> {
    if pictures.is_empty() { return Err("The video has no pictures.".into()); }
    let audio = like.channels > 0; let ch = like.channels.min(2) as usize; let n = pictures.len();
    // sound comes in groups of 14, spread so that it keeps up with the pictures
    let upto: Vec<usize> = (0..=n).map(|i| if i == 0 { 0 } else { ((i as f64 * rate as f64 / like.fps as f64) as usize).div_ceil(14) * 14 }).collect(); let most = upto.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0);
    let tracks: Vec<Vec<u8>> = if !audio { vec![] } else {
        let all: Vec<(Vec<u8>, Vec<[i16; 2]>, [[i32; 2]; 8])> = (0..ch).into_par_iter().map(|c| { let s: Vec<i16> = (0..upto[n]).map(|i| sound.get(i).map_or(0, |x| if ch == 1 { ((x[0] as i32 + x[1] as i32) / 2) as i16 } else { x[c] })).collect(); let coef = brstm::factors(&s); let (mut d, mut past, mut p) = (vec![], vec![], [0i32; 2]); for f in s.chunks(14) { past.push(p.map(|v| v as i16)); d.extend(brstm::frame(f, &coef, &mut p)); } past.push([0; 2]); (d, past, coef) }).collect();
        (0..n).map(|i| { let (a, z) = (upto[i] / 14, upto[i + 1] / 14); let mut o = (((z - a) * 8) as u32).to_be_bytes().to_vec(); o.extend((((z - a) * 14) as u32).to_be_bytes());
            for c in 0..2 { for v in all[c.min(ch - 1)].2.iter().flatten() { o.extend((*v as i16).to_be_bytes()); } } for c in 0..2 { for v in all[c.min(ch - 1)].1[a] { o.extend(v.to_be_bytes()); } } for x in &all { o.extend(&x.0[a * 8..z * 8]); } o }).collect()
    };
    let tr = if audio { like.tracks as usize } else { 0 }; let head = if audio { 16 } else { 12 };
    let vid = |i: usize| pictures[i].len().next_multiple_of(4); let snd = |i: usize| tracks.get(i).map_or(0, Vec::len);
    let size = |i: usize| (head + vid(i) + snd(i) * tr).next_multiple_of(32); let total: usize = (0..n).map(size).sum(); let first = if audio { 0x60 } else { 0x50 };
    let mut o = b"THP\0".to_vec(); let b32 = |o: &mut Vec<u8>, v: usize| o.extend((v as u32).to_be_bytes());
    b32(&mut o, 0x11000); b32(&mut o, (0..n).map(size).max().unwrap()); b32(&mut o, if audio { most } else { 0 }); o.extend(like.fps.to_be_bytes());
    for v in [n, size(0), total, 0x30, 0, first, first + total - size(n - 1)] { b32(&mut o, v); }
    b32(&mut o, like.parts.min(1 + audio as usize)); let mut kinds = [255u8; 16]; kinds[0] = 0; if audio { kinds[1] = 1; } o.extend(kinds);
    for v in [like.w as usize, like.h as usize, 0] { b32(&mut o, v); } if audio { for v in [ch, rate as usize, upto[n], tr] { b32(&mut o, v); } } o.resize(first, 0);
    for i in 0..n {
        let at = o.len(); for v in [size((i + 1) % n), size((i + n - 1) % n), vid(i)] { b32(&mut o, v); } if audio { b32(&mut o, snd(i)); }
        o.extend(&pictures[i]); o.resize(at + head + vid(i), 0); for _ in 0..tr { o.extend(&tracks[i]); } o.resize(at + size(i), 0);
    }
    Ok(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_video_survives() {
        let pic = |k: usize| Image { w: 64, h: 48, rgba: (0..64 * 48).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 5) as u8, (k * 8) as u8, 255]).collect() };
        let like = Movie { data: vec![], frames: vec![], w: 64, h: 48, fps: 59.94, channels: 2, rate: 32000, tracks: 2, parts: 2 };
        let p: Vec<Vec<u8>> = (0..30).map(|k| pack_picture(&pic(k), 92)).collect(); let s: Vec<[i16; 2]> = (0..16000).map(|i| [((i as f32 * 0.05).sin() * 9000.) as i16, ((i as f32 * 0.09).sin() * 7000.) as i16]).collect();
        let m = Movie::parse(write(&like, &p, &s, 32000).unwrap()).unwrap(); assert_eq!((m.len(), m.w, m.h, m.tracks), (30, 64, 48, 2));
        for k in [0, 7, 29] { let a = m.picture(k).unwrap(); let b = pic(k); let d: u32 = a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b) as u32).sum(); assert!(d / (64 * 48) < 12, "{d}"); }
        let t = m.sound(); assert!(t.len() >= 16000 - 14); let e: f64 = t.iter().zip(&s).map(|(a, b)| (a[1] as f64 - b[1] as f64).powi(2)).sum::<f64>() / 16000.; assert!(e < 20000., "{e}");
    }
}
