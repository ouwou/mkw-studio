//! MDL0 models in pieces that can be changed and put back together.
//!
//! What nobody touches stays byte for byte: materials, shaders, bones and shapes are kept as blocks, and only the
//! pointers between them are made new.
use std::collections::{BTreeMap, HashMap};

use glam::{Mat4, Vec3};

use crate::anim::{Made, Out, begin, done};
use crate::brres::{B, Brres, Res};

pub const MODELS: &str = "3DModels(NW4R)";
pub const PICTURES: &str = "Textures(NW4R)";

#[derive(Clone, Debug)]
pub struct Block { pub name: String, pub data: Vec<u8> }
impl Block {
    fn u32(&self, at: usize) -> u32 { B(&self.data).u32(at).unwrap_or(0) }
    fn set(&mut self, at: usize, v: u32) { self.data[at..at + 4].copy_from_slice(&v.to_be_bytes()); }
    fn set16(&mut self, at: usize, v: i32) { self.data[at..at + 2].copy_from_slice(&(v as i16).to_be_bytes()); }
}
#[derive(Clone, Debug)]
pub struct MatBlock { pub block: Block, pub shader: usize, /** Picture and palette of every layer. */ pub layers: Vec<(String, String)> }
/// What a block says, without its size and the distances to other parts of the file.
fn bare(d: &[u8], places: impl Iterator<Item = usize>) -> Vec<u8> { let mut d = d.to_vec(); for p in places { if let Some(x) = d.get_mut(p..p + 4) { x.fill(0); } } while d.last() == Some(&0) { d.pop(); } d }
impl MatBlock {
    pub fn bare(&self) -> Vec<u8> { let l = self.block.u32(0x30) as usize; bare(&self.block.data, [0, 4, 8, 0xC, 0x28, 0x34, 0x38].into_iter().chain((0..self.layers.len()).flat_map(|k| [0, 4, 8, 12].map(|q| l + k * 0x34 + q)))) }
}
/// The same for a shader.
pub fn bare_shader(s: &[u8]) -> Vec<u8> { bare(s, [0, 4, 8].into_iter()) }
#[derive(Clone, Debug)]
pub struct BoneBlock { pub block: Block, pub parent: Option<usize> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw { pub mat: usize, pub obj: usize, pub bone: usize, pub priority: u8, pub see_through: bool }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner { pub pos: Vec3, pub nrm: Vec3, pub col: [[u8; 4]; 2], pub uv: [[f32; 2]; 8], pub node: u16 }
impl Default for Corner { fn default() -> Self { Self { pos: Vec3::ZERO, nrm: Vec3::Y, col: [[255; 4]; 2], uv: [[0.; 2]; 8], node: 0 } } }
/// A shape taken apart into triangles. `node` is the one vertex group it belongs to, or none if every corner has its own.
#[derive(Clone, Debug, Default)]
pub struct Geo { pub tris: Vec<[Corner; 3]>, pub node: Option<u16>, pub normals: bool, pub colours: usize, pub uvs: usize, /** Texture matrices that follow the bones. */ pub follow: u32 }

#[derive(Clone, Debug)]
pub struct Mdl {
    pub name: String,
    info: Vec<u8>,
    /// For each vertex group its bone, or -1 for a mix.
    pub nodes: Vec<i32>,
    /// Raw drawing lists other than the two that place shapes.
    pub plans: Vec<(String, Vec<u8>)>,
    pub draws: Vec<Draw>,
    pub bones: Vec<BoneBlock>,
    /// Positions, normals, colours, texture coordinates.
    pub arrays: [Vec<Block>; 4],
    pub mats: Vec<MatBlock>,
    /// Materials nobody wears yet that should stay all the same.
    pub spare: Vec<String>,
    pub shaders: Vec<Vec<u8>>,
    pub objs: Vec<Block>,
}
const ID: [usize; 4] = [0x48, 0x4A, 0x4C, 0x50];

impl Mdl {
    pub fn read(brres: &Brres, name: Option<&str>) -> Res<Self> {
        let b = B(&brres.bytes);
        let f = brres.list(MODELS).find(|f| name.is_none_or(|n| n == f.name)).ok_or("There's no 3D model in this file.")?;
        let m = f.at;
        if b.u32(m + 8)? != 11 { return Err("This model was saved by an old tool and can't be reshaped.".into()); }
        let sec = |i: usize| -> Res<Vec<(String, usize)>> { match b.u32(m + 0x10 + i * 4)? { 0 => Ok(vec![]), o => b.dict(m + o as usize) } };
        let cut = |at: usize, n: usize| b.0.get(at..at + n).map(<[u8]>::to_vec).ok_or_else(|| String::from("The model file is cut short."));
        let block = |x: &(String, usize)| -> Res<Block> { let n = b.u32(x.1)? as usize; if n < 0x20 { return Err(format!("A part of the model is broken: {}.", x.0)); } Ok(Block { name: x.0.clone(), data: cut(x.1, n)? }) };
        let info = cut(m + 0x4C, 0x40)?;
        let table = m + 0x4C + b.u32(m + 0x4C + 0x24)? as usize;
        let nodes = (0..(b.u32(table)? as usize).min(4096)).map(|i| b.i32(table + 4 + i * 4)).collect::<Res<_>>()?;
        let (mut plans, mut draws) = (vec![], vec![]);
        for (n, o) in sec(0)? {
            let mut i = o;
            let place = n.starts_with("Draw");
            loop {
                match b.u8(i)? {
                    2 | 5 | 6 => i += 5,
                    3 => i += 4 + b.u8(i + 3)? as usize * 6,
                    4 => { if place { draws.push(Draw { mat: b.u16(i + 1)?, obj: b.u16(i + 3)?, bone: b.u16(i + 5)?, priority: b.u8(i + 7)?, see_through: n == "DrawXlu" }); } i += 8; }
                    1 => { i += 1; break }
                    _ => return Err("This model has a drawing list the studio can't read.".into()),
                }
            }
            if !place { plans.push((n, cut(o, i - o)?)); }
        }
        let bl = sec(1)?;
        let bones = bl.iter().map(|x| { let p = b.i32(x.1 + 0x5C)?; Ok(BoneBlock { block: block(x)?, parent: if p == 0 { None } else { bl.iter().position(|y| y.1 as i64 == x.1 as i64 + p as i64) } }) }).collect::<Res<_>>()?;
        let arrays = [sec(2)?, sec(3)?, sec(4)?, sec(5)?].map(|l| l.iter().map(block).collect::<Res<Vec<_>>>());
        let [a0, a1, a2, a3] = arrays;
        let sl = sec(9)?;
        // several materials can share one shader, and then the list names it more than once
        let mut at: Vec<usize> = sl.iter().map(|x| x.1).collect(); at.sort(); at.dedup();
        // a shader always takes 512 bytes, though some files say 0
        let shaders = at.iter().map(|a| { let mut s = cut(*a, 0x200)?; s[..4].copy_from_slice(&0x200u32.to_be_bytes()); Ok(s) }).collect::<Res<_>>()?;
        let mats: Vec<MatBlock> = sec(8)?.iter().map(|x| {
            let o = x.1;
            let l0 = o + b.u32(o + 0x30)? as usize;
            let text = |l: usize, k: usize| Ok::<_, String>(if b.u32(l + k)? == 0 { String::new() } else { b.text(b.rel(l, l + k)?) });
            let layers = (0..(b.u32(o + 0x2C)? as usize).min(8)).map(|i| { let l = l0 + i * 0x34; Ok((text(l, 0)?, text(l, 4)?)) }).collect::<Res<_>>()?;
            let s = b.rel(o, o + 0x28)?; let layers: Vec<(String, String)> = layers;
            // some files say a material is smaller than it is
            let size = (b.u32(o)? as usize).max(l0 - o + layers.len() * 0x34);
            Ok(MatBlock { block: Block { name: x.0.clone(), data: cut(o, size)? }, shader: at.iter().position(|a| *a == s).ok_or("A material has no shader.")?, layers })
        }).collect::<Res<_>>()?;
        let spare = mats.iter().enumerate().filter(|(i, _)| !draws.iter().any(|d| d.mat == *i)).map(|(_, m): (_, &MatBlock)| m.block.name.clone()).collect();
        Ok(Self { name: f.name.clone(), info, nodes, plans, draws, bones, arrays: [a0?, a1?, a2?, a3?], mats, spare, shaders, objs: sec(10)?.iter().map(block).collect::<Res<_>>()? })
    }
    /// An empty model with one bone, as the course model has.
    pub fn new(name: &str) -> Self {
        let mut info = vec![0; 0x40];
        info[3] = 0x40; info[0x20] = 1; info[0x27] = 0x40;
        let mut m = Self { name: name.into(), info, nodes: vec![], plans: vec![], draws: vec![], bones: vec![], arrays: Default::default(), mats: vec![], spare: vec![], shaders: vec![], objs: vec![] };
        m.add_bone(name, None, Vec3::ZERO, Vec3::ZERO);
        m
    }
    pub fn add_bone(&mut self, name: &str, parent: Option<usize>, trans: Vec3, rot: Vec3) -> usize {
        let i = self.bones.len();
        let mut b = Block { name: name.into(), data: vec![0; 0xD0] };
        b.set(0, 0xD0); b.set(0xC, i as u32); b.set(0x10, self.nodes.len() as u32);
        // scale one, visible, shown shapes
        let still = trans == Vec3::ZERO && rot == Vec3::ZERO;
        b.set(0x14, 0x318 | if still { 7 } else { 0 } | if rot == Vec3::ZERO { 4 } else { 0 } | if trans == Vec3::ZERO { 2 } else { 0 });
        let mut v = |at: usize, x: Vec3| for (k, f) in x.to_array().into_iter().enumerate() { b.data[at + k * 4..at + k * 4 + 4].copy_from_slice(&f.to_be_bytes()); };
        v(0x20, Vec3::ONE); v(0x2C, rot); v(0x38, trans);
        self.bones.push(BoneBlock { block: b, parent });
        self.nodes.push(i as i32);
        self.fresh_bones();
        i
    }
    /// The place of every bone when the model stands still.
    pub fn world(&self) -> Vec<Mat4> {
        let mut out: Vec<Mat4> = vec![];
        for b in &self.bones {
            let d = B(&b.block.data);
            let v = |at: usize| d.v3(at).unwrap_or_default();
            let r = v(0x2C) * (std::f32::consts::PI / 180.);
            let l = Mat4::from_scale_rotation_translation(v(0x20), glam::Quat::from_euler(glam::EulerRot::ZYX, r.z, r.y, r.x), v(0x38));
            out.push(match b.parent { Some(p) if p < out.len() => out[p] * l, _ => l });
        }
        out
    }
    /// Sets size, turn and place of a bone at rest.
    pub fn rest_of(&mut self, i: usize, v: [Vec3; 3]) {
        let b = &mut self.bones[i].block; for (at, x) in [0x20, 0x2C, 0x38].into_iter().zip(v) { for (k, f) in x.to_array().into_iter().enumerate() { b.data[at + k * 4..at + k * 4 + 4].copy_from_slice(&f.to_be_bytes()); } }
        let (one, still, stay) = (v[0] == Vec3::ONE, v[1] == Vec3::ZERO, v[2] == Vec3::ZERO); let even = v[0].x == v[0].y && v[0].y == v[0].z;
        let f = b.u32(0x14) & !0x1F; b.set(0x14, f | (one && still && stay) as u32 | (stay as u32) << 1 | (still as u32) << 2 | (one as u32) << 3 | (even as u32) << 4); self.fresh_bones();
    }
    /// Works out the matrices stored with each bone.
    fn fresh_bones(&mut self) {
        let w = self.world();
        for (b, w) in self.bones.iter_mut().zip(w) {
            for (at, m) in [(0x70, w), (0xA0, w.inverse())] {
                let r = m.transpose().to_cols_array();
                for (k, f) in r[..12].iter().enumerate() { b.block.data[at + k * 4..at + k * 4 + 4].copy_from_slice(&f.to_be_bytes()); }
            }
        }
        if !self.plans.iter().any(|p| p.0 == "NodeTree") { self.plans.insert(0, ("NodeTree".into(), vec![])); }
        let node = |i: usize| self.nodes.iter().position(|n| *n == i as i32).unwrap_or(0) as u16;
        let mut t = vec![];
        for (i, b) in self.bones.iter().enumerate() { t.push(2); t.extend((i as u16).to_be_bytes()); t.extend(b.parent.map_or(0, node).to_be_bytes()); }
        t.push(1);
        self.plans.iter_mut().find(|p| p.0 == "NodeTree").unwrap().1 = t;
    }
    /// The parts of a mixed vertex group: (group, weight).
    pub fn mixes(&self) -> BTreeMap<u16, Vec<(u16, f32)>> {
        let mut out = BTreeMap::new();
        for (_, d) in self.plans.iter().filter(|p| p.0 == "NodeMix") {
            let b = B(d);
            let mut i = 0;
            while let Ok(op) = b.u8(i) { match op {
                3 => { let n = b.u8(i + 3).unwrap_or(0) as usize; out.insert(b.u16(i + 1).unwrap_or(0) as u16, (0..n).filter_map(|j| Some((b.u16(i + 4 + j * 6).ok()? as u16, b.f32(i + 6 + j * 6).ok()?))).collect()); i += 4 + n * 6; }
                2 | 5 | 6 => i += 5, 4 => i += 8, _ => break,
            } }
        }
        out
    }
    /// Replaces the mixed vertex groups. Every bone keeps its own group; mixes go behind them.
    pub fn set_mixes(&mut self, l: &[Vec<(u16, f32)>]) -> Vec<u16> {
        self.nodes = (0..self.bones.len() as i32).collect();
        for (i, b) in self.bones.iter_mut().enumerate() { b.block.set(0x10, i as u32); }
        let mut d = vec![];
        let mut used: Vec<u16> = l.iter().flatten().map(|x| x.0).collect(); used.sort(); used.dedup();
        for u in &used { d.push(5); d.extend(u.to_be_bytes()); d.extend(u.to_be_bytes()); }
        let mut ids = vec![];
        for m in l {
            let id = self.nodes.len() as u16;
            self.nodes.push(-1); ids.push(id);
            d.push(3); d.extend(id.to_be_bytes()); d.push(m.len() as u8);
            for (n, w) in m { d.extend(n.to_be_bytes()); d.extend(w.to_be_bytes()); }
        }
        d.push(1);
        self.plans.retain(|p| p.0 != "NodeMix");
        if !l.is_empty() { self.plans.push(("NodeMix".into(), d)); }
        self.fresh_bones();
        ids
    }
    fn numbers(a: &Block, comps: usize) -> Vec<Vec<f32>> {
        let b = B(&a.data);
        let d = a.u32(8) as usize;
        let (ty, div, stride, n) = (a.u32(0x18), b.u8(0x1C).unwrap_or(0), b.u8(0x1D).unwrap_or(0) as usize, b.u16(0x1E).unwrap_or(0));
        let s = 1. / (1u64 << div.min(31)) as f32;
        (0..n).map(|i| (0..comps).map(|c| { let p = d + i * stride; match ty { 0 => b.u8(p + c).unwrap_or(0) as f32 * s, 1 => b.u8(p + c).unwrap_or(0) as i8 as f32 * s, 2 => b.u16(p + c * 2).unwrap_or(0) as f32 * s, 3 => b.i16(p + c * 2).unwrap_or(0) as f32 * s, _ => b.f32(p + c * 4).unwrap_or(0.) } }).collect()).collect()
    }
    fn colours(a: &Block) -> Vec<[u8; 4]> {
        let b = B(&a.data);
        let (d, ty, st, n) = (a.u32(8) as usize, a.u32(0x18), b.u8(0x1C).unwrap_or(0) as usize, b.u16(0x1E).unwrap_or(0));
        (0..n).map(|i| { let p = d + i * st; let s = |v: u32, k: u32| { let c = v >> k & 63; (c << 2 | c >> 4) as u8 }; let u = |k: usize| b.u8(p + k).unwrap_or(0); match ty {
            0 => { let v = b.u16(p).unwrap_or(0) as u32; let (r, g, l) = (v >> 11, v >> 5 & 63, v & 31); [(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (l << 3 | l >> 2) as u8, 255] }
            1 | 2 => [u(0), u(1), u(2), 255],
            3 => { let v = b.u16(p).unwrap_or(0); [12, 8, 4, 0].map(|k| (v >> k & 15) as u8 * 17) }
            4 => { let v = (u(0) as u32) << 16 | b.u16(p + 1).unwrap_or(0) as u32; [s(v, 18), s(v, 12), s(v, 6), s(v, 0)] }
            _ => [u(0), u(1), u(2), u(3)],
        } }).collect()
    }
    fn ids(o: &Block) -> ([i32; 2], [i32; 2], [i32; 8]) {
        let i = |at: usize| B(&o.data).i16(at).unwrap_or(-1);
        ([i(0x48), i(0x4A)], [i(0x4C), i(0x4E)], std::array::from_fn(|k| i(0x50 + k * 2)))
    }
    /// Takes a shape apart.
    pub fn geo(&self, obj: usize) -> Res<Geo> {
        let o = self.objs.get(obj).ok_or("There's no such shape.")?;
        let b = B(&o.data);
        let (lo, hi) = crate::brres::layout(b, 0)?;
        let base = o.u32(8) as i32;
        let ([ip, inn], ic, iu) = Self::ids(o);
        let of = |k: usize, i: i32| (i >= 0).then(|| self.arrays[k].get(i as usize)).flatten();
        let pos = of(0, ip).map(|a| Self::numbers(a, if a.u32(0x14) == 0 { 2 } else { 3 })).unwrap_or_default();
        let nrm = of(1, inn).map(|a| Self::numbers(a, 3)).unwrap_or_default();
        let col = ic.map(|i| of(2, i).map(Self::colours).unwrap_or_default());
        let uvs = iu.map(|i| of(3, i).map(|a| Self::numbers(a, if a.u32(0x14) == 0 { 1 } else { 2 })).unwrap_or_default());
        let mut g = Geo { node: (base >= 0).then_some(base as u16), normals: inn >= 0, colours: ic.iter().filter(|i| **i >= 0).count(), uvs: iu.iter().filter(|i| **i >= 0).count(), follow: lo >> 1 & 0xFF, tris: vec![] };
        let mut i = 0x24 + o.u32(0x2C) as usize;
        let end = (i + o.u32(0x28) as usize).min(o.data.len());
        let mut slot = [0u16; 32];
        while i < end {
            let op = b.u8(i)?;
            match op {
                0x20 => { let (x, a) = (b.u16(i + 1)?, b.u16(i + 3)? & 0xFFF); if let Some(s) = slot.get_mut(a / 12) { *s = x as u16; } i += 5; }
                0x28 | 0x30 | 0x38 | 0x61 => i += 5,
                0x08 => i += 6,
                0 => i += 1,
                0x80..=0xBF => {
                    let n = b.u16(i + 1)?;
                    i += 3;
                    let mut l = Vec::with_capacity(n);
                    for _ in 0..n {
                        let mut v = Corner { node: base.max(0) as u16, ..Default::default() };
                        if lo & 1 == 1 { v.node = slot[(b.u8(i)? as usize / 3).min(31)]; i += 1; }
                        i += g.follow.count_ones() as usize;
                        let mut idx = |ty: u32| -> Res<Option<usize>> { Ok(match ty { 0 => None, 2 => { i += 1; Some(b.u8(i - 1)? as usize) } 3 => { i += 2; Some(b.u16(i - 2)?) } _ => return Err("This model stores its points in a way the studio can't read yet.".into()) }) };
                        if let Some(p) = idx(lo >> 9 & 3)?.and_then(|x| pos.get(x)) { v.pos = Vec3::new(p[0], p[1], p.get(2).copied().unwrap_or(0.)); }
                        if let Some(p) = idx(lo >> 11 & 3)?.and_then(|x| nrm.get(x)) { v.nrm = Vec3::new(p[0], p[1], p[2]); }
                        for c in 0..2 { if let Some(p) = idx(lo >> (13 + c * 2) & 3)?.and_then(|x| col[c].get(x)) { v.col[c] = *p; } }
                        for t in 0..8 { if let Some(p) = idx(hi >> (t * 2) & 3)?.and_then(|x| uvs[t].get(x)) { v.uv[t] = [p[0], p.get(1).copied().unwrap_or(0.)]; } }
                        l.push(v);
                    }
                    let mut t = |a: usize, b: usize, c: usize| g.tris.push([l[a], l[b], l[c]]);
                    match op & 0xF8 {
                        0x80 | 0x88 => (0..n / 4).for_each(|q| { t(q * 4, q * 4 + 1, q * 4 + 2); t(q * 4, q * 4 + 2, q * 4 + 3) }),
                        0x90 => (0..n / 3).for_each(|q| t(q * 3, q * 3 + 1, q * 3 + 2)),
                        0x98 => (2..n).for_each(|q| if q % 2 == 0 { t(q - 2, q - 1, q) } else { t(q - 1, q - 2, q) }),
                        0xA0 => (2..n).for_each(|q| t(0, q - 1, q)),
                        _ => {}
                    }
                }
                _ => return Err("This model has drawing commands the studio can't read.".into()),
            }
        }
        let at = |c: &Corner| (c.pos.to_array().map(f32::to_bits), c.node);
        g.tris.retain(|t| at(&t[0]) != at(&t[1]) && at(&t[1]) != at(&t[2]) && at(&t[2]) != at(&t[0]));
        Ok(g)
    }
    /// Puts a shape in place of an old one, or behind the others. Answers its number.
    pub fn set_geo(&mut self, at: Option<usize>, name: &str, g: &Geo) -> Res<usize> {
        let mixed = g.node.is_none();
        let (mut p, mut n, mut c, mut u) = (Bag::default(), Bag::default(), [Bag::default(), Bag::default()], (0..g.uvs).map(|_| Bag::default()).collect::<Vec<_>>());
        // one corner as numbers into the lists
        let mut key = |v: &Corner| -> Vec<u16> {
            let mut k = vec![if mixed { v.node } else { 0 }, p.add(&v.pos.to_array().map(f32::to_bits)), if g.normals { n.add(&v.nrm.to_array().map(|x| ((x * 16384.).round() / 16384.).to_bits())) } else { 0 }];
            for (i, b) in c.iter_mut().enumerate().take(g.colours) { k.push(b.add(&[u32::from_be_bytes(v.col[i])])); }
            for (i, b) in u.iter_mut().enumerate() { k.push(b.add(&v.uv[i].map(f32::to_bits))); }
            k
        };
        let tris: Vec<[Vec<u16>; 3]> = g.tris.iter().map(|t| [key(&t[0]), key(&t[1]), key(&t[2])]).collect();
        let most = [p.list.len(), n.list.len(), c[0].list.len(), c[1].list.len()].into_iter().chain(u.iter().map(|b| b.list.len())).max().unwrap_or(0);
        if most > 65535 { return Err(format!("The part \"{name}\" is too detailed: it has more than 65,535 points. Split it in two.")); }
        let start = [0, 1, 2, 3].map(|k| self.arrays[k].len() as i32);
        let floats = |b: &Bag, w: usize, edge: bool| {
            let mut o = Block { name: name.into(), data: vec![0; if edge { 0x40 } else { 0x20 }] };
            let head = o.data.len() as u32;
            o.set(8, head); o.set(0x14, (w == 3 && edge) as u32 | (w == 2) as u32); o.set(0x18, 4);
            o.data[0x1D] = (w * 4) as u8; o.set16(0x1E, b.list.len() as u16 as i16 as i32);
            if edge {
                let f = |k: usize, s: fn(f32, f32) -> f32, z: f32| b.list.iter().fold(z, |a, v| s(a, f32::from_bits(v[k])));
                for k in 0..w { let (lo, hi) = (f(k, f32::min, f32::MAX), f(k, f32::max, f32::MIN)); o.set(0x20 + k * 4, lo.to_bits()); o.set(0x20 + (w + k) * 4, hi.to_bits()); }
            }
            for v in &b.list { for x in v { o.data.extend(x.to_be_bytes()); } }
            o
        };
        self.arrays[0].push(floats(&p, 3, true));
        if g.normals { self.arrays[1].push(floats(&n, 3, false)); }
        for b in c.iter().take(g.colours) {
            let mut o = Block { name: name.into(), data: vec![0; 0x20] };
            o.set(8, 0x20); o.set(0x14, 1); o.set(0x18, 5); o.data[0x1C] = 4; o.set16(0x1E, b.list.len() as u16 as i16 as i32);
            for v in &b.list { o.data.extend(v[0].to_be_bytes()); }
            self.arrays[2].push(o);
        }
        for b in &u { let o = floats(b, 2, true); self.arrays[3].push(o); }
        // ---- the shape itself
        let wide = |l: usize| if l > 256 { 3u32 } else { 2 };
        let (wp, wn) = (wide(p.list.len()), if g.normals { wide(n.list.len()) } else { 0 });
        let wc: Vec<u32> = c.iter().take(g.colours).map(|b| wide(b.list.len())).collect();
        let wu: Vec<u32> = u.iter().map(|b| wide(b.list.len())).collect();
        let follow = if mixed { g.follow } else { 0 };
        let lo = mixed as u32 | follow << 1 | wp << 9 | wn << 11 | wc.iter().enumerate().map(|(i, w)| w << (13 + i * 2)).sum::<u32>();
        let hi = wu.iter().enumerate().map(|(i, w)| w << (i * 2)).sum::<u32>();
        let spec = g.colours as u32 | (g.normals as u32) << 2 | (g.uvs as u32) << 4;
        let mut dl: Vec<u8> = vec![];
        let mut count = 0;
        let mut emit = |dl: &mut Vec<u8>, op: u8, l: &[&Vec<u16>], slot: &dyn Fn(u16) -> usize| {
            dl.push(op); dl.extend((l.len() as u16).to_be_bytes());
            count += l.len();
            for k in l {
                if mixed { let s = slot(k[0]); dl.push((s * 3) as u8); for t in 0..8 { if follow >> t & 1 == 1 { dl.push((30 + s * 3) as u8); } } }
                let mut put = |v: u16, w: u32| match w { 2 => dl.push(v as u8), 3 => dl.extend(v.to_be_bytes()), _ => {} };
                put(k[1], wp); put(k[2], wn);
                for (i, w) in wc.iter().enumerate() { put(k[3 + i], *w); }
                for (i, w) in wu.iter().enumerate() { put(k[3 + wc.len() + i], *w); }
            }
        };
        // the graphics chip holds ten bone matrices at a time
        let mut groups: Vec<(Vec<u16>, Vec<usize>)> = vec![];
        for (i, t) in tris.iter().enumerate() {
            if !mixed { if groups.is_empty() { groups.push((vec![0], vec![])); } groups[0].1.push(i); continue; }
            let need: Vec<u16> = { let mut x: Vec<u16> = t.iter().map(|k| k[0]).collect(); x.sort(); x.dedup(); x };
            let fits = |g: &(Vec<u16>, Vec<usize>)| g.0.len() + need.iter().filter(|n| !g.0.contains(n)).count() <= 10;
            let k = match groups.iter().position(fits) { Some(k) => k, None => { groups.push((vec![], vec![])); groups.len() - 1 } };
            for n in need { if !groups[k].0.contains(&n) { groups[k].0.push(n); } }
            groups[k].1.push(i);
        }
        for (have, l) in &groups {
            if mixed { for (cmd, len, start, step, on) in [(0x20u8, 11u16, 0u16, 12u16, true), (0x28, 8, 0x400, 9, g.normals), (0x30, 11, 0x78, 12, follow != 0)] { if on { for (s, n) in have.iter().enumerate() { dl.push(cmd); dl.extend(n.to_be_bytes()); dl.extend((len << 12 | (start + s as u16 * step)).to_be_bytes()); } } } }
            let slot = |n: u16| have.iter().position(|x| *x == n).unwrap_or(0);
            let (strips, rest) = strips(&tris, l);
            for s in &strips { for part in long(s) { emit(&mut dl, 0x98, &part, &slot); } }
            for part in rest.chunks(21000) { let v: Vec<&Vec<u16>> = part.iter().flat_map(|i| tris[*i].iter()).collect(); emit(&mut dl, 0x90, &v, &slot); }
        }
        while dl.len() % 32 != 0 { dl.push(0); }
        let mut used: Vec<u16> = if mixed { groups.iter().flat_map(|g| g.0.clone()).collect() } else { vec![] };
        used.sort(); used.dedup();
        let mut o = Block { name: name.into(), data: vec![0; 0x68] };
        o.data.extend((used.len() as u32).to_be_bytes());
        for n in &used { o.data.extend(n.to_be_bytes()); }
        while o.data.len() % 32 != 0 { o.data.push(0); }
        let def = o.data.len();
        o.data.extend([0; 10]);
        for (r, v) in [(0x50u8, lo), (0x60, hi)] { o.data.extend([8, r]); o.data.extend(v.to_be_bytes()); }
        o.data.extend([0x10, 0, 0, 0x10, 8]); o.data.extend(spec.to_be_bytes()); o.data.push(0);
        for (r, v) in [(0x70u8, 0x4137_7009u32), (0x80, 0xC824_1209), (0x90, 0x0482_4120)] { o.data.extend([8, r]); o.data.extend(v.to_be_bytes()); }
        o.data.resize(def + 0xE0, 0);
        let prim = o.data.len();
        o.data.extend(&dl);
        o.set(8, g.node.map_or(u32::MAX, u32::from)); o.set(0xC, lo); o.set(0x10, hi); o.set(0x14, spec);
        o.set(0x18, 0xE0); o.set(0x1C, 0x80); o.set(0x20, (def - 0x18) as u32);
        o.set(0x24, dl.len() as u32); o.set(0x28, dl.len() as u32); o.set(0x2C, (prim - 0x24) as u32);
        let mut flags = 1u32 << 9 | (g.normals as u32) << 10;
        for i in 0..g.colours { flags |= 1 << (11 + i); }
        for i in 0..g.uvs { flags |= 1 << (13 + i); }
        if mixed { flags |= 1 | follow << 1; }
        o.set(0x30, flags);
        o.set(0x40, count as u32); o.set(0x44, g.tris.len() as u32);
        for k in (0x48..0x64).step_by(2) { o.set16(k, -1); }
        o.set16(ID[0], start[0]);
        if g.normals { o.set16(ID[1], start[1]); }
        for i in 0..g.colours { o.set16(ID[2] + i * 2, start[2] + i as i32); }
        for i in 0..g.uvs { o.set16(ID[3] + i * 2, start[3] + i as i32); }
        o.set(0x64, 0x68);
        Ok(match at { Some(k) => { self.objs[k] = o; k } None => { self.objs.push(o); self.objs.len() - 1 } })
    }
    pub fn remove_objs(&mut self, gone: &[usize]) {
        let keep: Vec<usize> = (0..self.objs.len()).filter(|i| !gone.contains(i)).collect();
        self.draws.retain(|d| !gone.contains(&d.obj));
        for d in &mut self.draws { d.obj = keep.iter().position(|k| *k == d.obj).unwrap(); }
        let mut i = 0; self.objs.retain(|_| { i += 1; !gone.contains(&(i - 1)) });
    }
    /// Drops materials, shaders and point lists nothing uses any more.
    pub fn tidy(&mut self) {
        let used: Vec<usize> = (0..self.mats.len()).filter(|i| self.draws.iter().any(|d| d.mat == *i) || self.spare.contains(&self.mats[*i].block.name)).collect();
        if !used.is_empty() {
            for d in &mut self.draws { d.mat = used.iter().position(|k| *k == d.mat).unwrap(); }
            let mut i = 0; self.mats.retain(|_| { i += 1; used.contains(&(i - 1)) });
        }
        let used: Vec<usize> = (0..self.shaders.len()).filter(|i| self.mats.iter().any(|m| m.shader == *i)).collect();
        for m in &mut self.mats { m.shader = used.iter().position(|k| *k == m.shader).unwrap(); }
        let mut i = 0; self.shaders.retain(|_| { i += 1; used.contains(&(i - 1)) });
        for k in 0..4 {
            let spots: Vec<usize> = match k { 0 => vec![0x48], 1 => vec![0x4A], 2 => vec![0x4C, 0x4E], _ => (0..8).map(|t| 0x50 + t * 2).collect() };
            let mut map = vec![-1i32; self.arrays[k].len()];
            for o in &self.objs { for s in &spots { if let Ok(i) = B(&o.data).i16(*s) && let Some(m) = map.get_mut(i.max(-1) as usize) { *m = 0; } } }
            let mut n = 0; for m in &mut map { if *m == 0 { *m = n; n += 1; } }
            for o in &mut self.objs { for s in &spots { let i = B(&o.data).i16(*s).unwrap_or(-1); if i >= 0 { let v = map.get(i as usize).copied().unwrap_or(-1); o.set16(*s, v); } } }
            let mut i = 0; self.arrays[k].retain(|_| { i += 1; map[i - 1] >= 0 });
        }
    }
    /// Smallest and largest corner of everything drawn.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let w = self.world();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for i in 0..self.objs.len() { if let Ok(g) = self.geo(i) { for v in g.tris.iter().flatten() { let p = self.nodes.get(v.node as usize).and_then(|b| w.get(*b as usize)).map_or(v.pos, |m| m.transform_point3(v.pos)); lo = lo.min(p); hi = hi.max(p); } } }
        if lo.x > hi.x { (Vec3::ZERO, Vec3::ZERO) } else { (lo, hi) }
    }
    pub fn write(&mut self) -> Made {
        self.tidy();
        // names must differ inside each list
        for l in [&mut self.objs].into_iter().chain(self.arrays.iter_mut()) { let mut seen = std::collections::HashSet::new(); for b in l { let n = b.name.clone(); let mut k = 1; while !seen.insert(b.name.clone()) { b.name = format!("{n}_{k}"); k += 1; } } }
        let (lo, hi) = self.bounds();
        for (k, v) in lo.to_array().into_iter().chain(hi.to_array()).enumerate() { self.info[0x28 + k * 4..0x2C + k * 4].copy_from_slice(&v.to_be_bytes()); }
        let sum = |at: usize| self.objs.iter().map(|o| o.u32(at)).sum::<u32>();
        for (at, v) in [(0x10, sum(0x40)), (0x14, sum(0x44)), (0x18, 0), (0x1C, self.nodes.len() as u32)] { self.info[at..at + 4].copy_from_slice(&v.to_be_bytes()); }
        self.info[0x20] = self.objs.iter().any(|o| o.u32(0xC) & 1 == 1 || o.u32(0xC) >> 11 & 3 != 0) as u8;
        self.info[0x21] = self.objs.iter().any(|o| o.u32(0xC) >> 1 & 0xFF != 0) as u8;
        let mut o = begin(b"MDL0", 11);
        o.b.resize(0x48, 0);
        o.name(0, &self.name);
        let info = o.here();
        o.b.extend(&self.info);
        o.put(info + 4, (info as u32).wrapping_neg() as usize);
        o.put(info + 0x18, 0); o.put(info + 0x24, 0x40);
        o.u32(self.nodes.len()); for n in &self.nodes { o.b.extend(n.to_be_bytes()); }
        let names = |l: &[Block]| l.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        let mut plans = self.plans.clone();
        for (n, x) in [("DrawOpa", false), ("DrawXlu", true)] {
            let mut d = vec![];
            for w in self.draws.iter().filter(|w| w.see_through == x) { d.push(4); for v in [w.mat, w.obj, w.bone] { d.extend((v as u16).to_be_bytes()); } d.push(w.priority); }
            if !d.is_empty() { d.push(1); plans.push((n.into(), d)); }
        }
        let mut pics: Vec<String> = vec![]; let mut pals: Vec<String> = vec![];
        for (t, p) in self.mats.iter().flat_map(|m| &m.layers) { if !t.is_empty() && !pics.contains(t) { pics.push(t.clone()); } if !p.is_empty() && !pals.contains(p) { pals.push(p.clone()); } }
        let mut spots = vec![vec![]; 14];
        let lists: [(usize, Vec<String>); 11] = [(0, plans.iter().map(|p| p.0.clone()).collect()), (1, self.bones.iter().map(|b| b.block.name.clone()).collect()), (2, names(&self.arrays[0])), (3, names(&self.arrays[1])), (4, names(&self.arrays[2])), (5, names(&self.arrays[3])),
            (8, self.mats.iter().map(|m| m.block.name.clone()).collect()), (9, self.mats.iter().map(|m| m.block.name.clone()).collect()), (10, names(&self.objs)), (11, pics.clone()), (12, pals.clone())];
        for (k, l) in lists { if !l.is_empty() { let h = o.here(); o.put(0x10 + k * 4, h); spots[k] = o.dict(&l); } }
        for (s, p) in spots[0].iter().zip(&plans) { o.land(*s); o.b.extend(&p.1); }
        let even = |o: &mut Out, n: usize| while o.b.len() % n != 0 { o.b.push(0) };
        even(&mut o, 4);
        let first = o.here();
        let bone = |i: usize| first + i * 0xD0;
        for (i, b) in self.bones.iter().enumerate() {
            o.land(spots[1][i]);
            let at = o.here();
            o.b.extend(&b.block.data[..0xD0]);
            o.put(at + 4, (at as u32).wrapping_neg() as usize);
            o.names.push((at + 8, at, b.block.name.clone()));
            let kids: Vec<usize> = (0..self.bones.len()).filter(|k| self.bones[*k].parent == Some(i)).collect();
            let peers: Vec<usize> = (0..self.bones.len()).filter(|k| self.bones[*k].parent == b.parent).collect();
            let me = peers.iter().position(|k| *k == i).unwrap();
            for (k, to) in [(0x5C, b.parent), (0x60, kids.first().copied()), (0x64, peers.get(me + 1).copied()), (0x68, me.checked_sub(1).map(|m| peers[m]))] { o.put(at + k, to.map_or(0, |t| (bone(t) as i64 - at as i64) as i32 as u32 as usize)); }
            o.put(at + 0x6C, 0);
        }
        // links from a picture to every material that wears it
        let mut links = vec![];
        for (k, list) in [(11, &pics), (12, &pals)] { for (s, n) in spots[k].iter().zip(list) {
            o.land(*s);
            let at = o.here();
            let users: Vec<(usize, usize)> = self.mats.iter().enumerate().flat_map(|(m, x)| x.layers.iter().enumerate().filter(|(_, l)| if k == 11 { l.0 == *n } else { l.1 == *n }).map(move |(l, _)| (m, l))).collect();
            o.u32(users.len());
            for u in users { links.push((o.here(), at, u)); o.u32(0); o.u32(0); }
        } }
        let mut place = vec![];
        for (i, m) in self.mats.iter().enumerate() {
            let dl = m.block.u32(0x3C) as usize;
            while (o.b.len() + dl) % 32 != 0 { o.b.push(0); }
            o.land(spots[8][i]);
            let at = o.here(); place.push(at);
            o.b.extend(&m.block.data);
            o.put(at + 4, (at as u32).wrapping_neg() as usize);
            o.names.push((at + 8, at, m.block.name.clone()));
            o.put(at + 0xC, i); o.put(at + 0x34, 0); o.put(at + 0x38, 0);
            let l0 = at + m.block.u32(0x30) as usize;
            for (k, (t, p)) in m.layers.iter().enumerate() { let l = l0 + k * 0x34; for (q, n) in [(0, t), (4, p)] { if n.is_empty() { o.put(l + q, 0); } else { o.names.push((l + q, l, n.clone())); } } o.put(l + 8, 0); o.put(l + 12, 0); }
        }
        for (spot, base, (m, l)) in links { let ref_at = place[m] + self.mats[m].block.u32(0x30) as usize + l * 0x34; o.put(spot, (place[m] as i64 - base as i64) as i32 as u32 as usize); o.put(spot + 4, (ref_at as i64 - base as i64) as i32 as u32 as usize); }
        let mut sh = vec![];
        for (i, s) in self.shaders.iter().enumerate() {
            even(&mut o, 32);
            let at = o.here(); sh.push(at);
            o.b.extend(s);
            o.put(at + 4, (at as u32).wrapping_neg() as usize); o.put(at + 8, i);
        }
        for (i, m) in self.mats.iter().enumerate() {
            o.put(place[i] + 0x28, (sh[m.shader] as i64 - place[i] as i64) as i32 as u32 as usize);
            let s = spots[9][i]; let g = u32::from_be_bytes(o.b[s..s + 4].try_into().unwrap()) as usize; o.put(s, sh[m.shader] - g);
        }
        let blocks = |o: &mut Out, l: &[Block], spots: &[usize], name_at: usize, num_at: usize| for (i, b) in l.iter().enumerate() {
            even(o, 32);
            o.land(spots[i]);
            let at = o.here();
            o.b.extend(&b.data); even(o, 32);
            let n = o.here() - at; o.put(at, n);
            o.put(at + 4, (at as u32).wrapping_neg() as usize);
            o.names.push((at + name_at, at, b.name.clone()));
            o.put(at + num_at, i);
        };
        blocks(&mut o, &self.objs, &spots[10], 0x38, 0x3C);
        for k in 0..4 { blocks(&mut o, &self.arrays[k], &spots[2 + k], 0xC, 0x10); }
        done(o)
    }

    // ---- materials
    /// A material of our own: one picture, tinted by the colours of the points.
    pub fn add_material(&mut self, name: &str, picture: &str, k: &Paint) -> usize {
        let mut d = Block { name: name.into(), data: vec![0; 0x468 + 0x180] };
        let n = d.data.len() as u32;
        d.set(0, n); d.set(0x10, (k.clear == 2) as u32 * 0x8000_0000);
        // one picture, one colour, one step, no bending
        d.data[0x14..0x18].copy_from_slice(&[1, 1, 1, 0]);
        d.set(0x18, if k.both { 0 } else { 2 });
        d.data[0x1C..0x20].copy_from_slice(&[(k.clear != 1) as u8, if k.lit { 0 } else { 0xFF }, if k.fog { 0 } else { 0xFF }, 0]);
        d.set(0x24, u32::MAX); d.set(0x2C, 1); d.set(0x30, 0x418); d.set(0x3C, 0x468);
        d.set(0x1A8, 0xF);
        let one = 1f32.to_bits();
        for i in 0..8 {
            d.set(0x1B0 + i * 20, one); d.set(0x1B4 + i * 20, one);
            let e = 0x250 + i * 52;
            d.set(e, 0xFFFF_0001);
            for r in 0..3 { d.set(e + 4 + (r * 4 + r) * 4, one); }
        }
        let light = if k.lit { 0x703 } else { 0x701 };
        for (at, v) in [(0x3F0, 0x3F), (0x3F4, u32::MAX), (0x3F8, if k.lit { u32::MAX } else { 0xFF }), (0x3FC, light), (0x400, light), (0x404, 0xF), (0x408, 0xFF)] { d.set(at, v); }
        let l = 0x418;
        for (at, v) in [(0x18, k.wrap[0]), (0x1C, k.wrap[1]), (0x20, if k.small { 5 } else { 1 }), (0x24, 1), (0x28, (-1f32).to_bits())] { d.set(l + at, v); }
        let mut q: Vec<u8> = vec![];
        let mut bp = |v: u32| { q.push(0x61); q.extend(v.to_be_bytes()); };
        bp([0xF33F_0000, 0xF33E_0080, 0xF33F_0000][k.clear as usize]);
        bp(if k.clear == 2 { 0x4000_0007 } else { 0x4000_0017 });
        bp(0xFE00_FFE3); bp(if k.clear == 2 { 0x4100_34A1 } else { 0x4100_34A0 }); bp(0x4200_0000);
        q.resize(32, 0);
        let part = |q: &mut Vec<u8>, l: &[u32], end: usize| { for v in l { q.push(0x61); q.extend(v.to_be_bytes()); } q.resize(end, 0); };
        part(&mut q, &[0xE200_0000, 0xE300_0000, 0xE300_0000, 0xE300_0000, 0xE400_0000, 0xE500_0000, 0xE500_0000, 0xE500_0000, 0xE600_0000, 0xE700_0000, 0xE700_0000, 0xE700_0000], 0x60);
        part(&mut q, &(0..8).map(|i| (0xE0 + i) << 24 | 0x80_0000).collect::<Vec<_>>(), 0xA0);
        part(&mut q, &[0x2500_0000, 0x2600_0000], 0xE0);
        q.extend([0x10, 0, 0, 0x10, 0x40, 0, 0, 0x52, 0x80, 0x10, 0, 0, 0x10, 0x50, 0, 0, 0, 0]);
        q.resize(0x180, 0);
        d.data[0x468..].copy_from_slice(&q);
        let shader = shader();
        let s = self.shaders.iter().position(|x| x[8 + 4..] == shader[8 + 4..]).unwrap_or_else(|| { self.shaders.push(shader); self.shaders.len() - 1 });
        self.mats.push(MatBlock { block: d, shader: s, layers: vec![(picture.into(), String::new())] });
        self.mats.len() - 1
    }
    /// The same material under a new name, wearing another picture.
    pub fn copy_material(&mut self, from: usize, name: &str, picture: &str) -> usize {
        let mut m = self.mats[from].clone();
        m.block.name = name.into();
        if let Some(l) = m.layers.first_mut() { l.0 = picture.into(); }
        self.mats.push(m);
        self.mats.len() - 1
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint { /** 0 solid, 1 with holes, 2 glass */ pub clear: u8, pub both: bool, pub lit: bool, pub fog: bool, /** 0 stretch, 1 repeat, 2 mirror */ pub wrap: [u32; 2], pub small: bool }
impl Default for Paint { fn default() -> Self { Self { clear: 0, both: false, lit: false, fog: true, wrap: [1, 1], small: true } } }
/// Picture times point colour, for both colour and see-through.
fn shader() -> Vec<u8> {
    let mut o = vec![0u8; 0x20];
    o[2] = 2; o[0xC] = 1; o[0x10] = 0; o[0x11..0x18].fill(0xFF);
    let mut bp = |l: &[u32], end: usize| { for v in l { o.push(0x61); o.extend(v.to_be_bytes()); } o.resize(end, 0); };
    bp(&[0xFE00_000F, 0xF600_0004, 0xFE00_000F, 0xF700_000E, 0xFE00_000F, 0xF800_0000, 0xFE00_000F, 0xF900_000C, 0xFE00_000F, 0xFA00_0005, 0xFE00_000F, 0xFB00_000D, 0xFE00_000F, 0xFC00_000A, 0xFE00_000F, 0xFD00_000E, 0x27FF_FFFF], 0x80);
    bp(&[0xFEFF_FFF0, 0xF600_38C0, 0x283B_F040, 0xC008_F8AF], 0x94);
    bp(&[], 0x99);
    bp(&[0xC108_F2F0], 0x9E);
    bp(&[], 0xA3);
    bp(&[0x1000_0000], 0x200);
    o
}
/// Different values and their numbers.
#[derive(Default)]
struct Bag { list: Vec<Vec<u32>>, find: HashMap<Vec<u32>, u32> }
impl Bag { fn add(&mut self, v: &[u32]) -> u16 { if let Some(i) = self.find.get(v) { return *i as u16; } let i = self.list.len() as u32; self.list.push(v.to_vec()); self.find.insert(v.to_vec(), i); i as u16 } }
/// A strip can't be longer than the count says; parts overlap by two and keep the winding.
fn long<'a>(s: &'a [&'a Vec<u16>]) -> Vec<Vec<&'a Vec<u16>>> {
    if s.len() <= 60000 { return vec![s.to_vec()]; }
    let mut o = vec![]; let mut i = 0;
    while i + 2 < s.len() { let e = (i + 60000).min(s.len()); o.push(s[i..e].to_vec()); i = e - 2; }
    o
}
/// Joins neighbouring triangles, which takes far less to draw.
fn strips<'a>(tris: &'a [[Vec<u16>; 3]], list: &[usize]) -> (Vec<Vec<&'a Vec<u16>>>, Vec<usize>) {
    let mut edge: HashMap<(&Vec<u16>, &Vec<u16>), Vec<usize>> = HashMap::new();
    for i in list { let t = &tris[*i]; for k in 0..3 { edge.entry((&t[k], &t[(k + 1) % 3])).or_default().push(*i); } }
    let mut done = std::collections::HashSet::<usize>::new();
    let (mut out, mut rest) = (vec![], vec![]);
    for &i in list {
        if done.contains(&i) { continue; }
        let mut best: (Vec<&Vec<u16>>, Vec<usize>) = (vec![], vec![]);
        for k in 0..3 {
            let t = &tris[i];
            let (mut s, mut used) = (vec![&t[k], &t[(k + 1) % 3], &t[(k + 2) % 3]], vec![i]);
            loop {
                let n = s.len();
                // the side the next triangle has to share, in the direction it sees it
                let want = if n % 2 == 1 { (s[n - 1], s[n - 2]) } else { (s[n - 2], s[n - 1]) };
                let Some(j) = edge.get(&want).and_then(|l| l.iter().copied().find(|j| !done.contains(j) && !used.contains(j))) else { break };
                let u = &tris[j];
                let q = (0..3).find(|q| (&u[*q], &u[(*q + 1) % 3]) == want).unwrap();
                s.push(&u[(q + 2) % 3]);
                used.push(j);
                if used.len() > 400 { break; }
            }
            if used.len() > best.1.len() { best = (s, used); }
        }
        done.extend(&best.1);
        if best.1.len() > 1 { out.push(best.0); } else { rest.push(i); }
    }
    (out, rest)
}
