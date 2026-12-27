//! The game's letters (.brfnt): every sign as a picture with its measurements. New signs and whole new typefaces can go in.
use std::collections::BTreeMap;

use crate::{layout::{w16, w32}, tex::{self, Image}};
type Res<T> = Result<T, String>;
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph { pub image: Image, pub left: i8, pub wide: u8, pub step: i8 }
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// Letter width and height the layouts count with.
    pub size: (u8, u8), pub line: i8, pub rise: u8, pub base: i8, pub cell: (u8, u8), pub format: u16, pub encoding: u8, kind: u8, other: u16, spare: [u8; 3], most: u8, sheet: (u16, u16),
    pub glyphs: Vec<Glyph>, pub signs: BTreeMap<u16, u16>, version: u16,
}
impl Font {
    pub fn parse(b: &[u8]) -> Res<Self> {
        let bad = || "The letters file is cut short.".to_owned();
        if !b.starts_with(b"RFNT") || b.len() < 0x40 { return Err("This isn't a file of letters.".into()); }
        let f = w16(b, 12) + 8; let g = w32(b, f + 8);
        let (cw, ch) = (*b.get(g).ok_or_else(bad)? as usize, b[g + 1] as usize);
        let (bytes, sheets, fmt, row, col, w, h, data) = (w32(b, g + 4), w16(b, g + 8), w16(b, g + 10), w16(b, g + 12), w16(b, g + 14), w16(b, g + 16), w16(b, g + 18), w32(b, g + 20));
        let mut s = Self { kind: b[f], line: b[f + 1] as i8, other: w16(b, f + 2) as u16, spare: b[f + 4..f + 7].try_into().unwrap(), encoding: b[f + 7], size: (b[f + 21], b[f + 20]), rise: b[f + 22], base: b[g + 2] as i8, most: b[g + 3], cell: (cw as u8, ch as u8), format: fmt as u16, sheet: (w as u16, h as u16), glyphs: vec![], signs: BTreeMap::new(), version: w16(b, 6) as u16 };
        if fmt > 14 || row == 0 || col == 0 || row * (cw + 1) > w + 1 || col * (ch + 1) > h + 1 { return Err("The letters' measurements don't add up.".into()); }
        let mut at = w32(b, f + 16);
        while at > 0 {
            let (a, z, how) = (w16(b, at), w16(b, at + 2), w16(b, at + 4)); let d = at + 12;
            if z < a || d > b.len() { return Err(bad()); }
            match how { 0 => for c in a..=z { s.signs.insert(c as u16, (w16(b, d) + c - a) as u16); }, 1 => for c in a..=z { let i = w16(b, d + (c - a) * 2); if i != 0xFFFF { s.signs.insert(c as u16, i as u16); } }, _ => for k in 0..w16(b, d) { s.signs.insert(w16(b, d + 2 + k * 4) as u16, w16(b, d + 4 + k * 4) as u16); } }
            let next = w32(b, at + 8); if next <= at { break; } at = next;
        }
        let n = s.signs.values().max().map_or(0, |x| *x as usize + 1);
        let mut widths = vec![(b[f + 4] as i8, b[f + 5], b[f + 6] as i8); n];
        let mut at = w32(b, f + 12);
        while at > 0 { let (a, z) = (w16(b, at), w16(b, at + 2)); for i in a..=z.min(n.saturating_sub(1)) { let q = at + 8 + (i - a) * 3; if q + 3 > b.len() { return Err(bad()); } widths[i] = (b[q] as i8, b[q + 1], b[q + 2] as i8); } let next = w32(b, at + 4); if next <= at { break; } at = next; }
        let pages: Vec<Image> = (0..sheets).map(|i| tex::decode(fmt as u32, w, h, b.get(data + i * bytes..).ok_or_else(bad)?, &[])).collect::<Res<_>>()?;
        for (i, (left, wide, step)) in widths.into_iter().enumerate() {
            let (p, k) = (i / (row * col), i % (row * col)); let (x0, y0) = (k % row * (cw + 1) + 1, k / row * (ch + 1) + 1);
            let mut im = Image::plain(wide as u32, ch as u32, [0; 4]);
            if let Some(q) = pages.get(p) { for y in 0..ch { for x in 0..wide as usize { if x0 + x < w && y0 + y < h { let (a, d) = (((y0 + y) * w + x0 + x) * 4, (y * wide as usize + x) * 4); im.rgba[d..d + 4].copy_from_slice(&q.rgba[a..a + 4]); } } } }
            s.glyphs.push(Glyph { image: im, left, wide, step });
        }
        Ok(s)
    }
    pub fn has(&self, c: char) -> bool { u16::try_from(c as u32).is_ok_and(|c| self.signs.contains_key(&c)) }
    pub fn glyph(&self, c: char) -> Option<&Glyph> { let i = u16::try_from(c as u32).ok().and_then(|c| self.signs.get(&c)).copied().unwrap_or(self.other); self.glyphs.get(i as usize) }
    /// Puts a sign in: replaces the picture it has or adds a new one.
    pub fn put(&mut self, c: char, g: Glyph) -> Res<()> {
        let k = u16::try_from(c as u32).map_err(|_| "The game can't use that sign.")?;
        if g.image.w > 255 || g.image.h != self.cell.1 as u32 || g.wide as u32 != g.image.w { return Err(format!("A sign must be {} points high and at most 255 wide.", self.cell.1)); }
        match self.signs.get(&k) { Some(i) if self.signs.values().filter(|x| *x == i).count() == 1 => self.glyphs[*i as usize] = g, _ => { self.signs.insert(k, self.glyphs.len() as u16); self.glyphs.push(g); } }
        Ok(())
    }
    pub fn write(&self) -> Res<Vec<u8>> {
        let cw = self.glyphs.iter().map(|g| g.wide).max().unwrap_or(1).max(self.cell.0) as usize; let ch = self.cell.1 as usize;
        let mut w = self.sheet.0 as usize; while w < cw + 1 { w *= 2; }
        let mut h = self.sheet.1 as usize; while h < ch + 1 { h *= 2; }
        let row = w / (cw + 1); while (h / (ch + 1)) * row * 24 < self.glyphs.len() && h < 1024 { h *= 2; }
        let col = h / (ch + 1); let sheets = self.glyphs.len().div_ceil(row * col).max(1); let bytes = tex::size(self.format as u32, w, h);
        let mut o = b"RFNT\xFE\xFF".to_vec(); o.extend(self.version.to_be_bytes()); o.extend([0; 4]); o.extend([0, 16, 0, 0]);
        let b32 = |o: &mut Vec<u8>, v: usize| o.extend((v as u32).to_be_bytes()); let b16 = |o: &mut Vec<u8>, v: usize| o.extend((v as u16).to_be_bytes());
        // finf 0x10..0x30, tglp 0x30..
        let data = 0x60; let widths_at = data + sheets * bytes; let widths_len = (16 + self.glyphs.len() * 3).next_multiple_of(4); let map_at = widths_at + widths_len;
        o.extend(b"FINF"); b32(&mut o, 0x20); o.extend([self.kind, self.line as u8]); b16(&mut o, self.other as usize); o.extend(self.spare); o.push(self.encoding);
        for v in [0x38, widths_at + 8, map_at + 8] { b32(&mut o, v); } o.extend([self.size.1, self.size.0, self.rise, 0]);
        o.extend(b"TGLP"); b32(&mut o, 0x30 + sheets * bytes); o.extend([cw as u8, ch as u8, self.base as u8, self.most.max(cw as u8)]); b32(&mut o, bytes);
        for v in [sheets, self.format as usize, row, col, w, h] { b16(&mut o, v); } b32(&mut o, data); o.resize(data, 0);
        for p in 0..sheets {
            let mut im = Image::plain(w as u32, h as u32, [0; 4]); if self.format == 5 || self.format == 6 || self.format == 2 || self.format == 3 { im.rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|c| *c = [255, 255, 255, 0]); }
            for (k, g) in self.glyphs.iter().skip(p * row * col).take(row * col).enumerate() { let (x0, y0) = (k % row * (cw + 1) + 1, k / row * (ch + 1) + 1); let gw = g.image.w as usize; for y in 0..ch.min(h - y0) { let (a, d) = (y * gw * 4, ((y0 + y) * w + x0) * 4); im.rgba[d..d + gw * 4].copy_from_slice(&g.image.rgba[a..a + gw * 4]); } }
            o.extend(tex::encode(self.format as u32, &im)?); o.resize(data + (p + 1) * bytes, 0);
        }
        o.extend(b"CWDH"); b32(&mut o, widths_len); b16(&mut o, 0); b16(&mut o, self.glyphs.len().max(1) - 1); b32(&mut o, 0); for g in &self.glyphs { o.extend([g.left as u8, g.wide, g.step as u8]); } o.resize(map_at, 0);
        let n = (22 + self.signs.len() * 4).next_multiple_of(4);
        o.extend(b"CMAP"); b32(&mut o, n); for v in [0, 0xFFFF, 2, 0] { b16(&mut o, v); } b32(&mut o, 0); b16(&mut o, self.signs.len()); for (c, i) in &self.signs { b16(&mut o, *c as usize); b16(&mut o, *i as usize); } o.resize(map_at + n, 0);
        let len = o.len(); o[8..12].copy_from_slice(&(len as u32).to_be_bytes()); o[14..16].copy_from_slice(&4u16.to_be_bytes());
        Ok(o)
    }
}
