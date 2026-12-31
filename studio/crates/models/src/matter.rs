//! Every setting of a model's material: how it's drawn, lit, blended and mixed from its pictures. Reads them from the file and writes them back in place.
use serde::{Deserialize, Serialize};

use crate::brres::Brres;
use crate::mdl::{MODELS, MatBlock, Mdl};

type Res<T> = Result<T, String>;
/// One step of mixing: a and b faded by c, with d added.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix { pub a: u8, pub b: u8, pub c: u8, pub d: u8, /** 0 nothing, 1 half more, 2 half less, 3 compares instead of mixing */ pub bias: u8, pub minus: bool, pub clamp: bool, /** 0 as it is, 1 twice, 2 four times, 3 half */ pub scale: u8, /** Where it goes: 0 the result, 1 to 3 a store */ pub to: u8 }
impl Default for Mix { fn default() -> Self { Self { a: 15, b: 8, c: 10, d: 15, bias: 0, minus: false, clamp: true, scale: 0, to: 0 } } }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage { pub colour: Mix, pub alpha: Mix, /** Which picture, -1 for none. */ pub picture: i8, /** Which coordinates it lies on. */ pub coord: u8, /** 0 and 1 the point colours after lighting, 7 none */ pub shade: u8, /** Which fixed colour and see-through the word "constant" means. */ pub constant: u8, pub constant_a: u8 }
impl Default for Stage { fn default() -> Self { Self { colour: Mix::default(), alpha: Mix { a: 7, b: 4, c: 5, d: 7, ..Default::default() }, picture: 0, coord: 0, shade: 0, constant: 0, constant_a: 0 } } }
impl Stage { /** The colours of the points take part. */ pub fn colour_uses_shade(&self) -> bool { self.shade < 2 && [self.colour.a, self.colour.b, self.colour.c, self.colour.d].iter().any(|x| matches!(x, 10 | 11)) } }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet { pub picture: String, pub palette: String, /** 0 stretch, 1 repeat, 2 mirror */ pub wrap: [u32; 2], pub near: u32, pub far: u32, pub sharp: f32, pub size: [f32; 2], pub turn: f32, pub by: [f32; 2], /** 0 to 7 the model's own coordinates, 8 like a mirror */ pub from: u8 }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Matter {
    pub name: String, /** Drawn after everything solid, from far to near. */ pub late: bool, /** 0 both sides, 1 back, 2 front, 3 nothing */ pub sides: u32,
    /** Two comparisons of the see-through value: kind and number. */ pub test: [(u8, u8); 2], /** 0 both must hold, 1 one is enough, 2 exactly one, 3 none or both */ pub join: u8, pub early: bool,
    pub depth: bool, pub depth_kind: u8, pub depth_write: bool,
    /** 0 replaces, 1 blends, 2 subtracts */ pub blend: u8, pub source: u8, pub target: u8,
    /** -1 for none */ pub lights: i8, pub fog: i8, pub lit: [bool; 2], pub points: [bool; 2], pub own: [[u8; 4]; 2], pub around: [[u8; 4]; 2],
    /** Stores 1 to 3 at the start. */ pub stores: [[i16; 4]; 3], pub constants: [[u8; 4]; 4], pub sheets: Vec<Sheet>, pub stages: Vec<Stage>,
}
pub const COMPARE: [&str; 8] = ["never", "less than", "equal to", "at most", "more than", "not equal to", "at least", "always"];
pub const FACTORS: [&str; 8] = ["nothing", "all", "the other colour", "the other colour, reversed", "its see-through", "its see-through, reversed", "what's there: see-through", "what's there: see-through, reversed"];
pub const COLOURS: [&str; 16] = ["result", "result's alpha", "store 1", "store 1's alpha", "store 2", "store 2's alpha", "store 3", "store 3's alpha", "picture", "picture's alpha", "shade", "shade's alpha", "one", "half", "constant", "zero"];
pub const ALPHAS: [&str; 8] = ["result", "store 1", "store 2", "store 3", "picture", "shade", "constant", "zero"];
pub const CONSTANTS: [&str; 32] = ["1", "7/8", "3/4", "5/8", "1/2", "3/8", "1/4", "1/8", "-", "-", "-", "-", "colour 1", "colour 2", "colour 3", "colour 4", "red of 1", "red of 2", "red of 3", "red of 4", "green of 1", "green of 2", "green of 3", "green of 4", "blue of 1", "blue of 2", "blue of 3", "blue of 4", "alpha of 1", "alpha of 2", "alpha of 3", "alpha of 4"];
/// Ready-made ways to mix: name, explanation, pictures needed.
pub const MIXES: [(&str, &str, usize); 9] = [("Shaded", "The picture, darkened by the colours of the points. What most of the game uses", 1), ("Picture only", "Always fully bright, as for screens and signs", 1), ("Shade only", "No picture, only the colours of the points", 0), ("Glowing", "The shaded picture twice as bright", 1), ("Tinted", "The shaded picture times constant colour 1", 1), ("Second picture on top", "The second picture lies over the first, where it isn't see-through", 2), ("Two pictures multiplied", "The second one darkens the first, as for soft shadows", 2), ("Two pictures added", "The second one brightens the first, as for shine and reflections", 2), ("Fade by point colour", "From the first picture to the second by the see-through value of the points, as for grass that turns to sand", 2)];

fn dl(b: &MatBlock) -> usize { u32::from_be_bytes(b.block.data[0x3C..0x40].try_into().unwrap()) as usize }
/// Goes through the graphics commands: which register, and where its value stands. Registers of the colours come twice, first the stores, then the constants.
fn commands(d: &[u8]) -> Vec<(u8, usize)> { let mut i = 0; let mut o = vec![]; while i < d.len() { match d[i] { 0x61 if i + 5 <= d.len() => { o.push((d[i + 1], i + 1)); i += 5; } 0x10 if i + 5 <= d.len() => i += 5 + (u16::from_be_bytes([d[i + 1], d[i + 2]]) as usize + 1) * 4, 0x08 => i += 6, _ => i += 1 } } o }
fn word(d: &[u8], at: usize) -> u32 { u32::from_be_bytes(d[at..at + 4].try_into().unwrap()) }
fn put(d: &mut [u8], at: usize, v: u32) { d[at..at + 4].copy_from_slice(&v.to_be_bytes()); }
fn sign(v: u32) -> i16 { ((v & 0x7FF) as i16) << 5 >> 5 }
fn mix_of(v: u32, alpha: bool) -> Mix { let f = |s: u32| if alpha { (v >> s & 7) as u8 } else { (v >> s & 15) as u8 }; let [d, c, b, a] = if alpha { [f(4), f(7), f(10), f(13)] } else { [f(0), f(4), f(8), f(12)] }; Mix { a, b, c, d, bias: (v >> 16 & 3) as u8, minus: v >> 18 & 1 == 1, clamp: v >> 19 & 1 == 1, scale: (v >> 20 & 3) as u8, to: (v >> 22 & 3) as u8 } }
fn mix_to(m: &Mix, alpha: bool, low: u32) -> u32 { let (a, b, c, d) = (m.a as u32, m.b as u32, m.c as u32, m.d as u32); (if alpha { low & 15 | (d & 7) << 4 | (c & 7) << 7 | (b & 7) << 10 | (a & 7) << 13 } else { d & 15 | (c & 15) << 4 | (b & 15) << 8 | (a & 15) << 12 }) | (m.bias as u32 & 3) << 16 | (m.minus as u32) << 18 | (m.clamp as u32) << 19 | (m.scale as u32 & 3) << 20 | (m.to as u32 & 3) << 22 }
/// The registers a shader sets, masks respected.
fn registers(s: &[u8]) -> [u32; 256] { let mut r = [0u32; 256]; let mut mask = 0xFF_FFFF; for (id, at) in commands(&s[0x20..]) { let v = word(s, 0x20 + at) & 0xFF_FFFF; if id == 0xFE { mask = v; continue; } r[id as usize] = r[id as usize] & !mask | v & mask; mask = 0xFF_FFFF; } r }
fn stages_of(s: &[u8]) -> Vec<Stage> {
    let r = registers(s); (0..(s[0xC] as usize).min(16)).map(|i| { let (o, k) = (r[0x28 + i / 2] >> (i % 2 * 12), r[0xF6 + i / 2]); let (kc, ka) = if i % 2 == 0 { (k >> 4 & 31, k >> 9 & 31) } else { (k >> 14 & 31, k >> 19 & 31) }; Stage { colour: mix_of(r[0xC0 + i * 2], false), alpha: mix_of(r[0xC1 + i * 2], true), picture: if o >> 6 & 1 == 1 { (o & 7) as i8 } else { -1 }, coord: if o >> 6 & 1 == 1 { (o >> 3 & 7) as u8 } else { 0 }, shade: (o >> 7 & 7) as u8, constant: kc as u8, constant_a: ka as u8 } }).collect()
}
fn shader_of(old: &[u8], stages: &[Stage]) -> Vec<u8> {
    let was = registers(old); let n = stages.len().clamp(1, 16); let mut o = old.to_vec(); o.resize(0x200, 0); o[0xC] = n as u8; for i in 0..8 { o[0x10 + i] = stages.iter().find(|s| s.picture == i as i8).map_or(0xFF, |s| s.coord); } o[0x80..0x200].fill(0);
    for p in 0..n.div_ceil(2) {
        let (a, b) = (&stages[p * 2], stages.get(p * 2 + 1)); let order = |s: &Stage| (s.picture.max(0) as u32 & 7) * (s.picture >= 0) as u32 | if s.picture >= 0 { (s.coord as u32 & 7) << 3 | 1 << 6 } else { 7 | 7 << 3 } | (s.shade as u32 & 7) << 7; let none = Stage { picture: -1, shade: 7, ..Default::default() }; let z = b.unwrap_or(&none);
        let k = (a.constant as u32 & 31) << 4 | (a.constant_a as u32 & 31) << 9 | (z.constant as u32 & 31) << 14 | (z.constant_a as u32 & 31) << 19; let ind = |i: usize| was[0x10 + i]; let i = p * 2; let low = |i: usize| was[0xC1 + i * 2] & 15;
        let mut l: Vec<Option<u32>> = vec![Some(0xFEFF_FFF0), Some((0xF6 + p as u32) << 24 | k), Some((0x28 + p as u32) << 24 | order(a) | order(z) << 12), Some((0xC0 + i as u32 * 2) << 24 | mix_to(&a.colour, false, 0)), b.map(|b| (0xC2 + i as u32 * 2) << 24 | mix_to(&b.colour, false, 0)), Some((0xC1 + i as u32 * 2) << 24 | mix_to(&a.alpha, true, low(i))), b.map(|b| (0xC3 + i as u32 * 2) << 24 | mix_to(&b.alpha, true, low(i + 1))), Some((0x10 + i as u32) << 24 | ind(i)), b.map(|_| (0x11 + i as u32) << 24 | ind(i + 1))];
        let at = 0x80 + p * 0x30; for (j, v) in l.drain(..).enumerate() { if let Some(v) = v { o[at + j * 5] = 0x61; put(&mut o, at + j * 5 + 1, v); } }
    }
    o
}
fn matter(m: &MatBlock, shader: &[u8]) -> Matter {
    let d = &m.block.data; let q = &d[dl(m)..]; let mut x = Matter { name: m.block.name.clone(), late: word(d, 0x10) >> 31 == 1, sides: word(d, 0x18) & 3, early: d[0x1C] != 0, lights: d[0x1D] as i8, fog: d[0x1E] as i8, ..Default::default() };
    for (id, at) in commands(q) { let v = word(q, at) & 0xFF_FFFF; match id {
        0xF3 => { x.test = [((v >> 16 & 7) as u8, v as u8), ((v >> 19 & 7) as u8, (v >> 8) as u8)]; x.join = (v >> 22 & 3) as u8; }
        0x40 => { x.depth = v & 1 == 1; x.depth_kind = (v >> 1 & 7) as u8; x.depth_write = v >> 4 & 1 == 1; }
        0x41 => { x.blend = if v >> 11 & 1 == 1 { 2 } else { (v & 1) as u8 }; x.target = (v >> 5 & 7) as u8; x.source = (v >> 8 & 7) as u8; }
        0xE0..=0xE7 => { let (i, low) = ((id - 0xE0) as usize / 2, id % 2 == 0); if v >> 23 & 1 == 1 { let c = &mut x.constants[i]; if low { c[0] = v as u8; c[3] = (v >> 12) as u8; } else { c[2] = v as u8; c[1] = (v >> 12) as u8; } } else if i > 0 { let c = &mut x.stores[i - 1]; if low { c[0] = sign(v); c[3] = sign(v >> 12); } else { c[2] = sign(v); c[1] = sign(v >> 12); } } }
        _ => {} } }
    for i in 0..2 { let c = 0x3F0 + i * 20; x.own[i].copy_from_slice(&d[c + 4..c + 8]); x.around[i].copy_from_slice(&d[c + 8..c + 12]); let v = word(d, c + 12); x.lit[i] = v >> 1 & 1 == 1; x.points[i] = v & 1 == 1; }
    let l = word(d, 0x30) as usize; let f = |at: usize| f32::from_bits(word(d, at));
    for (i, (p, pal)) in m.layers.iter().enumerate() { let (a, s) = (l + i * 0x34, 0x1B0 + i * 20); let from = texgen(q, i); x.sheets.push(Sheet { picture: p.clone(), palette: pal.clone(), wrap: [word(d, a + 0x18), word(d, a + 0x1C)], far: word(d, a + 0x20), near: word(d, a + 0x24), sharp: f(a + 0x28), size: [f(s), f(s + 4)], turn: f(s + 8), by: [f(s + 12), f(s + 16)], from: if d[0x250 + i * 52 + 2] == 0 { ((from >> 7 & 31).saturating_sub(5) as u8).min(7) } else { 8 + d[0x250 + i * 52 + 2] - 1 } }); }
    x.stages = stages_of(shader); x
}
/// Where the source of a coordinate stands, and its value.
fn gen_at(q: &[u8], n: usize) -> Option<usize> { let mut i = 0; while i + 5 <= q.len() { match q[i] { 0x61 => i += 5, 0x10 => { let (c, r) = (u16::from_be_bytes([q[i + 1], q[i + 2]]) as usize + 1, u16::from_be_bytes([q[i + 3], q[i + 4]]) as usize); if (r..r + c).contains(&(0x1040 + n)) { return Some(i + 5 + (0x1040 + n - r) * 4); } i += 5 + c * 4; } _ => i += 1 } } None }
fn texgen(q: &[u8], n: usize) -> u32 { gen_at(q, n).filter(|a| a + 4 <= q.len()).map_or(0x280, |a| word(q, a)) }
impl Mdl {
    pub fn matter(&self, i: usize) -> Option<Matter> { let m = self.mats.get(i)?; Some(matter(m, &self.shaders[m.shader])) }
    /// Writes a material's settings back. A shader other materials use too is copied first.
    pub fn set_matter(&mut self, i: usize, x: &Matter) -> Res<()> {
        let old = self.matter(i).ok_or("There's no such material.")?; if old == *x { return Ok(()); } if x.stages.is_empty() || x.stages.len() > 16 { return Err("A material mixes in 1 to 16 steps.".into()); }
        if x.sheets.len() != old.sheets.len() { self.set_layers(i, x.sheets.len())?; }
        if x.stages.iter().any(|s| s.picture >= x.sheets.len() as i8 || s.picture >= 0 && s.coord as usize >= x.sheets.len().max(1)) { return Err(format!("A step uses a picture this material doesn't have. It has {}.", x.sheets.len())); }
        let uses = self.mats.iter().filter(|m| m.shader == self.mats[i].shader).count(); if x.stages != old.stages || x.sheets.len() != old.sheets.len() { let s = shader_of(&self.shaders[self.mats[i].shader], &x.stages); if uses > 1 { let k = self.shaders.iter().position(|o| o[8 + 4..] == s[8 + 4..]).unwrap_or_else(|| { self.shaders.push(s); self.shaders.len() - 1 }); self.mats[i].shader = k; } else { let k = self.mats[i].shader; self.shaders[k] = s; } }
        let m = &mut self.mats[i]; let at = dl(m); let d = &mut m.block.data; let w = word(d, 0x10); put(d, 0x10, w & 0x7FFF_FFFF | (x.late as u32) << 31); put(d, 0x18, x.sides & 3); d[0x16] = x.stages.len() as u8; d[0x1C] = x.early as u8; d[0x1D] = x.lights as u8; d[0x1E] = x.fog as u8;
        let l = commands(&d[at..]); for (id, a) in l { let a = at + a; let v = word(d, a); let top = v & 0xFF00_0000; let c = |lo: i16, hi: i16| (lo as u32 & 0x7FF) | (hi as u32 & 0x7FF) << 12; match id {
            0xF3 => { let [(k0, r0), (k1, r1)] = x.test; put(d, a, top | r0 as u32 | (r1 as u32) << 8 | (k0 as u32 & 7) << 16 | (k1 as u32 & 7) << 19 | (x.join as u32 & 3) << 22); }
            0x40 => put(d, a, top | x.depth as u32 | (x.depth_kind as u32 & 7) << 1 | (x.depth_write as u32) << 4),
            0x41 => put(d, a, v & !0xFE1 | (x.blend == 1 || x.blend == 2) as u32 | (x.target as u32 & 7) << 5 | (x.source as u32 & 7) << 8 | ((x.blend == 2) as u32) << 11),
            0xE0..=0xE7 => { let (i, low) = ((id - 0xE0) as usize / 2, id % 2 == 0); if v >> 23 & 1 == 1 { let k = x.constants[i].map(i16::from); put(d, a, top | 0x80_0000 | if low { c(k[0], k[3]) } else { c(k[2], k[1]) }); } else if i > 0 { let k = x.stores[i - 1]; put(d, a, top | if low { c(k[0], k[3]) } else { c(k[2], k[1]) }); } } _ => {} } }
        for i in 0..2 { let c = 0x3F0 + i * 20; d[c + 4..c + 8].copy_from_slice(&x.own[i]); d[c + 8..c + 12].copy_from_slice(&x.around[i]); for k in [12, 16] { let mut v = word(d, c + k); if x.lit[i] != old.lit[i] { v = if x.lit[i] { v | 0x702 } else { v & !2 }; } if x.points[i] != old.points[i] { v = v & !1 | x.points[i] as u32; } put(d, c + k, v); } }
        let l = word(d, 0x30) as usize; let mut plain = 0u32; for (i, s) in x.sheets.iter().enumerate() { let (a, e) = (l + i * 0x34, 0x1B0 + i * 20); for (o, v) in [(0x18, s.wrap[0]), (0x1C, s.wrap[1]), (0x20, s.far), (0x24, s.near), (0x28, s.sharp.to_bits())] { put(d, a + o, v); } for (o, v) in [(0, s.size[0]), (4, s.size[1]), (8, s.turn), (12, s.by[0]), (16, s.by[1])] { put(d, e + o, v.to_bits()); }
            // the game skips what these marks call unchanged
            let same = 1 | ((s.size == [1.; 2]) as u32) << 1 | ((s.turn == 0.) as u32) << 2 | ((s.by == [0.; 2]) as u32) << 3; plain |= same << (i * 4);
            let was = old.sheets.get(i).map(|s| s.from); if was != Some(s.from) { let e = 0x250 + i * 52; if s.from < 8 { d[e + 2] = 0; if let Some(g) = gen_at(&d[at..], i) { put(d, at + g, 0x5200 | (5 + s.from as u32) << 7 & 0xF80); } } else { d[e + 2] = s.from - 7; d[e] = 0xFF; d[e + 1] = 0xFF; if let Some(g) = gen_at(&d[at..], i) { put(d, at + g, 0x5086); } } } }
        let w = word(d, 0x1A8); put(d, 0x1A8, plain | w & u32::MAX.checked_shl(x.sheets.len() as u32 * 4).unwrap_or(0));
        for (l, s) in m.layers.iter_mut().zip(&x.sheets) { *l = (s.picture.clone(), s.palette.clone()); } Ok(())
    }
    /// Gives a material room for more pictures, or fewer.
    fn set_layers(&mut self, i: usize, n: usize) -> Res<()> {
        if n > 8 { return Err("A material has room for eight pictures.".into()); } let m = &mut self.mats[i]; let was = m.layers.len(); let d = &mut m.block.data; let (l, q) = (word(d, 0x30) as usize, word(d, 0x3C) as usize); if q < l && was > 0 { return Err("This material is built in a way the studio can't extend yet.".into()); }
        let start = if was > 0 { l } else { q }; let mut new = d[..start].to_vec(); for k in 0..n { if k < was { new.extend_from_slice(&d[l + k * 0x34..l + (k + 1) * 0x34]); } else { let mut e = vec![0u8; 0x34]; for (o, v) in [(0x18, 1), (0x1C, 1), (0x20, 5), (0x24, 1), (0x28, (-1f32).to_bits())] { put(&mut e, o, v); } new.extend(e); } } while new.len() % 32 != 0 { new.push(0); } let at = new.len(); let mut list = d[q..].to_vec(); list.resize(0x180, 0);
        // where every picture's coordinates come from
        let mut gens = vec![]; for k in 0..n { let v = if k < was { texgen(&list, k) } else { 0x5200 | 5 << 7 }; gens.push(v); } list.truncate(0xE0); for (k, v) in gens.iter().enumerate() { list.extend([0x10, 0, 0, 0x10, 0x40 + k as u8]); list.extend(v.to_be_bytes()); list.extend([0x10, 0, 0, 0x10, 0x50 + k as u8]); list.extend((k as u32 * 3).to_be_bytes()); } list.resize(0x180, 0); new.extend(list);
        let len = new.len() as u32; put(&mut new, 0, len); put(&mut new, 0x30, if n > 0 { start as u32 } else { 0 }); put(&mut new, 0x3C, at as u32); put(&mut new, 0x2C, n as u32); new[0x14] = n as u8; for k in was..n { let e = 0x250 + k * 52; put(&mut new, e, 0xFFFF_0001); for r in 0..3 { for c in 0..4 { put(&mut new, e + 4 + (r * 4 + c) * 4, if r == c { 1f32.to_bits() } else { 0 }); } } } *d = new;
        // layers say which number they are for the game's own use
        let l = start; for k in 0..n { put(&mut m.block.data, l + k * 0x34 + 0x10, k as u32); put(&mut m.block.data, l + k * 0x34 + 0x14, k as u32); } m.layers.resize(n, m.layers.first().cloned().unwrap_or_default()); Ok(())
    }
}
/// Steps for one of the ready-made ways to mix.
pub fn ready(name: &str) -> Option<Vec<Stage>> {
    let s = Stage::default(); let c = |a, b, c, d| Mix { a, b, c, d, ..Default::default() }; let al = |a, b, c, d| Mix { a, b, c, d, ..Default::default() }; let keep = al(7, 7, 7, 0);
    Some(match name { "Shaded" => vec![s], "Picture only" => vec![Stage { colour: c(15, 15, 15, 8), alpha: al(7, 7, 7, 4), ..s }], "Shade only" => vec![Stage { colour: c(15, 15, 15, 10), alpha: al(7, 7, 7, 5), picture: -1, ..s }], "Glowing" => vec![Stage { colour: Mix { scale: 1, ..c(15, 8, 10, 15) }, ..s }], "Tinted" => vec![s, Stage { colour: c(15, 0, 14, 15), alpha: al(7, 0, 6, 7), picture: -1, shade: 7, constant: 12, constant_a: 28, ..s }],
        "Second picture on top" => vec![Stage { colour: c(15, 15, 15, 8), alpha: al(7, 7, 7, 4), ..s }, Stage { colour: c(0, 8, 9, 15), alpha: keep, picture: 1, coord: 1, ..s }, Stage { colour: c(15, 0, 10, 15), alpha: al(7, 0, 5, 7), picture: -1, ..s }], "Two pictures multiplied" => vec![s, Stage { colour: c(15, 0, 8, 15), alpha: keep, picture: 1, coord: 1, ..s }], "Two pictures added" => vec![s, Stage { colour: c(15, 8, 12, 0), alpha: keep, picture: 1, coord: 1, ..s }],
        "Fade by point colour" => vec![Stage { colour: c(15, 15, 15, 8), alpha: al(7, 7, 7, 4), ..s }, Stage { colour: c(8, 0, 11, 15), alpha: al(4, 0, 5, 7), picture: 1, coord: 1, ..s }, Stage { colour: c(15, 0, 10, 15), alpha: keep, picture: -1, ..s }], _ => return None })
}
/// The settings of one material in a model file.
pub fn read(b: &Brres, model: Option<&str>, name: &str) -> Res<Matter> { let m = Mdl::read(b, model)?; let i = m.mats.iter().position(|x| x.block.name == name).ok_or_else(|| format!("There's no material {name}."))?; Ok(m.matter(i).unwrap()) }
pub fn write(b: &mut Brres, model: Option<&str>, name: &str, x: &Matter) -> Res<()> { let mut m = Mdl::read(b, model)?; let i = m.mats.iter().position(|x| x.block.name == name).ok_or_else(|| format!("There's no material {name}."))?; m.set_matter(i, x)?; for d in m.draws.iter_mut().filter(|d| d.mat == i) { d.see_through = x.late; } let made = m.write(); b.put(MODELS, &m.name.clone(), Some(&made)) }
#[cfg(test)]
mod tests {
    use super::*;
    use crate::brres::Model;
    #[test]
    fn every_material_of_the_game_can_be_written_back() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course"); let mut n = 0;
        for f in ["farm_course", "koopa_course", "rainbow_course", "water_course"] {
            let Ok(b) = std::fs::read(dir.join(format!("{f}.szs"))) else { eprintln!("skipped: no game files here"); return }; let a = mkw_formats::archive::Archive::parse(&b).unwrap(); let b = Brres::parse(a.get("course_model.brres").unwrap()).unwrap(); let seen = Model::load(&b, None, &|_| None).unwrap(); let m = Mdl::read(&b, None).unwrap();
            for i in 0..m.mats.len() {
                let x = m.matter(i).unwrap(); n += 1; let s = &seen.materials[i]; assert_eq!((x.stages.len(), x.sheets.len()), (s.stages as usize, s.layers.len()));
                // the same steps written anew leave the same registers
                let old = registers(&m.shaders[m.mats[i].shader]); let new = registers(&shader_of(&m.shaders[m.mats[i].shader], &x.stages)); for r in (0x28..0x30).chain(0xC0..0xE0).chain(0xF6..0xFE) { if (0xC0..0xE0).contains(&r) && (r - 0xC0) / 2 >= x.stages.len() || r < 0x30 && (r - 0x28) * 2 >= x.stages.len() || r >= 0xF6 && (r - 0xF6) * 2 >= x.stages.len() { continue; } let keep = |v: u32| if r < 0x30 { let mut v = v; for (k, s) in [(0, x.stages.get((r - 0x28) * 2)), (12, x.stages.get((r - 0x28) * 2 + 1))] { if s.is_none_or(|s| s.picture < 0) { v &= !(0x3F << k); } if s.is_none() { v &= !(0xFFF << k); } } v } else if r >= 0xF6 && x.stages.get((r - 0xF6) * 2 + 1).is_none() { v & 0x3FFF } else { v }; assert_eq!(keep(old[r]), keep(new[r]), "{f} {} register {r:x}", x.name); }
                // and changes arrive, everything else stays
                let mut w = m.clone(); let mut y = x.clone(); y.sides = 3 - y.sides; y.blend = 1; y.source = 1; y.target = 3; y.test[0] = (4, 77); y.depth_write = !y.depth_write; y.own[0] = [1, 2, 3, 4]; y.lights = 3; y.constants[2] = [9, 8, 7, 6]; y.stores[1] = [-5, 300, 20, 1]; if let Some(l) = y.sheets.first_mut() { l.size = [2., 3.]; l.wrap = [2, 0]; l.from = 8; } y.stages.push(Stage { picture: -1, ..Default::default() }); w.set_matter(i, &y).unwrap(); let z = w.matter(i).unwrap(); let (mut y1, mut z1) = (y.clone(), z.clone()); let q = &w.mats[i].block.data; let have: Vec<u8> = commands(&q[dl(&w.mats[i])..]).iter().map(|c| c.0).collect(); if !have.contains(&0xE4) { y1.stores = z1.stores; } if !have.contains(&0xE0) { y1.constants = z1.constants; } z1.name = y1.name.clone(); assert_eq!(y1, z1, "{f} {}", x.name); if i > 0 { assert_eq!(w.matter(0), m.matter(0), "a neighbour changed too"); }
            }
        } assert!(n > 60, "{n}");
    }
    #[test]
    fn a_second_picture_finds_its_place() {
        let mut m = Mdl::new("course"); let i = m.add_material("road", "asphalt", &Default::default()); for (n, _, k) in MIXES { let mut x = m.matter(i).unwrap(); while x.sheets.len() < k { x.sheets.push(Sheet { picture: "shine".into(), wrap: [1, 1], near: 1, far: 5, sharp: -1., size: [1., 1.], ..Default::default() }); } x.stages = ready(n).unwrap(); m.set_matter(i, &x).unwrap(); let y = m.matter(i).unwrap(); assert_eq!(y.stages, x.stages, "{n}"); assert_eq!(y.sheets, x.sheets, "{n}"); }
    }
}
