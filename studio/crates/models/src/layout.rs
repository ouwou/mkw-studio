//! The game's screens: layouts (.brlyt), their movements (.brlan) and controls (.brctr), read, changed, written and drawn.
use std::collections::HashMap;
use std::sync::Arc;

use glam::{EulerRot, Mat4, Vec2, Vec3, vec2, vec3};
use rayon::prelude::*;

use crate::{font::Font, tex::Image};
type Res<T> = Result<T, String>;
fn cut<T>() -> Res<T> { Err("The menu file is cut short.".into()) }
pub fn w16(b: &[u8], at: usize) -> usize { b.get(at..at + 2).map_or(0, |x| u16::from_be_bytes([x[0], x[1]]) as usize) }
pub fn w32(b: &[u8], at: usize) -> usize { b.get(at..at + 4).map_or(0, |x| u32::from_be_bytes(x.try_into().unwrap()) as usize) }
pub fn wf(b: &[u8], at: usize) -> f32 { f32::from_bits(w32(b, at) as u32) }
fn p16(b: &mut [u8], at: usize, v: usize) { if let Some(x) = b.get_mut(at..at + 2) { x.copy_from_slice(&(v as u16).to_be_bytes()); } }
fn pf(b: &mut [u8], at: usize, v: f32) { if let Some(x) = b.get_mut(at..at + 4) { x.copy_from_slice(&v.to_be_bytes()); } }
fn word(b: &[u8], at: usize, most: usize) -> String { b.get(at..).unwrap_or(&[]).iter().take(most).take_while(|c| **c != 0).map(|c| *c as char).collect() }
fn put_word(b: &mut [u8], at: usize, n: usize, s: &str) { if let Some(x) = b.get_mut(at..at + n) { x.fill(0); for (a, c) in x.iter_mut().zip(s.bytes()) { *a = c; } } }
fn section(o: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) { o.extend(kind); o.extend((body.len() as u32 + 8).to_be_bytes()); o.extend(body); }

/// One thing on a screen. `raw` is its data as in the file, so what isn't understood survives.
#[derive(Clone, Debug, PartialEq)]
pub struct Pane { pub kind: [u8; 4], pub raw: Vec<u8>, pub user: Vec<Vec<u8>>, pub kids: Vec<Pane> }
/// The numbers every pane has: place, turn, stretch and size.
pub const PLACE: [(&str, usize); 10] = [("x", 28), ("y", 32), ("z", 36), ("turn_x", 40), ("turn_y", 44), ("turn", 48), ("stretch_x", 52), ("stretch_y", 56), ("width", 60), ("height", 64)];
impl Pane {
    pub fn new(kind: &[u8; 4], name: &str, w: f32, h: f32) -> Self {
        let mut raw = vec![0; 68];
        raw[..3].copy_from_slice(&[1, 4, 255]);
        let mut p = Self { kind: *kind, raw: vec![], user: vec![], kids: vec![] };
        for (at, v) in [(52, 1.), (56, 1.), (60, w), (64, h)] { pf(&mut raw, at, v); }
        p.raw = raw; p.rename(name); p
    }
    pub fn picture(name: &str, w: f32, h: f32, mat: usize) -> Self {
        let mut p = Self::new(b"pic1", name, w, h);
        p.raw.extend([255; 16]); p.raw.extend((mat as u16).to_be_bytes()); p.raw.extend([1, 0]);
        for v in [0f32, 0., 1., 0., 0., 1., 1., 1.] { p.raw.extend(v.to_be_bytes()); }
        p
    }
    pub fn text_box(name: &str, w: f32, h: f32, mat: usize, font: usize, text: &str) -> Self {
        let mut p = Self::new(b"txt1", name, w, h);
        p.raw.extend([0; 4]); for v in [mat, font] { p.raw.extend((v as u16).to_be_bytes()); }
        p.raw.extend([4, 0, 0, 0]); p.raw.extend(116u32.to_be_bytes()); p.raw.extend([255; 8]);
        for v in [32f32, 32., 0., 0.] { p.raw.extend(v.to_be_bytes()); }
        p.set_text(text); p
    }
    pub fn name(&self) -> String { word(&self.raw, 4, 16) }
    pub fn rename(&mut self, n: &str) { put_word(&mut self.raw, 4, 16, n); }
    pub fn shown(&self) -> bool { self.raw[0] & 1 > 0 }
    pub fn show(&mut self, on: bool) { self.raw[0] = self.raw[0] & !1 | on as u8; }
    /// Whether its clearness goes on to what is inside it.
    pub fn passes(&self) -> bool { self.raw[0] & 2 > 0 }
    pub fn set_passes(&mut self, on: bool) { self.raw[0] = self.raw[0] & !2 | (on as u8) << 1; }
    /// Which point of the pane its place means: across, then down.
    pub fn anchor(&self) -> (u8, u8) { (self.raw[1] % 3, self.raw[1] / 3) }
    pub fn set_anchor(&mut self, a: (u8, u8)) { self.raw[1] = a.0 + a.1 * 3; }
    pub fn alpha(&self) -> u8 { self.raw[2] }
    pub fn set_alpha(&mut self, a: u8) { self.raw[2] = a; }
    pub fn at(&self, i: usize) -> f32 { wf(&self.raw, PLACE[i].1) }
    pub fn put(&mut self, i: usize, v: f32) { pf(&mut self.raw, PLACE[i].1, v); }
    pub fn size(&self) -> Vec2 { vec2(self.at(8), self.at(9)) }
    fn matrix(&self) -> Mat4 {
        Mat4::from_translation(vec3(self.at(0), self.at(1), self.at(2))) * Mat4::from_euler(EulerRot::ZYX, self.at(5).to_radians(), self.at(4).to_radians(), self.at(3).to_radians()) * Mat4::from_scale(vec3(self.at(6), self.at(7), 1.))
    }
    /// Where its picture settings start: four corner colours, material, texture places.
    fn face(&self) -> Option<usize> { match &self.kind { b"pic1" => Some(68), b"wnd1" => Some(w32(&self.raw, 88).checked_sub(8)?).filter(|x| *x + 20 <= self.raw.len()), _ => None } }
    pub fn corners(&self) -> Option<[[u8; 4]; 4]> { let f = self.face()?; Some([0, 1, 2, 3].map(|i| self.raw[f + i * 4..f + i * 4 + 4].try_into().unwrap())) }
    pub fn set_corner(&mut self, i: usize, c: [u8; 4]) { if let Some(f) = self.face() { self.raw[f + i * 4..f + i * 4 + 4].copy_from_slice(&c); } }
    pub fn material(&self) -> Option<usize> { if &self.kind == b"txt1" { return Some(w16(&self.raw, 72)); } self.face().map(|f| w16(&self.raw, f + 16)) }
    pub fn set_material(&mut self, m: usize) { if &self.kind == b"txt1" { p16(&mut self.raw, 72, m); } else if let Some(f) = self.face() { p16(&mut self.raw, f + 16, m); } }
    /// The part of the picture each corner shows, once per texture.
    pub fn uvs(&self) -> Vec<[Vec2; 4]> {
        let Some(f) = self.face() else { return vec![] };
        (0..self.raw[f + 18] as usize).filter(|k| f + 52 + k * 32 <= self.raw.len()).map(|k| [0, 1, 2, 3].map(|i| vec2(wf(&self.raw, f + 20 + k * 32 + i * 8), wf(&self.raw, f + 24 + k * 32 + i * 8)))).collect()
    }
    pub fn set_uv(&mut self, k: usize, i: usize, v: Vec2) { if let Some(f) = self.face() { pf(&mut self.raw, f + 20 + k * 32 + i * 8, v.x); pf(&mut self.raw, f + 24 + k * 32 + i * 8, v.y); } }
    pub fn text(&self) -> Option<String> {
        if &self.kind != b"txt1" { return None; }
        let at = w32(&self.raw, 80).checked_sub(8)?;
        let u: Vec<u16> = self.raw.get(at..)?.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).take_while(|c| *c != 0).collect();
        Some(String::from_utf16_lossy(&u))
    }
    pub fn set_text(&mut self, t: &str) {
        let at = w32(&self.raw, 80).saturating_sub(8).max(108);
        self.raw.resize(at, 0);
        let b: Vec<u8> = t.encode_utf16().chain([0]).flat_map(u16::to_be_bytes).collect();
        let was = w16(&self.raw, 68); p16(&mut self.raw, 68, was.max(b.len())); p16(&mut self.raw, 70, b.len());
        self.raw.extend(b); while self.raw.len() % 4 > 0 { self.raw.push(0); }
    }
    pub fn font(&self) -> usize { w16(&self.raw, 74) }
    pub fn set_font(&mut self, f: usize) { p16(&mut self.raw, 74, f); }
    /// Where the words stand in their box (0 to 8, in rows), and how lines line up (0 as the box, 1 left, 2 middle, 3 right).
    pub fn words_at(&self) -> (u8, u8) { (self.raw[76], self.raw[77]) }
    pub fn set_words_at(&mut self, a: (u8, u8)) { (self.raw[76], self.raw[77]) = a; }
    /// Letter width and height, space between letters and between lines.
    pub fn letter(&self, i: usize) -> f32 { wf(&self.raw, 92 + i * 4) }
    pub fn set_letter(&mut self, i: usize, v: f32) { pf(&mut self.raw, 92 + i * 4, v); }
    pub fn ink(&self, i: usize) -> [u8; 4] { self.raw[84 + i * 4..88 + i * 4].try_into().unwrap() }
    pub fn set_ink(&mut self, i: usize, c: [u8; 4]) { self.raw[84 + i * 4..88 + i * 4].copy_from_slice(&c); }
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Pane, usize), deep: usize) { f(self, deep); for k in &self.kids { k.walk(f, deep + 1); } }
    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut Pane)) { f(self); for k in &mut self.kids { k.walk_mut(f); } }
    pub fn find(&self, n: &str) -> Option<&Pane> { if self.name() == n { return Some(self); } self.kids.iter().find_map(|k| k.find(n)) }
    pub fn find_mut(&mut self, n: &str) -> Option<&mut Pane> { if self.name() == n { return Some(self); } self.kids.iter_mut().find_map(|k| k.find_mut(n)) }
    fn parent_of(&mut self, n: &str) -> Option<(&mut Pane, usize)> {
        if let Some(i) = self.kids.iter().position(|k| k.name() == n) { return Some((self, i)); }
        self.kids.iter_mut().find_map(|k| k.parent_of(n))
    }
    fn write(&self, o: &mut Vec<u8>) {
        section(o, &self.kind, &self.raw);
        for u in &self.user { section(o, b"usd1", u); }
        if !self.kids.is_empty() { section(o, b"pas1", &[]); for k in &self.kids { k.write(o); } section(o, b"pae1", &[]); }
    }
}
/// What a picture is drawn with: colours, pictures and how they mix. Kept as in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Mat { pub raw: Vec<u8> }
struct Parts { tex: usize, ntex: usize, srt: usize, nsrt: usize, gen_: usize, ngen: usize, chan: Option<usize>, col: Option<usize>, swap: Option<usize>, stage: usize, nstage: usize, test: Option<usize>, blend: Option<usize> }
impl Mat {
    pub fn plain(name: &str, pic: usize) -> Self {
        let mut raw = vec![0; 20];
        for c in [[0i16; 4], [255; 4], [255; 4]] { for v in c { raw.extend(v.to_be_bytes()); } }
        // clear where the picture is clear, its own colours elsewhere
        raw[20..28].fill(0); raw.extend([255; 16]); raw.extend(0x0000_0111u32.to_be_bytes());
        raw.extend((pic as u16).to_be_bytes()); raw.extend([0, 0]);
        for v in [0f32, 0., 0., 1., 1.] { raw.extend(v.to_be_bytes()); }
        raw.extend([1, 4, 30, 0]);
        let mut m = Self { raw }; m.rename(name); m
    }
    pub fn name(&self) -> String { word(&self.raw, 0, 20) }
    pub fn rename(&mut self, n: &str) { put_word(&mut self.raw, 0, 20, n); }
    fn parts(&self) -> Parts {
        let f = w32(&self.raw, 60); let n = |at: usize, bits: usize| f >> at & (1 << bits) - 1;
        let mut at = 64; let mut take = |k: usize, size: usize| { let a = at; at += k * size; a };
        let (ntex, nsrt, ngen, nstage) = (n(0, 4), n(4, 4), n(8, 4), n(18, 5));
        let (tex, srt, gen_) = (take(ntex, 4), take(nsrt, 20), take(ngen, 4));
        let mut one = |on: usize, size: usize| { let a = take(on, size); (on > 0).then_some(a) };
        let (chan, col, swap) = (one(n(25, 1), 4), one(n(27, 1), 4), one(n(12, 1), 4));
        one(n(13, 2), 20); one(n(15, 3), 4);
        let stage = one(nstage, 16).unwrap_or(0);
        Parts { tex, ntex, srt, nsrt, gen_, ngen, chan, col, swap, stage, nstage, test: one(n(23, 1), 4), blend: one(n(24, 1), 4) }
    }
    /// The three colour registers, which may go beyond 0 to 255.
    pub fn colour(&self, i: usize) -> [i16; 4] { [0, 1, 2, 3].map(|k| w16(&self.raw, 20 + i * 8 + k * 2) as i16) }
    pub fn set_colour(&mut self, i: usize, c: [i16; 4]) { for k in 0..4 { p16(&mut self.raw, 20 + i * 8 + k * 2, c[k] as u16 as usize); } }
    pub fn fixed(&self, i: usize) -> [u8; 4] { self.raw[44 + i * 4..48 + i * 4].try_into().unwrap() }
    pub fn set_fixed(&mut self, i: usize, c: [u8; 4]) { self.raw[44 + i * 4..48 + i * 4].copy_from_slice(&c); }
    pub fn pictures(&self) -> usize { self.parts().ntex }
    /// Which of the layout's pictures it uses.
    pub fn picture(&self, i: usize) -> usize { w16(&self.raw, self.parts().tex + i * 4) }
    pub fn set_picture(&mut self, i: usize, p: usize) { let q = self.parts(); if i < q.ntex { p16(&mut self.raw, q.tex + i * 4, p); } }
    pub fn moves(&self) -> usize { self.parts().nsrt }
    /// How the picture is shifted, turned and stretched: x, y, turn, across, down.
    pub fn shift(&self, i: usize) -> [f32; 5] { let q = self.parts(); [0, 1, 2, 3, 4].map(|k| wf(&self.raw, q.srt + i * 20 + k * 4)) }
    pub fn set_shift(&mut self, i: usize, k: usize, v: f32) { let q = self.parts(); if i < q.nsrt { pf(&mut self.raw, q.srt + i * 20 + k * 4, v); } }
    pub fn wash(&self) -> Option<[u8; 4]> { self.parts().col.map(|a| self.raw[a..a + 4].try_into().unwrap()) }
    pub fn set_wash(&mut self, k: usize, v: u8) { if let Some(a) = self.parts().col { self.raw[a + k] = v; } }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Layout { head: Vec<u8>, pub lyt: Vec<u8>, pub pics: Vec<String>, pub fonts: Vec<String>, pub mats: Vec<Mat>, pub root: Pane, rest: Vec<([u8; 4], Vec<u8>)> }
fn sections(b: &[u8]) -> Res<Vec<([u8; 4], &[u8])>> {
    let mut at = w16(b, 12); let mut l = vec![];
    while at + 8 <= b.len() { let n = w32(b, at + 4); if n < 8 { return cut(); } let Some(d) = b.get(at + 8..at + n) else { return cut() }; l.push((b[at..at + 4].try_into().unwrap(), d)); at += n; }
    Ok(l)
}
fn names(b: &[u8]) -> Vec<String> { (0..w16(b, 0)).map(|i| word(b, 4 + w32(b, 4 + i * 8), 200)).collect() }
fn list(l: &[String]) -> Vec<u8> {
    let mut o = (l.len() as u16).to_be_bytes().to_vec(); o.extend([0; 2]);
    let mut at = l.len() * 8;
    for s in l { o.extend((at as u32).to_be_bytes()); o.extend([0; 4]); at += s.len() + 1; }
    for s in l { o.extend(s.bytes()); o.push(0); }
    while o.len() % 4 > 0 { o.push(0); }
    o
}
impl Layout {
    pub fn parse(b: &[u8]) -> Res<Self> {
        if !b.starts_with(b"RLYT") || w16(b, 12) < 16 || b.len() < w16(b, 12) { return Err("This isn't a menu layout.".into()); }
        let mut s = Self { head: b[..w16(b, 12)].to_vec(), lyt: vec![], pics: vec![], fonts: vec![], mats: vec![], root: Pane { kind: *b"pan1", raw: vec![0; 68], user: vec![], kids: vec![] }, rest: vec![] };
        let mut open: Vec<Vec<Pane>> = vec![vec![]];
        for (k, d) in sections(b)? {
            match &k {
                b"lyt1" => s.lyt = d.to_vec(), b"txl1" => s.pics = names(d), b"fnl1" => s.fonts = names(d),
                b"mat1" => { let n = w16(d, 0); for i in 0..n { let (a, z) = (w32(d, 4 + i * 4) - 8, if i + 1 < n { w32(d, 8 + i * 4) - 8 } else { d.len() }); let Some(x) = d.get(a..z) else { return cut() }; if x.len() < 64 { return cut(); } s.mats.push(Mat { raw: x.to_vec() }); } }
                b"pan1" | b"pic1" | b"txt1" | b"wnd1" | b"bnd1" => { if d.len() < 68 || &k == b"txt1" && d.len() < 108 { return cut(); } open.last_mut().unwrap().push(Pane { kind: k, raw: d.to_vec(), user: vec![], kids: vec![] }); }
                b"usd1" if s.rest.is_empty() && open.last().unwrap().last().is_some() => open.last_mut().unwrap().last_mut().unwrap().user.push(d.to_vec()),
                b"pas1" => open.push(vec![]),
                b"pae1" => { let l = open.pop().unwrap(); let Some(x) = open.last_mut().and_then(|x| x.last_mut()) else { return cut() }; x.kids = l; }
                _ => s.rest.push((k, d.to_vec())),
            }
        }
        if open.len() != 1 || open[0].len() != 1 { return Err("The menu's parts don't belong together.".into()); }
        s.root = open.pop().unwrap().pop().unwrap();
        for i in 0..s.mats.len() { let m = &s.mats[i]; let p = m.parts(); if p.blend.unwrap_or(0).max(p.stage + p.nstage * 16).max(p.gen_ + p.ngen * 4) > m.raw.len() { return cut(); } }
        Ok(s)
    }
    pub fn write(&self) -> Vec<u8> {
        let mut o = self.head.clone();
        section(&mut o, b"lyt1", &self.lyt);
        if !self.pics.is_empty() { section(&mut o, b"txl1", &list(&self.pics)); }
        if !self.fonts.is_empty() { section(&mut o, b"fnl1", &list(&self.fonts)); }
        if !self.mats.is_empty() {
            let mut d = (self.mats.len() as u16).to_be_bytes().to_vec(); d.extend([0; 2]); let mut at = 12 + self.mats.len() * 4;
            for m in &self.mats { d.extend((at as u32).to_be_bytes()); at += m.raw.len(); }
            for m in &self.mats { d.extend(&m.raw); }
            section(&mut o, b"mat1", &d);
        }
        self.root.write(&mut o);
        for (k, d) in &self.rest { section(&mut o, k, d); }
        let n = o.len() as u32; o[8..12].copy_from_slice(&n.to_be_bytes());
        // counts every section, however deep
        let mut c = 0u16; let mut at = w16(&o, 12); while at + 8 <= o.len() { at += w32(&o, at + 4); c += 1; }
        o[14..16].copy_from_slice(&c.to_be_bytes());
        o
    }
    pub fn size(&self) -> Vec2 { vec2(wf(&self.lyt, 4), wf(&self.lyt, 8)) }
    pub fn panes(&self) -> Vec<(&Pane, usize)> { let mut l = vec![]; self.root.walk(&mut |p, d| l.push((p, d)), 0); l }
    /// How the inside of a pane's parent lies on the screen.
    pub fn around(&self, n: &str) -> Mat4 {
        fn go(p: &Pane, n: &str, m: Mat4) -> Option<Mat4> { if p.name() == n { return Some(m); } let m = m * p.matrix(); p.kids.iter().find_map(|k| go(k, n, m)) }
        go(&self.root, n, Mat4::IDENTITY).unwrap_or(Mat4::IDENTITY)
    }
    /// The sets of panes the movements belong to.
    pub fn groups(&self) -> Vec<(String, Vec<String>)> { self.rest.iter().filter(|r| &r.0 == b"grp1").map(|(_, d)| (word(d, 0, 16), (0..w16(d, 16)).map(|i| word(d, 20 + i * 16, 16)).collect())).collect() }
    /// A name nothing on the screen has yet.
    pub fn free_name(&self, n: &str) -> String { let n: String = n.chars().filter(|c| c.is_ascii_graphic()).take(12).collect(); if self.root.find(&n).is_none() && !n.is_empty() { return n; } (2..).map(|i| format!("{n}_{i}")).find(|x| self.root.find(x).is_none()).unwrap() }
    pub fn add(&mut self, into: &str, p: Pane) -> Res<()> { self.root.find_mut(into).ok_or_else(|| format!("There's nothing called {into} on this screen."))?.kids.push(p); Ok(()) }
    pub fn remove(&mut self, n: &str) -> Res<Pane> { let (p, i) = self.root.parent_of(n).ok_or_else(|| format!("{n} can't be removed."))?; Ok(p.kids.remove(i)) }
    /// A second one of the same, with names of its own. The original stays the one the game knows.
    pub fn copy(&mut self, n: &str) -> Res<String> {
        let mut p = self.root.find(n).ok_or_else(|| format!("There's nothing called {n} on this screen."))?.clone();
        let mut l = vec![]; p.walk(&mut |x, _| l.push(x.name()), 0);
        let mut all: Vec<String> = self.panes().iter().map(|x| x.0.name()).collect(); let mut new = l.iter().map(|x| { let k = (2..).map(|i| format!("{}_{i}", &x[..x.len().min(12)])).find(|y| !all.contains(y)).unwrap(); all.push(k.clone()); k }).collect::<Vec<_>>().into_iter();
        let first = new.as_slice()[0].clone();
        p.walk_mut(&mut |x| x.rename(&new.next().unwrap()));
        let (up, i) = self.root.parent_of(n).ok_or("The whole screen can't be copied.")?; up.kids.insert(i + 1, p); Ok(first)
    }
    /// Draws it earlier (behind) or later (in front) among its neighbours.
    pub fn order(&mut self, n: &str, by: isize) -> Res<()> { let (p, i) = self.root.parent_of(n).ok_or_else(|| format!("{n} can't be moved."))?; let to = (i as isize + by).clamp(0, p.kids.len() as isize - 1) as usize; let x = p.kids.remove(i); p.kids.insert(to, x); Ok(()) }
    pub fn picture(&mut self, file: &str) -> usize { if let Some(i) = self.pics.iter().position(|p| p == file) { return i; } self.pics.push(file.into()); self.pics.len() - 1 }
    /// A new picture on the screen, drawn with its own colours.
    pub fn add_picture(&mut self, into: &str, name: &str, file: &str, w: f32, h: f32) -> Res<String> {
        let (n, t) = (self.free_name(name), self.picture(file)); self.mats.push(Mat::plain(&n, t)); let m = self.mats.len() - 1;
        self.add(into, Pane::picture(&n, w, h, m))?; Ok(n)
    }
    pub fn add_text(&mut self, into: &str, name: &str, text: &str, w: f32, h: f32) -> Res<String> {
        if self.fonts.is_empty() { self.fonts.push("tt_kart_font_rodan_ntlg_pro_b.brfnt".into()); }
        let n = self.free_name(name); let mut m = Mat::plain(&n, 0); m.raw.truncate(64); m.raw[60..64].fill(0); self.mats.push(m); let m = self.mats.len() - 1;
        self.add(into, Pane::text_box(&n, w, h, m, 0, text))?; Ok(n)
    }
}

/// A moment of a movement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key { pub at: f32, pub value: f32, pub slope: f32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Curve { pub index: u8, pub target: u8, pub step: bool, pub keys: Vec<Key> }
impl Curve {
    pub fn value(&self, t: f32) -> f32 {
        let k = &self.keys; let Some(f) = k.first() else { return 0. };
        if t <= f.at { return f.value; }
        let i = k.iter().rposition(|x| x.at <= t).unwrap(); let a = k[i];
        let Some(b) = k.get(i + 1).filter(|_| !self.step) else { return a.value };
        let (d, x) = (b.at - a.at, (t - a.at) / (b.at - a.at).max(1e-6)); let (x2, x3) = (x * x, x * x * x);
        a.value * (2. * x3 - 3. * x2 + 1.) + b.value * (3. * x2 - 2. * x3) + d * (a.slope * (x3 - 2. * x2 + x) + b.slope * (x3 - x2))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Track { pub name: String, pub material: bool, pub sets: Vec<([u8; 4], Vec<Curve>)> }
/// A movement of a screen: which panes and materials change, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Anim { head: Vec<u8>, tag: Vec<([u8; 4], Vec<u8>)>, pub frames: usize, pub repeats: bool, pub pics: Vec<String>, pub tracks: Vec<Track> }
/// What a line of a movement changes, in words.
pub fn target_name(kind: &[u8; 4], t: u8) -> String {
    let t = t as usize; let c = ["red", "green", "blue", "clearness"];
    match kind {
        b"RLPA" => ["Across", "Up", "Depth", "Tip", "Swing", "Turn", "Stretch across", "Stretch up", "Width", "Height"].get(t).map_or("?".into(), |x| (*x).into()),
        b"RLVI" => "Shown".into(),
        b"RLVC" => if t == 16 { "Clearness".into() } else { format!("{} corner {}", ["Top left", "Top right", "Bottom left", "Bottom right"][t / 4 % 4], c[t % 4]) },
        b"RLMC" => if t < 4 { format!("Wash {}", c[t]) } else { format!("Colour {} {}", t / 4, c[t % 4]) },
        b"RLTS" => ["Picture across", "Picture down", "Picture turn", "Picture stretch across", "Picture stretch down"].get(t).map_or("?".into(), |x| (*x).into()),
        b"RLTP" => "Picture".into(),
        _ => format!("{} {t}", String::from_utf8_lossy(kind)),
    }
}
impl Anim {
    pub fn parse(b: &[u8]) -> Res<Self> {
        if !b.starts_with(b"RLAN") { return Err("This isn't a menu movement.".into()); }
        let mut s = Self { head: b.get(..w16(b, 12)).ok_or("The movement is cut short.")?.to_vec(), tag: vec![], frames: 0, repeats: false, pics: vec![], tracks: vec![] };
        for (k, d) in sections(b)? {
            if &k != b"pai1" { s.tag.push((k, d.to_vec())); continue; }
            (s.frames, s.repeats) = (w16(d, 0), d.get(2).is_some_and(|x| *x > 0));
            s.pics = (0..w16(d, 4)).map(|i| word(d, 12 + w32(d, 12 + i * 4), 200)).collect();
            let table = w32(d, 8).wrapping_sub(8);
            for i in 0..w16(d, 6) {
                let at = w32(d, table + i * 4).wrapping_sub(8); if at + 24 > d.len() { return cut(); }
                let mut t = Track { name: word(d, at, 20), material: d[at + 21] == 1, sets: vec![] };
                for k in 0..d[at + 20] as usize {
                    let a = at + w32(d, at + 24 + k * 4); if a + 8 > d.len() { return cut(); }
                    let mut l = vec![];
                    for c in 0..d[a + 4] as usize {
                        let x = a + w32(d, a + 8 + c * 4); if x + 12 > d.len() { return cut(); }
                        let (step, n, keys) = (d[x + 2] == 1, w16(d, x + 4), x + w32(d, x + 8)); if keys + n * if step { 8 } else { 12 } > d.len() { return cut(); }
                        l.push(Curve { index: d[x], target: d[x + 1], step, keys: (0..n).map(|j| if step { let q = keys + j * 8; Key { at: wf(d, q), value: w16(d, q + 4) as f32, slope: 0. } } else { let q = keys + j * 12; Key { at: wf(d, q), value: wf(d, q + 4), slope: wf(d, q + 8) } }).collect() });
                    }
                    t.sets.push((d[a..a + 4].try_into().unwrap(), l));
                }
                s.tracks.push(t);
            }
        }
        Ok(s)
    }
    pub fn write(&self) -> Vec<u8> {
        let b32 = |o: &mut Vec<u8>, v: usize| o.extend((v as u32).to_be_bytes());
        let mut d = (self.frames as u16).to_be_bytes().to_vec(); d.extend([self.repeats as u8, 0]);
        for v in [self.pics.len(), self.tracks.len()] { d.extend((v as u16).to_be_bytes()); }
        let mut files = vec![]; { let mut at = self.pics.len() * 4; for p in &self.pics { b32(&mut files, at); at += p.len() + 1; } for p in &self.pics { files.extend(p.bytes()); files.push(0); } while files.len() % 4 > 0 { files.push(0); } }
        b32(&mut d, 20 + files.len()); d.extend(&files);
        let mut bodies: Vec<Vec<u8>> = vec![];
        for t in &self.tracks {
            let mut o = vec![0; 20]; put_word(&mut o, 0, 20, &t.name); o.extend([t.sets.len() as u8, t.material as u8, 0, 0]);
            let mut sets: Vec<Vec<u8>> = vec![];
            for (k, l) in &t.sets {
                let mut s = k.to_vec(); s.extend([l.len() as u8, 0, 0, 0]);
                let curves: Vec<Vec<u8>> = l.iter().map(|c| { let mut x = vec![c.index, c.target, if c.step { 1 } else { 2 }, 0]; x.extend((c.keys.len() as u16).to_be_bytes()); x.extend([0; 2]); b32(&mut x, 12); for k in &c.keys { x.extend(k.at.to_be_bytes()); if c.step { x.extend((k.value as u16).to_be_bytes()); x.extend([0; 2]); } else { x.extend(k.value.to_be_bytes()); x.extend(k.slope.to_be_bytes()); } } x }).collect();
                let mut at = 8 + l.len() * 4; for c in &curves { b32(&mut s, at); at += c.len(); } for c in curves { s.extend(c); } sets.push(s);
            }
            let mut at = 24 + sets.len() * 4; for s in &sets { b32(&mut o, at); at += s.len(); } for s in sets { o.extend(s); } bodies.push(o);
        }
        let mut at = 20 + files.len() + bodies.len() * 4; for b in &bodies { b32(&mut d, at); at += b.len(); } for b in bodies { d.extend(b); }
        let mut o = self.head.clone(); for (k, t) in &self.tag { section(&mut o, k, t); } section(&mut o, b"pai1", &d);
        let n = o.len() as u32; o[8..12].copy_from_slice(&n.to_be_bytes()); o
    }
    /// The screen as it looks at a moment of the movement.
    pub fn pose(&self, l: &mut Layout, t: f32) {
        let t = if self.repeats && self.frames > 0 { t % self.frames as f32 } else { t.min(self.frames as f32) };
        for tr in &self.tracks {
            if tr.material {
                let swap: Vec<usize> = self.pics.iter().map(|p| l.picture(p)).collect();
                let Some(m) = l.mats.iter_mut().find(|m| m.name() == tr.name) else { continue };
                for (k, cs) in &tr.sets { for c in cs { let v = c.value(t); match k {
                    b"RLMC" => { let i = c.target as usize; let u = v.round().clamp(0., 255.) as u8; match i { 0..4 => m.set_wash(i, u), 4..16 => { let mut x = m.colour(i / 4 - 1); x[i % 4] = v.round() as i16; m.set_colour(i / 4 - 1, x); } 16..32 => { let mut x = m.fixed(i / 4 - 4); x[i % 4] = u; m.set_fixed(i / 4 - 4, x); } _ => {} } }
                    b"RLTS" => m.set_shift(c.index as usize, c.target as usize, v),
                    b"RLTP" => if let Some(p) = swap.get(v as usize) { m.set_picture(c.index as usize, *p); },
                    _ => {}
                } } }
            } else if let Some(p) = l.root.find_mut(&tr.name) {
                for (k, cs) in &tr.sets { for c in cs { let v = c.value(t); let i = c.target as usize; match k {
                    b"RLPA" => if i < 10 { p.put(i, v); },
                    b"RLVI" => p.show(v > 0.5),
                    b"RLVC" => { let u = v.round().clamp(0., 255.) as u8; if i == 16 { p.set_alpha(u); } else if &p.kind == b"txt1" { let mut x = p.ink(i / 8 % 2); x[i % 4] = u; p.set_ink(i / 8 % 2, x); } else if let Some(mut x) = p.corners().map(|x| x[i / 4 % 4]) { x[i % 4] = u; p.set_corner(i / 4 % 4, x); } }
                    _ => {}
                } } }
            }
        }
    }
}

/// One copy of a control on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant { pub name: String, pub delay: f32, pub place: [[f32; 5]; 2], pub words: (usize, usize), pub pics: (usize, usize) }
#[derive(Clone, Debug, PartialEq)]
pub struct Moves { pub name: String, pub group: String, pub list: Vec<(String, String, f32)> }
/// A button, list or other working part: its layout, where its copies stand, their words and movements.
#[derive(Clone, Debug, PartialEq)]
pub struct Control { raw: Vec<u8>, pub layout: String, pub texts: String, pub moves: Vec<Moves>, pub variants: Vec<Variant>, pub words: Vec<(String, u32)>, pub pics: Vec<(String, String)> }
impl Control {
    pub fn parse(b: &[u8]) -> Res<Self> {
        if !b.starts_with(b"bctr") || b.len() < 32 { return Err("This isn't a menu control.".into()); }
        let (an, va, st) = (w16(b, 12), w16(b, 14), w16(b, 16)); let s = |o: usize| word(b, st + o, 200);
        if st > b.len() || va + 12 > b.len() || an + 8 > b.len() { return cut(); }
        let (g, a) = (an + w16(b, an), an + w16(b, an + 4));
        let moves = (0..w16(b, an + 2)).map(|i| { let g = g + i * 8; Moves { name: s(w16(b, g)), group: s(w16(b, g + 2)), list: (0..w16(b, g + 6)).map(|k| { let x = a + (w16(b, g + 4) + k) * 12; (s(w16(b, x)), s(w16(b, x + 2)), wf(b, x + 8)) }).collect() } }).collect();
        let v = va + w16(b, va);
        let variants = (0..w16(b, va + 2)).map(|i| { let x = v + i * 60; Variant { name: s(w16(b, x)), delay: wf(b, x + 8), place: [0, 1].map(|k| [0, 1, 2, 3, 4].map(|n| wf(b, x + 12 + k * 20 + n * 4))), words: (w16(b, x + 52), w16(b, x + 54)), pics: (w16(b, x + 56), w16(b, x + 58)) } }).collect();
        let (m, q) = (va + w16(b, va + 4), va + w16(b, va + 8));
        Ok(Self { layout: s(w16(b, 6)), texts: s(w16(b, 8)), moves, variants, words: (0..w16(b, va + 6)).map(|i| (s(w16(b, m + i * 8)), w32(b, m + i * 8 + 4) as u32)).collect(), pics: (0..w16(b, va + 10)).map(|i| (s(w16(b, q + i * 4)), s(w16(b, q + i * 4 + 2)))).collect(), raw: b.to_vec() })
    }
    /// The file with changed places, delays and words. Names stay, since the game asks for them.
    pub fn write(&self) -> Vec<u8> {
        let mut b = self.raw.clone(); let va = w16(&b, 14); let (v, m) = (va + w16(&b, va), va + w16(&b, va + 4));
        for (i, x) in self.variants.iter().enumerate() { let at = v + i * 60; pf(&mut b, at + 8, x.delay); for k in 0..2 { for n in 0..5 { pf(&mut b, at + 12 + k * 20 + n * 4, x.place[k][n]); } } }
        for (i, x) in self.words.iter().enumerate() { b[m + i * 8 + 4..m + i * 8 + 8].copy_from_slice(&x.1.to_be_bytes()); }
        let an = w16(&b, 12); let a = an + w16(&b, an + 4); let mut k = 0; for g in &self.moves { for x in &g.list { pf(&mut b, a + k * 12 + 8, x.2); k += 1; } }
        b
    }
}

/// Everything the drawing needs from outside the layout.
#[derive(Clone, Default)]
pub struct Shelf { pub pics: HashMap<String, Arc<Image>>, pub fonts: HashMap<String, Arc<Font>> }
/// Where a drawn pane ended up, in picture points: top left, top right, bottom left, bottom right.
#[derive(Clone, Debug)]
pub struct Spot { pub name: String, pub kind: [u8; 4], pub at: [Vec2; 4], pub shown: bool }
pub struct Canvas { pub image: Image, pub zoom: f32 }
struct Look<'a> { reg: [[f32; 4]; 3], fixed: [[f32; 4]; 4], tex: Vec<(Option<&'a Image>, u8, u8)>, gens: Vec<(usize, [f32; 6])>, chan: [u8; 4], col: [f32; 4], swap: [u8; 4], stages: Vec<[u8; 16]>, test: [u8; 4], blend: [u8; 4] }
impl<'a> Look<'a> {
    fn of(m: &Mat, l: &Layout, s: &'a Shelf) -> Self {
        let p = m.parts(); let b = &m.raw; let q = |a: usize| -> [u8; 4] { b[a..a + 4].try_into().unwrap() }; let f = |c: [u8; 4]| c.map(|v| v as f32 / 255.);
        let srt = |i: usize| -> [f32; 6] { if i >= p.nsrt { return [1., 0., 0., 0., 1., 0.]; } let [x, y, r, sx, sy] = m.shift(i); let (s, c) = r.to_radians().sin_cos(); let (a, bb, d, e) = (c * sx, -s * sy, s * sx, c * sy); [a, bb, x + 0.5 - (a + bb) / 2., d, e, y + 0.5 - (d + e) / 2.] };
        Self {
            reg: [0, 1, 2].map(|i| m.colour(i).map(|v| v as f32 / 255.)), fixed: [0, 1, 2, 3].map(|i| f(m.fixed(i))),
            tex: (0..p.ntex).map(|i| { let a = p.tex + i * 4; (l.pics.get(w16(b, a)).and_then(|n| s.pics.get(n)).map(|x| &**x), b[a + 2] & 3, b[a + 3] & 3) }).collect(),
            gens: (0..p.ngen).map(|i| { let g = q(p.gen_ + i * 4); ((g[1] as usize).saturating_sub(4).min(7), if g[2] >= 60 { srt(99) } else { srt((g[2] as usize).saturating_sub(30) / 3) }) }).collect(),
            chan: p.chan.map_or([1, 1, 0, 0], q), col: p.col.map_or([1.; 4], |a| f(q(a))), swap: p.swap.map_or([0xE4; 4], q),
            stages: (0..p.nstage).map(|i| b[p.stage + i * 16..p.stage + i * 16 + 16].try_into().unwrap()).collect(), test: p.test.map_or([0x77, 0, 0, 0], q), blend: p.blend.map_or([1, 4, 5, 0], q),
        }
    }
    fn texel(&self, i: usize, uv: Vec2) -> [f32; 4] {
        let Some((t, wu, wv)) = self.tex.get(i) else { return [1.; 4] };
        // a picture that is chosen by the game while it runs shows as a soft grey
        let Some(t) = t else { return [0.6, 0.62, 0.68, 0.5] };
        let (w, h) = (t.w as i32, t.h as i32); let (x, y) = (uv.x * w as f32 - 0.5, uv.y * h as f32 - 0.5); let (x0, y0) = (x.floor(), y.floor()); let (fx, fy) = (x - x0, y - y0);
        let wrap = |v: i32, n: i32, k: u8| match k { 1 => v.rem_euclid(n), 2 => { let r = v.rem_euclid(n * 2); if r >= n { n * 2 - 1 - r } else { r } } _ => v.clamp(0, n - 1) };
        let mut o = [0f32; 4];
        for (dx, dy, k) in [(0, 0, (1. - fx) * (1. - fy)), (1, 0, fx * (1. - fy)), (0, 1, (1. - fx) * fy), (1, 1, fx * fy)] { if k <= 0. { continue; }
            let a = (wrap(y0 as i32 + dy, h, *wv) * w + wrap(x0 as i32 + dx, w, *wu)) as usize * 4; for n in 0..4 { o[n] += t.rgba[a + n] as f32 / 255. * k; } }
        o
    }
    /// The colour of one point, or none if the material's test throws it away.
    fn point(&self, v: [f32; 4], uvs: &[Vec2; 8]) -> Option<[f32; 4]> {
        let pick = |i: usize| if self.chan[i] == 1 { [v[0], v[1], v[2], v[3]] } else { [self.col[0], self.col[1], self.col[2], self.col[3]] };
        let (c, a) = (pick(0), pick(1)); let ras = [c[0], c[1], c[2], a[3]];
        let uv = |g: usize| self.gens.get(g).map_or(uvs[0], |(s, m)| { let p = uvs[*s]; vec2(m[0] * p.x + m[1] * p.y + m[2], m[3] * p.x + m[4] * p.y + m[5]) });
        let out = if self.stages.is_empty() {
            let (r0, r1) = (self.reg[0], self.reg[1]);
            let mut t = if self.tex.is_empty() { [1.; 4] } else { self.texel(0, uv(0)) };
            for i in 1..self.tex.len() { let x = self.texel(i, uv(i)); for n in 0..4 { t[n] *= x[n]; } }
            let mut o = [0.; 4]; for n in 0..4 { o[n] = (r0[n] + (r1[n] - r0[n]) * t[n]).clamp(0., 1.) * ras[n]; } o
        } else {
            let mut r = [[0.; 4], self.reg[0], self.reg[1], self.reg[2]];
            let swap = |t: usize, c: [f32; 4]| { let s = self.swap[t & 3]; [0, 1, 2, 3].map(|i| c[(s >> (i * 2) & 3) as usize]) };
            for s in &self.stages {
                let mode = s[3]; let map = s[2] as usize | (mode as usize & 1) << 8;
                let tx = if map < 8 { swap((mode >> 3 & 3) as usize, self.texel(map, uv(s[0] as usize))) } else { [1.; 4] };
                let ra = match s[1] { 4 | 0 | 2 => swap((mode >> 1 & 3) as usize, ras), 6 | 255 => [0.; 4], _ => swap((mode >> 1 & 3) as usize, ras) };
                let k = |sel: u8, n: usize| -> f32 { match sel { 0..=7 => (8 - sel) as f32 / 8., 12..=15 => self.fixed[(sel - 12) as usize][n], 16..=31 => self.fixed[(sel & 3) as usize][((sel - 16) >> 2) as usize], _ => 1. } };
                let mix = |a: f32, b: f32, c: f32, d: f32, op: u8| { let bias = [0., 0.5, -0.5, 0.][(op >> 4 & 3) as usize]; let sc = [1., 2., 4., 0.5][(op >> 6) as usize]; let l = a + (b - a) * c; if op & 15 == 1 { (d - l + bias) * sc } else { (d + l + bias) * sc } };
                let (ci, ai) = (&s[4..8], &s[8..12]);
                let cv = |x: u8, n: usize| match x { 0 | 2 | 4 | 6 => r[[0, 1, 2, 3][x as usize / 2]][n], 1 | 3 | 5 | 7 => r[x as usize / 2][3], 8 => tx[n], 9 => tx[3], 10 => ra[n], 11 => ra[3], 12 => 1., 13 => 0.5, 14 => k(ci[3] >> 3, n), _ => 0. };
                let av = |x: u8| match x { 0..=3 => r[x as usize][3], 4 => tx[3], 5 => ra[3], 6 => k(ai[3] >> 3, 3), _ => 0. };
                let unit = |v: f32| v.clamp(0., 1.);
                let mut o = [0.; 4];
                let compare = |op: u8, a: f32, b: f32, c: f32, d: f32| { let on = if op & 1 > 0 { a == b } else { a > b }; d + if on { c } else { 0. } };
                for n in 0..3 { let (a, b, c, d) = (cv(ci[0] & 15, n), cv(ci[0] >> 4, n), cv(ci[1] & 15, n), cv(ci[1] >> 4, n)); o[n] = if ci[2] & 15 >= 8 { compare(ci[2], unit(a), unit(b), unit(c), d) } else { mix(unit(a), unit(b), unit(c), d, ci[2]) }; }
                let (a, b, c, d) = (av(ai[0] & 15), av(ai[0] >> 4), av(ai[1] & 15), av(ai[1] >> 4)); o[3] = if ai[2] & 15 >= 8 { compare(ai[2], unit(a), unit(b), unit(c), d) } else { mix(unit(a), unit(b), unit(c), d, ai[2]) };
                let lim = |v: f32, cl: u8| if cl & 1 > 0 { v.clamp(0., 1.) } else { v.clamp(-4., 4.) };
                for n in 0..3 { r[(ci[3] >> 1 & 3) as usize][n] = lim(o[n], ci[3]); } r[(ai[3] >> 1 & 3) as usize][3] = lim(o[3], ai[3]);
            }
            r[0].map(|v| v.clamp(0., 1.))
        };
        let a = (out[3] * 255.).round() as i32; let t = |c: u8, r: u8| { let r = r as i32; match c { 0 => false, 1 => a < r, 2 => a == r, 3 => a <= r, 4 => a > r, 5 => a != r, 6 => a >= r, _ => true } };
        let (x, y) = (t(self.test[0] & 15, self.test[2]), t(self.test[0] >> 4, self.test[3]));
        (match self.test[1] { 1 => x || y, 2 => x != y, 3 => x == y, _ => x && y }).then_some(out)
    }
    fn blend(&self, src: [f32; 4], dst: &mut [f32; 4]) {
        let f = |k: u8, n: usize, d: &[f32; 4], is_src: bool| match k { 0 => 0., 1 => 1., 2 => if is_src { d[n] } else { src[n] }, 3 => 1. - if is_src { d[n] } else { src[n] }, 4 => src[3], 5 => 1. - src[3], 6 => d[3], _ => 1. - d[3] };
        let d = *dst; if self.blend[0] == 0 { *dst = [src[0], src[1], src[2], 1.]; return; }
        for n in 0..3 { let (s, t) = (src[n] * f(self.blend[1], n, &d, true), d[n] * f(self.blend[2], n, &d, false)); dst[n] = if self.blend[0] == 3 { t - s } else { s + t }.clamp(0., 1.); }
        dst[3] = (d[3] + src[3] * (1. - d[3])).clamp(0., 1.);
    }
}
struct Quad { at: [Vec2; 4], col: [[f32; 4]; 4], uv: Vec<[Vec2; 4]> }
impl Canvas {
    /// `size` in the game's own units, `zoom` picture points for each.
    pub fn new(size: Vec2, zoom: f32, back: [u8; 4]) -> Self { Self { image: Image::plain((size.x * zoom).round() as u32, (size.y * zoom).round() as u32, back), zoom } }
    fn quad(&mut self, k: &Look, q: &Quad) {
        let (w, h) = (self.image.w as usize, self.image.h as usize);
        let lo = q.at.iter().fold(Vec2::INFINITY, |a, p| a.min(*p)).max(Vec2::ZERO); let hi = q.at.iter().fold(Vec2::NEG_INFINITY, |a, p| a.max(*p)).min(vec2(w as f32, h as f32));
        if hi.x <= lo.x || hi.y <= lo.y { return; }
        let (ex, ey) = (q.at[1] - q.at[0], q.at[2] - q.at[0]); let det = ex.perp_dot(ey); if det.abs() < 1e-4 { return; }
        let (y0, y1, x0, x1) = (lo.y.floor() as usize, (hi.y.ceil() as usize).min(h), lo.x.floor() as usize, (hi.x.ceil() as usize).min(w));
        let row = |(y, line): (usize, &mut [u8])| for x in x0..x1 {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - q.at[0]; let (s, t) = (p.perp_dot(ey) / det, ex.perp_dot(p) / det);
            if !(0. ..1.).contains(&s) || !(0. ..1.).contains(&t) { continue; }
            let m = [(1. - s) * (1. - t), s * (1. - t), (1. - s) * t, s * t];
            let c = [0, 1, 2, 3].map(|n| (0..4).map(|i| q.col[i][n] * m[i]).sum::<f32>()); if c[3] <= 0. { continue; }
            let mut uv = [vec2(s, t); 8]; for (i, u) in q.uv.iter().take(8).enumerate() { uv[i] = (0..4).map(|k| u[k] * m[k]).sum(); }
            let Some(src) = k.point(c, &uv) else { continue };
            let d = &mut line[x * 4..x * 4 + 4]; let mut o = [d[0], d[1], d[2], d[3]].map(|v| v as f32 / 255.); k.blend(src, &mut o); for n in 0..4 { d[n] = (o[n] * 255. + 0.5) as u8; }
        };
        let rows = &mut self.image.rgba[y0 * w * 4..y1 * w * 4];
        if (y1 - y0) * (x1 - x0) > 6000 { rows.par_chunks_mut(w * 4).enumerate().for_each(|(i, l)| row((y0 + i, l))); } else { rows.chunks_mut(w * 4).enumerate().for_each(|(i, l)| row((y0 + i, l))); }
    }
    /// Draws a layout with its middle at `base`. `words` may replace the text of a pane, `pics` the picture of one.
    pub fn draw(&mut self, l: &Layout, shelf: &Shelf, base: Mat4, clear: f32, words: &dyn Fn(&str) -> Option<String>) -> Vec<Spot> {
        let mid = vec2(self.image.w as f32, self.image.h as f32) / 2.; let z = self.zoom;
        let base = Mat4::from_translation(mid.extend(0.)) * Mat4::from_scale(vec3(z, -z, 1.)) * base;
        let looks: Vec<Look> = l.mats.iter().map(|m| Look::of(m, l, shelf)).collect();
        let mut spots = vec![]; self.pane(l, shelf, &looks, &l.root, base, clear, true, words, &mut spots); spots
    }
    #[allow(clippy::too_many_arguments)]
    fn pane(&mut self, l: &Layout, shelf: &Shelf, looks: &[Look], p: &Pane, up: Mat4, clear: f32, on: bool, words: &dyn Fn(&str) -> Option<String>, spots: &mut Vec<Spot>) {
        let m = up * p.matrix(); let (s, a) = (p.size(), p.anchor()); let on = on && p.shown();
        let tl = vec2(-s.x * a.0 as f32 / 2., s.y * a.1 as f32 / 2.);
        let place = |v: Vec2| { let q = m.transform_point3(Vec3::new(v.x, v.y, 0.)); vec2(q.x, q.y) };
        let at = [tl, tl + vec2(s.x, 0.), tl - vec2(0., s.y), tl + vec2(s.x, -s.y)].map(place);
        spots.push(Spot { name: p.name(), kind: p.kind, at, shown: on });
        let mine = clear * p.alpha() as f32 / 255.; let f = |c: [u8; 4]| { let mut c = c.map(|v| v as f32 / 255.); c[3] *= mine; c };
        if on && mine > 0. { match &p.kind {
            b"pic1" => if let (Some(k), Some(c)) = (p.material().and_then(|m| looks.get(m)), p.corners()) { self.quad(k, &Quad { at, col: c.map(f), uv: p.uvs() }); },
            b"wnd1" => {
                let i: Vec<f32> = (0..4).map(|k| wf(&p.raw, 68 + k * 4)).collect(); let n = p.raw[84] as usize; let table = w32(&p.raw, 92).wrapping_sub(8);
                let frames: Vec<(usize, u8)> = (0..n).filter_map(|k| { let a = w32(&p.raw, table + k * 4).checked_sub(8)?; Some((w16(&p.raw, a), *p.raw.get(a + 2)?)) }).collect();
                let part = |k: usize| frames.get(k).and_then(|x| looks.get(x.0)).and_then(|x| x.tex.first()?.0).map_or(Vec2::ZERO, |t| vec2(t.w as f32, t.h as f32));
                let (lt, rb) = (part(0), if n >= 4 { part(3) } else { part(0) });
                if let (Some(k), Some(c)) = (p.material().and_then(|m| looks.get(m)), p.corners()) {
                    let (a, b) = (tl + vec2(lt.x - i[0], -lt.y + i[2]), tl + vec2(s.x - rb.x + i[1], -s.y + rb.y - i[3]));
                    self.quad(k, &Quad { at: [a, vec2(b.x, a.y), vec2(a.x, b.y), b].map(place), col: c.map(f), uv: p.uvs() });
                }
                let white = [f([255; 4]); 4];
                // each corner picture also runs along one side
                for c in 0..4usize {
                    let Some((mat, flip)) = (if n >= 4 { frames.get(c) } else { frames.first() }) else { break }; let Some(k) = looks.get(*mat) else { continue }; let t = part(if n >= 4 { c } else { 0 }); if t.x <= 0. { continue; }
                    let (a, b) = match c { 0 => (vec2(0., 0.), vec2(s.x - lt.x, t.y)), 1 => (vec2(s.x - t.x, 0.), vec2(s.x, s.y - t.y)), 2 => (vec2(0., lt.y), vec2(t.x, s.y)), _ => (vec2(lt.x, s.y - t.y), vec2(s.x, s.y)) };
                    let _ = flip; let uv = |v: Vec2| { let x = if c == 1 || c == 3 { s.x - v.x } else { v.x }; let y = if c >= 2 { s.y - v.y } else { v.y }; vec2(x, y) / t };
                    let q = [a, vec2(b.x, a.y), vec2(a.x, b.y), b]; let uv = if n >= 4 { q.map(|v| { let o = match c { 0 => Vec2::ZERO, 1 => vec2(s.x - t.x, 0.), 2 => vec2(0., s.y - t.y), _ => s - t }; (v - o) / t }) } else { q.map(uv) };
                    self.quad(k, &Quad { at: q.map(|v| place(tl + vec2(v.x, -v.y))), col: white, uv: vec![uv] });
                }
            }
            b"txt1" => {
                let text = words(&p.name()).or_else(|| p.text()).unwrap_or_default(); let Some(font) = l.fonts.get(p.font()).and_then(|n| shelf.fonts.get(n)) else { return self.kids(l, shelf, looks, p, m, clear, mine, on, words, spots) };
                let size = |f: &Font| vec2(p.letter(0) / f.size.0.max(1) as f32, p.letter(1) / f.size.1.max(1) as f32); let k = size(font); let spare = shelf.fonts.get("kart_kanji_font.brfnt"); let pick = |c: char| -> Option<(&crate::font::Glyph, Vec2)> { if font.has(c) { return Some((font.glyph(c)?, k)); } if let Some(s) = spare.filter(|s| s.has(c)) { return Some((s.glyph(c)?, size(s))); } Some((font.glyph(c)?, k)) }; let (gap, line) = (p.letter(2), font.line as f32 * k.y + p.letter(3));
                let rows: Vec<Vec<char>> = text.split('\n').map(|r| r.chars().collect()).collect();
                let wide = |r: &[char]| r.iter().map(|c| pick(*c).map_or(0., |(g, k)| g.step as f32 * k.x + gap)).sum::<f32>() - if r.is_empty() { 0. } else { gap };
                let (whole, tall) = (rows.iter().map(|r| wide(r)).fold(0., f32::max), line * rows.len() as f32 - p.letter(3)); let (pos, al) = p.words_at(); let (px, py) = (pos % 3, pos / 3);
                let x0 = (s.x - whole) * px as f32 / 2.; let mut y = (s.y - tall) * py as f32 / 2.; let inks = [f(p.ink(0)), f(p.ink(1))];
                let mat = p.material().and_then(|m| l.mats.get(m)); let (r0, r1) = mat.map_or(([0.; 4], [1.; 4]), |m| (m.colour(0).map(|v| v as f32 / 255.), m.colour(1).map(|v| v as f32 / 255.)));
                for r in &rows {
                    let j = match al { 1 => 0., 2 => 0.5, 3 => 1., _ => px as f32 / 2. }; let mut x = x0 + (whole - wide(r)) * j;
                    for c in r { let Some((g, k)) = pick(*c) else { continue };
                        let look = Look { reg: [r0, r1, r1], fixed: [[1.; 4]; 4], tex: vec![(Some(&g.image), 0, 0)], gens: vec![], chan: [1, 1, 0, 0], col: [1.; 4], swap: [0xE4; 4], stages: vec![], test: [0x77, 0, 0, 0], blend: [1, 4, 5, 0] };
                        let (a, w, h) = (vec2(x + g.left as f32 * k.x, y), g.image.w as f32 * k.x, g.image.h as f32 * k.y);
                        self.quad(&look, &Quad { at: [a, a + vec2(w, 0.), a + vec2(0., h), a + vec2(w, h)].map(|v| place(tl + vec2(v.x, -v.y))), col: [inks[0], inks[0], inks[1], inks[1]], uv: vec![] });
                        x += g.step as f32 * k.x + gap;
                    }
                    y += line;
                }
            }
            _ => {}
        } }
        self.kids(l, shelf, looks, p, m, clear, mine, on, words, spots);
    }
    #[allow(clippy::too_many_arguments)]
    fn kids(&mut self, l: &Layout, shelf: &Shelf, looks: &[Look], p: &Pane, m: Mat4, clear: f32, mine: f32, on: bool, words: &dyn Fn(&str) -> Option<String>, spots: &mut Vec<Spot>) {
        let down = if p.passes() { mine } else { clear };
        for k in &p.kids { self.pane(l, shelf, looks, k, m, down, on, words, spots); }
    }
}
