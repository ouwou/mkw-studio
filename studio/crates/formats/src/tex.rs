//! The Wii's picture formats.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
impl Image {
    pub fn plain(w: u32, h: u32, c: [u8; 4]) -> Self { Self { w, h, rgba: c.repeat((w * h) as usize) } }
    /// Half as wide and high.
    pub fn half(&self) -> Self {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let g = |x: u32, y: u32, c: u32| self.rgba[((y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 4 + c) as usize] as u32;
        let rgba = (0..w * h * 4).map(|k| { let (x, y, c) = (k / 4 % w * 2, k / 4 / w * 2, k % 4); ((g(x, y, c) + g(x + 1, y, c) + g(x, y + 1, c) + g(x + 1, y + 1, c)) / 4) as u8 }).collect();
        Self { w, h, rgba }
    }
    /// Smooth resizing. The console wants sides that are powers of two.
    pub fn resized(&self, w: u32, h: u32) -> Self {
        let mut s = self.clone();
        while s.w >= w * 2 && s.h >= h * 2 { s = s.half(); }
        if (s.w, s.h) == (w, h) { return s; }
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { for x in 0..w {
            let (fx, fy) = (((x as f32 + 0.5) * s.w as f32 / w as f32 - 0.5).max(0.), ((y as f32 + 0.5) * s.h as f32 / h as f32 - 0.5).max(0.));
            let (x0, y0) = (fx as u32, fy as u32);
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            for c in 0..4 {
                let g = |x: u32, y: u32| s.rgba[((y.min(s.h - 1) * s.w + x.min(s.w - 1)) * 4 + c) as usize] as f32;
                let v = (g(x0, y0) * (1. - tx) + g(x0 + 1, y0) * tx) * (1. - ty) + (g(x0, y0 + 1) * (1. - tx) + g(x0 + 1, y0 + 1) * tx) * ty;
                rgba.push((v + 0.5) as u8);
            }
        } }
        Self { w, h, rgba }
    }
    /// The nearest size the console takes, no larger than `most`.
    pub fn fitted(&self, most: u32) -> Self {
        let f = |v: u32| { let up = v.next_power_of_two(); (if up - v > v - up / 2 { up / 2 } else { up }).clamp(8, most) };
        self.resized(f(self.w), f(self.h))
    }
    /// 0 nowhere see-through, 1 holes only, 2 soft edges or glass.
    pub fn clearness(&self) -> u8 {
        let (mut hole, mut soft) = (0usize, 0usize);
        for p in self.rgba.chunks_exact(4) { if p[3] < 16 { hole += 1 } else if p[3] < 240 { soft += 1 } }
        let n = self.rgba.len() / 4;
        if soft * 12 > n { 2 } else if hole + soft > 0 { 1 } else { 0 }
    }
}
pub const FORMATS: [(u32, &str); 11] = [(0, "I4"), (1, "I8"), (2, "IA4"), (3, "IA8"), (4, "RGB565"), (5, "RGB5A3"), (6, "RGBA32"), (8, "C4"), (9, "C8"), (10, "C14X2"), (14, "CMPR")];

fn c565(v: u16) -> [u8; 4] {
    let (r, g, b) = ((v >> 11) as u32, (v >> 5 & 63) as u32, (v & 31) as u32);
    [(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8, 255]
}
fn c5a3(v: u16) -> [u8; 4] {
    if v >> 15 == 1 {
        let x = |s: u16| { let c = (v >> s & 31) as u32; (c << 3 | c >> 2) as u8 };
        [x(10), x(5), x(0), 255]
    } else {
        let a = (v >> 12 & 7) as u32;
        [(v >> 8 & 15) as u8 * 17, (v >> 4 & 15) as u8 * 17, (v & 15) as u8 * 17, (a << 5 | a << 2 | a >> 1) as u8]
    }
}
/// Tile width, tile height, bytes per tile.
fn tile(fmt: u32) -> (usize, usize, usize) {
    match fmt {
        0 | 8 | 14 => (8, 8, 32),
        1 | 2 | 9 => (8, 4, 32),
        6 => (4, 4, 64),
        _ => (4, 4, 32),
    }
}
pub fn size(fmt: u32, w: usize, h: usize) -> usize {
    let (tw, th, n) = tile(fmt);
    w.div_ceil(tw) * h.div_ceil(th) * n
}
pub fn palette(fmt: u32, b: &[u8]) -> Vec<[u8; 4]> {
    b.chunks_exact(2).map(|x| match fmt {
        0 => [x[1], x[1], x[1], x[0]],
        1 => c565(u16::from_be_bytes([x[0], x[1]])),
        _ => c5a3(u16::from_be_bytes([x[0], x[1]])),
    }).collect()
}
pub fn decode(fmt: u32, w: usize, h: usize, b: &[u8], pal: &[[u8; 4]]) -> Result<Image, String> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || b.len() < size(fmt, w, h) {
        return Err("The picture data is cut short.".into());
    }
    let mut o = vec![0u8; w * h * 4];
    let (tw, th, n) = tile(fmt);
    let at = |i: usize| pal.get(i).copied().unwrap_or([255, 0, 255, 255]);
    let mut t = 0;
    for ty in (0..h).step_by(th) {
        for tx in (0..w).step_by(tw) {
            let c = &b[t..t + n];
            t += n;
            let mut put = |x: usize, y: usize, v: [u8; 4]| {
                if tx + x < w && ty + y < h {
                    let p = ((ty + y) * w + tx + x) * 4;
                    o[p..p + 4].copy_from_slice(&v);
                }
            };
            if fmt == 14 {
                for s in 0..4 {
                    let d = &c[s * 8..s * 8 + 8];
                    let (c0, c1) = (u16::from_be_bytes([d[0], d[1]]), u16::from_be_bytes([d[2], d[3]]));
                    let (a, z) = (c565(c0), c565(c1));
                    let mix = |p: i32, q: i32, d: i32| { let f = |i: usize| ((a[i] as i32 * p + z[i] as i32 * q) / d) as u8; [f(0), f(1), f(2), 255] };
                    let set = if c0 > c1 { [a, z, mix(5, 3, 8), mix(3, 5, 8)] } else { let m = mix(1, 1, 2); [a, z, m, [m[0], m[1], m[2], 0]] };
                    for y in 0..4 {
                        for x in 0..4 {
                            put(x + (s & 1) * 4, y + (s >> 1) * 4, set[(d[4 + y] >> (6 - 2 * x) & 3) as usize]);
                        }
                    }
                }
                continue;
            }
            for y in 0..th {
                for x in 0..tw {
                    let i = y * tw + x;
                    let h16 = |i: usize| u16::from_be_bytes([c[i * 2], c[i * 2 + 1]]);
                    let four = |i: usize| if i & 1 == 0 { c[i / 2] >> 4 } else { c[i / 2] & 15 };
                    put(x, y, match fmt {
                        0 => [four(i) * 17; 4],
                        1 => [c[i]; 4],
                        2 => { let l = (c[i] & 15) * 17; [l, l, l, (c[i] >> 4) * 17] }
                        3 => [c[i * 2 + 1], c[i * 2 + 1], c[i * 2 + 1], c[i * 2]],
                        4 => c565(h16(i)),
                        5 => c5a3(h16(i)),
                        6 => [c[i * 2 + 1], c[32 + i * 2], c[33 + i * 2], c[i * 2]],
                        8 => at(four(i) as usize),
                        9 => at(c[i] as usize),
                        10 => at((h16(i) & 0x3FFF) as usize),
                        _ => return Err(format!("Picture format {fmt} isn't known.")),
                    });
                }
            }
        }
    }
    Ok(Image { w: w as u32, h: h as u32, rgba: o })
}

fn to565(c: [f32; 3]) -> u16 {
    let q = |v: f32, m: f32| (v.clamp(0., 255.) / 255. * m + 0.5) as u16;
    q(c[0], 31.) << 11 | q(c[1], 63.) << 5 | q(c[2], 31.)
}
/// Same layout as [`decode`], for every format that has no palette.
pub fn encode(fmt: u32, i: &Image) -> Result<Vec<u8>, String> {
    if matches!(fmt, 8..=10) {
        return Err("Pictures with a colour palette can't be replaced yet.".into());
    }
    let (w, h) = (i.w as usize, i.h as usize);
    let at = |x: usize, y: usize| { let p = (y.min(h - 1) * w + x.min(w - 1)) * 4; [i.rgba[p], i.rgba[p + 1], i.rgba[p + 2], i.rgba[p + 3]] };
    let grey = |c: [u8; 4]| ((c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29) >> 8) as u8;
    let (tw, th, _) = tile(fmt);
    let mut o = vec![];
    for ty in (0..h).step_by(th) {
        for tx in (0..w).step_by(tw) {
            let px: Vec<_> = (0..tw * th).map(|k| at(tx + k % tw, ty + k / tw)).collect();
            match fmt {
                0 => o.extend(px.chunks(2).map(|p| grey(p[0]) & 0xF0 | grey(p[1]) >> 4)),
                1 => o.extend(px.iter().map(|p| grey(*p))),
                2 => o.extend(px.iter().map(|p| p[3] & 0xF0 | grey(*p) >> 4)),
                3 => o.extend(px.iter().flat_map(|p| [p[3], grey(*p)])),
                4 => o.extend(px.iter().flat_map(|p| to565([p[0] as f32, p[1] as f32, p[2] as f32]).to_be_bytes())),
                5 => o.extend(px.iter().flat_map(|p| { let [r, g, b, a] = p.map(u16::from); if a > 238 { 1 << 15 | (r >> 3) << 10 | (g >> 3) << 5 | b >> 3 } else { (a >> 5) << 12 | (r >> 4) << 8 | (g >> 4) << 4 | b >> 4 } }.to_be_bytes())),
                6 => { o.extend(px.iter().flat_map(|p| [p[3], p[0]])); o.extend(px.iter().flat_map(|p| [p[1], p[2]])); }
                14 => for s in 0..4 {
                    let b: Vec<_> = (0..16).map(|k| px[((s >> 1) * 4 + k / 4) * 8 + (s & 1) * 4 + k % 4]).collect();
                    let solid: Vec<[f32; 3]> = b.iter().filter(|p| p[3] >= 128).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
                    let n = solid.len().max(1) as f32;
                    let mean = [0, 1, 2].map(|c| solid.iter().map(|p| p[c]).sum::<f32>() / n);
                    // main direction of the block's colours
                    let mut d = [1f32, 1., 1.];
                    for _ in 0..4 {
                        let mut e = [0f32; 3];
                        for p in &solid { let k = (0..3).map(|c| (p[c] - mean[c]) * d[c]).sum::<f32>(); (0..3).for_each(|c| e[c] += k * (p[c] - mean[c])); }
                        let l = e.iter().map(|x| x * x).sum::<f32>().sqrt();
                        if l < 1e-3 { break; }
                        d = e.map(|x| x / l);
                    }
                    let k = |p: &[f32; 3]| (0..3).map(|c| (p[c] - mean[c]) * d[c]).sum::<f32>();
                    let (lo, hi) = solid.iter().map(k).fold((0f32, 0f32), |a, v| (a.0.min(v), a.1.max(v)));
                    let (mut c0, mut c1) = (to565([0, 1, 2].map(|c| mean[c] + d[c] * hi)), to565([0, 1, 2].map(|c| mean[c] + d[c] * lo)));
                    let clear = b.iter().any(|p| p[3] < 128);
                    if (c0 > c1) == clear { std::mem::swap(&mut c0, &mut c1); }
                    let (a, z) = (c565(c0).map(|x| x as f32), c565(c1).map(|x| x as f32));
                    let mix = |t: f32| [0, 1, 2].map(|c| a[c] * (1. - t) + z[c] * t);
                    let set = if c0 > c1 { vec![mix(0.), mix(1.), mix(0.375), mix(0.625)] } else { vec![mix(0.), mix(1.), mix(0.5)] };
                    o.extend(c0.to_be_bytes());
                    o.extend(c1.to_be_bytes());
                    for r in b.chunks(4) {
                        o.push(r.iter().fold(0, |v, p| v << 2 | if p[3] < 128 { 3 } else { let e = |q: &[f32; 3]| (0..3).map(|c| (q[c] - p[c] as f32).powi(2)).sum::<f32>(); (0..set.len()).min_by(|x, y| e(&set[*x]).total_cmp(&e(&set[*y]))).unwrap() as u8 }));
                    }
                },
                _ => return Err("This picture format can't be written.".into()),
            }
        }
    }
    Ok(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_survive() {
        let (w, h) = (32, 16);
        let i = Image { w, h, rgba: (0..w * h).flat_map(|k| { let v = (k % w * 8) as u8; [v, v, v, 255] }).collect() };
        for f in [0, 1, 2, 3, 4, 5, 6, 14] {
            let b = encode(f, &i).unwrap();
            assert_eq!(b.len(), size(f, w as usize, h as usize), "{f}");
            let d = decode(f, w as usize, h as usize, &b, &[]).unwrap();
            let e = d.rgba.chunks(4).zip(i.rgba.chunks(4)).map(|(a, b)| a[0].abs_diff(b[0])).max().unwrap();
            assert!(e < 20, "format {f} off by {e}");
        }
    }
}
