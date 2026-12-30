//! A 3D scene on its way between the outside world and the game: imported, made here, or taken from a model file.
use std::collections::{BTreeMap, HashMap};

use glam::{Mat4, Vec2, Vec3};

use crate::anim::new_picture_with;
use crate::brres::{B, Brres, Res};
use crate::mdl::*;
use crate::tex::{Image, encode};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point { pub pos: Vec3, pub nrm: Vec3, pub uv: Vec2, pub col: [u8; 4], /** Up to four bones and how much each pulls. */ pub bones: [(u16, f32); 4] }
impl Default for Point { fn default() -> Self { Self { pos: Vec3::ZERO, nrm: Vec3::Y, uv: Vec2::ZERO, col: [255; 4], bones: [(0, 0.); 4] } } }
#[derive(Clone, Debug, PartialEq)]
pub struct Mat { pub name: String, pub pic: Option<usize>, pub colour: [f32; 4], pub paint: Paint, /** See-through as the source says; worked out from the picture if not. */ pub clear: Option<u8> }
impl Mat { pub fn plain(name: &str, colour: [f32; 4]) -> Self { Self { name: name.into(), pic: None, colour, paint: Paint::default(), clear: None } } }
#[derive(Clone, Debug, PartialEq)]
pub struct Part { pub name: String, pub mat: usize, pub tris: Vec<[Point; 3]> }
#[derive(Clone, Debug, PartialEq)]
pub struct Joint { pub name: String, pub parent: Option<usize>, pub world: Mat4 }
#[derive(Clone, Debug, Default)]
pub struct Scene { pub mats: Vec<Mat>, pub pics: Vec<(String, Image)>, pub parts: Vec<Part>, pub joints: Vec<Joint>, /** Named places without a shape: Blender's empties. */ pub spots: Vec<(String, Mat4)>, /** Shapes made only of edges, for paths. */ pub lines: Vec<(String, Vec<Vec3>)> }

/// How much picture data one file may bring. The race has little memory left for more.
pub const ROOM: usize = 6 << 20;

impl Scene {
    pub fn tris(&self) -> usize { self.parts.iter().map(|p| p.tris.len()).sum() }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let f = |a: (Vec3, Vec3), p: Vec3| (a.0.min(p), a.1.max(p));
        let (lo, hi) = self.parts.iter().flat_map(|p| p.tris.iter().flatten()).fold((Vec3::MAX, Vec3::MIN), |a, v| f(a, v.pos));
        if lo.x > hi.x { (Vec3::ZERO, Vec3::ZERO) } else { (lo, hi) }
    }
    /// Makes everything bigger or smaller, but no bone: only their distances change.
    pub fn resize(&mut self, k: f32) { self.transform(Mat4::from_scale(Vec3::splat(k))); for j in &mut self.joints { j.world *= Mat4::from_scale(Vec3::splat(1. / k)); } }
    pub fn transform(&mut self, m: Mat4) {
        let n = m.inverse().transpose();
        let flip = m.determinant() < 0.;
        for t in self.parts.iter_mut().flat_map(|p| &mut p.tris) {
            for v in t.iter_mut() { v.pos = m.transform_point3(v.pos); v.nrm = n.transform_vector3(v.nrm).normalize_or(Vec3::Y); }
            if flip { t.swap(1, 2); }
        }
        for j in &mut self.joints { j.world = m * j.world; }
        for s in &mut self.spots { s.1 = m * s.1; }
        for p in self.lines.iter_mut().flat_map(|l| &mut l.1) { *p = m.transform_point3(*p); }
    }
    /// Puts another scene into this one.
    pub fn add(&mut self, o: Scene) {
        let (m, p) = (self.mats.len(), self.pics.len());
        for mut x in o.pics { let n = x.0.clone(); let mut k = 2; while self.pics.iter().any(|y| y.0 == x.0) { x.0 = format!("{n}_{k}"); k += 1; } self.pics.push(x); }
        self.mats.extend(o.mats.into_iter().map(|mut x| { x.pic = x.pic.map(|i| i + p); x }));
        self.parts.extend(o.parts.into_iter().map(|mut x| { x.mat += m; x }));
        self.spots.extend(o.spots); self.lines.extend(o.lines);
    }
    pub fn mat(&mut self, m: Mat) -> usize { self.mats.iter().position(|x| x.name == m.name).unwrap_or_else(|| { self.mats.push(m); self.mats.len() - 1 }) }
    pub fn pic(&mut self, name: &str, i: Image) -> usize { self.pics.iter().position(|x| x.0 == name).unwrap_or_else(|| { self.pics.push((name.into(), i)); self.pics.len() - 1 }) }
    /// Cuts long faces into smaller ones, so light and shade have points to sit on. Neighbours stay joined.
    pub fn finer(&mut self, mut long: f32, most: usize) {
        fn cut(t: [Point; 3], long: f32, o: &mut Vec<[Point; 3]>) {
            let l = |k: usize| t[k].pos.distance_squared(t[(k + 1) % 3].pos);
            let k = (0..3).max_by(|a, b| l(*a).total_cmp(&l(*b)).then(b.cmp(a))).unwrap();
            if l(k) <= long * long { o.push(t); return; }
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let m = Point { pos: (a.pos + b.pos) / 2., nrm: (a.nrm + b.nrm).normalize_or(a.nrm), uv: (a.uv + b.uv) / 2., col: std::array::from_fn(|i| ((a.col[i] as u16 + b.col[i] as u16) / 2) as u8), bones: a.bones };
            cut([a, m, c], long, o); cut([m, b, c], long, o);
        }
        let now: usize = self.parts.iter().map(|p| p.tris.len()).sum();
        loop {
            let parts: Vec<Vec<[Point; 3]>> = self.parts.iter().map(|p| { let mut o = vec![]; for t in &p.tris { cut(*t, long, &mut o); if o.len() > most * 2 { break; } } o }).collect();
            if parts.iter().map(Vec::len).sum::<usize>() <= most.max(now) { for (p, t) in self.parts.iter_mut().zip(parts) { p.tris = t; } return; }
            long *= 1.4;
        }
    }
    /// Takes out the parts for which `f` says yes, as a scene of their own.
    pub fn split(&mut self, f: impl Fn(&Self, &Part) -> bool) -> Scene {
        let yes: Vec<bool> = self.parts.iter().map(|p| f(self, p)).collect();
        let mut o = Scene { mats: self.mats.clone(), pics: self.pics.clone(), joints: self.joints.clone(), ..Default::default() };
        for (p, y) in std::mem::take(&mut self.parts).into_iter().zip(yes) { if y { o.parts.push(p) } else { self.parts.push(p) } }
        o
    }
    /// Flat boxes, walls and so on: a four-cornered face, seen counter-clockwise. The picture repeats every `size` units.
    pub fn quad(&mut self, part: &str, mat: usize, q: [Vec3; 4], uv: [Vec2; 4], col: [u8; 4]) {
        let n = (q[1] - q[0]).cross(q[2] - q[0]);
        let n = if n.length_squared() < 1e-6 { (q[2] - q[0]).cross(q[3] - q[0]) } else { n }.normalize_or(Vec3::Y);
        let v = |i: usize| Point { pos: q[i], nrm: n, uv: uv[i], col, ..Default::default() };
        let t = [[v(0), v(1), v(2)], [v(0), v(2), v(3)]];
        let i = self.part(part, mat);
        self.parts[i].tris.extend(t.into_iter().filter(|t| (t[1].pos - t[0].pos).cross(t[2].pos - t[0].pos).length_squared() > 1e-3));
    }
    pub fn part(&mut self, name: &str, mat: usize) -> usize { self.parts.iter().position(|p| p.name == name && p.mat == mat).unwrap_or_else(|| { self.parts.push(Part { name: name.into(), mat, tris: vec![] }); self.parts.len() - 1 }) }
    /// A box, by its middle and full size, turned by `m`.
    pub fn cube(&mut self, part: &str, mat: usize, m: Mat4, size: Vec3, tile: f32) {
        let h = size / 2.;
        for (n, u, w) in [(Vec3::X, -Vec3::Z, Vec3::Y), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, -Vec3::Z), (-Vec3::Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, -Vec3::X, Vec3::Y)] {
            let (du, dw) = ((u * h).length(), (w * h).length());
            let p = |a: f32, b: f32| m.transform_point3(n * h + u * h * a + w * h * b);
            let t = |a: f32, b: f32| Vec2::new(a * du, -b * dw) * 2. / tile.max(1.) / 2.;
            self.quad(part, mat, [p(-1., -1.), p(1., -1.), p(1., 1.), p(-1., 1.)], [t(-1., -1.), t(1., -1.), t(1., 1.), t(-1., 1.)], [255; 4]);
        }
    }
    /// A round column or, with `top` 0, a cone. Its foot is at the origin of `m`.
    pub fn column(&mut self, part: &str, mat: usize, m: Mat4, foot: f32, top: f32, high: f32, sides: usize, tile: f32) {
        let s = sides.max(3);
        let at = |i: usize, r: f32, y: f32| { let a = i as f32 / s as f32 * std::f32::consts::TAU; m.transform_point3(Vec3::new(a.sin() * r, y, a.cos() * r)) };
        let round = (std::f32::consts::TAU * foot.max(top) / tile.max(1.)).round().max(1.);
        for i in 0..s {
            let (u, w) = (i as f32 / s as f32 * round, (i + 1) as f32 / s as f32 * round);
            let v = high / tile.max(1.);
            self.quad(part, mat, [at(i, foot, 0.), at(i + 1, foot, 0.), at(i + 1, top, high), at(i, top, high)], [Vec2::new(u, 0.), Vec2::new(w, 0.), Vec2::new(w, -v), Vec2::new(u, -v)], [255; 4]);
            let flat = |r: f32, i: usize| { let a = i as f32 / s as f32 * std::f32::consts::TAU; Vec2::new(a.sin(), a.cos()) * r / tile.max(1.) };
            if top > 0. { self.quad(part, mat, [at(0, 0., high), at(i, top, high), at(i + 1, top, high), at(0, 0., high)], [Vec2::ZERO, flat(top, i), flat(top, i + 1), Vec2::ZERO], [255; 4]); }
        }
    }
    /// New normals: flat, or smooth where faces meet at less than `angle` degrees.
    pub fn smooth(&mut self, angle: f32) {
        let key = |p: Vec3| (p * 16.).round().to_array().map(|x| x as i64);
        let limit = angle.to_radians().cos();
        for p in &mut self.parts {
            let face: Vec<Vec3> = p.tris.iter().map(|t| (t[1].pos - t[0].pos).cross(t[2].pos - t[0].pos)).collect();
            let mut near: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
            for (i, t) in p.tris.iter().enumerate() { for v in t { near.entry(key(v.pos)).or_default().push(i); } }
            for (i, t) in p.tris.iter_mut().enumerate() { let me = face[i].normalize_or(Vec3::Y); for v in t { v.nrm = near[&key(v.pos)].iter().map(|j| face[*j]).filter(|f| f.normalize_or(Vec3::Y).dot(me) >= limit).sum::<Vec3>().normalize_or(me); } }
        }
    }

    // ---- to the game
    /// Turns the scene into a model file of its own.
    pub fn brres(&self, model: &str, most: u32) -> Res<Vec<u8>> {
        let mut b = Brres::empty();
        self.put(&mut b, model, most)?;
        Ok(b.bytes)
    }
    /// Puts the scene into a model file in place of the model with this name. Other files stay.
    pub fn put(&self, b: &mut Brres, model: &str, most: u32) -> Res<()> {
        let mut m = Mdl::new(model);
        self.fill(&mut m, b, most, &|_| None)?;
        if m.objs.is_empty() { return Err("There's nothing to see in this model: it has no faces.".into()); }
        b.put(MODELS, model, Some(&m.write()))
    }
    /// Adds materials, pictures and shapes to a model. `bone` says which vertex group a joint belongs to; without joints everything hangs on the first bone.
    pub fn fill(&self, m: &mut Mdl, b: &mut Brres, most: u32, bone: &dyn Fn(usize) -> Option<u16>) -> Res<Vec<usize>> {
        let used: Vec<usize> = (0..self.mats.len()).filter(|i| self.parts.iter().any(|p| p.mat == *i && !p.tris.is_empty())).collect();
        // pictures first, small enough together
        let mut wear: BTreeMap<usize, (String, u8)> = BTreeMap::new();
        let mut pics: Vec<usize> = used.iter().filter_map(|i| self.mats[*i].pic).filter(|p| *p < self.pics.len()).collect();
        pics.sort(); pics.dedup();
        let bits = |c: u8| match c { 2 => 5, _ => 14 };
        let mut most = most.clamp(16, 1024);
        let mut ready: Vec<(usize, Image, u8)>;
        loop {
            ready = pics.iter().map(|p| { let i = self.pics[*p].1.fitted(most); (*p, i.clone(), i.clearness()) }).collect();
            let size: usize = ready.iter().map(|(_, i, c)| (i.w * i.h) as usize * if bits(*c) == 5 { 2 } else { 1 } / if bits(*c) == 5 { 1 } else { 2 } * 4 / 3).sum();
            if size <= ROOM || most <= 64 { break; }
            most /= 2;
        }
        for (p, i, c) in ready {
            let mut name = clean(&self.pics[p].0, 40);
            let n = name.clone(); let mut k = 2;
            // a picture that's already there under this name may belong to something else
            while b.list(PICTURES).any(|f| f.name == name) && !same_picture(b, &name, &i, bits(c)) { name = format!("{n}_{k}"); k += 1; }
            if !b.list(PICTURES).any(|f| f.name == name) { b.put(PICTURES, &name, Some(&new_picture_with(&name, &i, bits(c), true)?))?; }
            wear.insert(p, (name, c));
        }
        if used.iter().any(|i| self.mats[*i].pic.is_none_or(|p| p >= self.pics.len())) && !b.list(PICTURES).any(|f| f.name == "plain_white") {
            b.put(PICTURES, "plain_white", Some(&new_picture_with("plain_white", &Image::plain(8, 8, [255; 4]), 14, false)?))?;
        }
        let mut num = HashMap::new();
        for i in &used {
            let s = &self.mats[*i];
            let (pic, holes) = s.pic.and_then(|p| wear.get(&p)).cloned().unwrap_or(("plain_white".into(), if s.colour[3] < 0.98 { 2 } else { 0 }));
            let mut name = clean(&s.name, 40);
            let n = name.clone(); let mut k = 2;
            while m.mats.iter().any(|x| x.block.name == name) { name = format!("{n}_{k}"); k += 1; }
            let clear = s.clear.unwrap_or(holes);
            num.insert(*i, m.add_material(&name, &pic, &Paint { clear, small: s.pic.is_some(), ..s.paint }));
        }
        // too many separate shapes slow the console down, so small ones of one material go together
        let live: Vec<&Part> = self.parts.iter().filter(|p| !p.tris.is_empty()).collect();
        let mut lots: Vec<(String, usize, Vec<[Point; 3]>)> = vec![];
        for p in &live {
            match lots.iter_mut().find(|l| live.len() > 240 && l.1 == p.mat && l.2.len() < 3000) { Some(l) => l.2.extend(&p.tris), None => lots.push((p.name.clone(), p.mat, p.tris.clone())) }
        }
        let mut made = vec![];
        let mut mixes: Vec<Vec<(u16, f32)>> = vec![];
        let first_mix = m.bones.len() as u16;
        let place = m.world();
        for (name, mat, tris) in &lots {
            let s = &self.mats[*mat];
            let tint = |c: [u8; 4]| std::array::from_fn(|k| (c[k] as f32 * s.colour[k].clamp(0., 1.) + 0.5) as u8);
            for (n, part) in tris.chunks(20000).enumerate() {
                let mut g = Geo { node: Some(0), normals: s.paint.lit, colours: 1, uvs: 1, follow: 0, tris: vec![] };
                let mut corner = |v: &Point| {
                    let mut c = Corner { pos: v.pos, nrm: v.nrm, col: [tint(v.col), [255; 4]], ..Default::default() };
                    c.uv[0] = v.uv.to_array();
                    let mut w: Vec<(u16, f32)> = v.bones.iter().filter(|b| b.1 > 0.004).filter_map(|b| Some((bone(b.0 as usize)?, b.1))).fold(vec![], |mut a, x| { match a.iter_mut().find(|y| y.0 == x.0) { Some(y) => y.1 += x.1, None => a.push(x) } a });
                    let sum: f32 = w.iter().map(|x| x.1).sum();
                    if w.is_empty() { return c; }
                    // coarse steps keep the number of different mixes low
                    for x in &mut w { x.1 = (x.1 / sum * 20.).round() / 20.; }
                    w.retain(|x| x.1 > 0.); w.sort_by_key(|x| x.0);
                    let sum: f32 = w.iter().map(|x| x.1).sum(); for x in &mut w { x.1 /= sum; }
                    if w.len() == 1 { c.node = w[0].0; let b = place[c.node as usize].inverse(); c.pos = b.transform_point3(c.pos); c.nrm = b.transform_vector3(c.nrm).normalize_or(Vec3::Y); }
                    else { c.node = first_mix + mixes.iter().position(|m| *m == w).unwrap_or_else(|| { mixes.push(w); mixes.len() - 1 }) as u16; }
                    c
                };
                // the console sees the front of a face where its corners go clockwise
                g.tris = part.iter().map(|t| [corner(&t[0]), corner(&t[2]), corner(&t[1])]).collect();
                if g.tris.iter().flatten().any(|c| c.node != g.tris[0][0].node) { g.node = None; } else { g.node = Some(g.tris[0][0].node); }
                let name = if n == 0 { clean(name, 48) } else { format!("{}_{n}", clean(name, 44)) };
                let obj = m.set_geo(None, &name, &g)?;
                m.draws.push(Draw { mat: num[mat], obj, bone: 0, priority: 0, see_through: B(&m.mats[num[mat]].block.data).u8(0x10)? & 0x80 != 0 });
                made.push(obj);
            }
        }
        if mixes.len() > 900 { return Err("This model's bones blend in too many different ways. Limit the weights to two bones per point.".into()); }
        if first_mix > 1 { m.set_mixes(&mixes); }
        Ok(made)
    }

    // ---- from the game
    /// The scene inside a model file, to go on with it elsewhere.
    pub fn from_brres(b: &Brres, model: Option<&str>) -> Res<Self> {
        let m = Mdl::read(b, model)?;
        let look = crate::brres::Model::load(b, Some(&m.name), &|_| None)?;
        let mut s = Self::default();
        let world = m.world();
        let mixes = m.mixes();
        s.joints = m.bones.iter().zip(&world).map(|(b, w)| Joint { name: b.block.name.clone(), parent: b.parent, world: *w }).collect();
        for (i, x) in m.mats.iter().enumerate() {
            let pic = x.layers.first().and_then(|l| look.images.get(&l.0).map(|p| s.pic(&l.0, (**p).clone())));
            let l = look.materials[i].layers.first();
            let paint = Paint { clear: 0, both: x.block.data[0x1B] == 0, lit: x.block.data[0x3FE] & 7 > 1, fog: x.block.data[0x1E] == 0, wrap: l.map_or([1, 1], |l| [l.wrap[0], l.wrap[1]]), small: true };
            s.mats.push(Mat { name: x.block.name.clone(), pic, colour: [1.; 4], paint, clear: None });
        }
        for d in &m.draws {
            let g = m.geo(d.obj)?;
            // the picture's own size and place are part of the material
            let l = look.materials[d.mat].layers.first();
            let rows = l.map_or([[1., 0., 0., 0.], [0., 1., 0., 0.]], |_| look.layer_rows(d.mat, 0, 0.));
            let put = |c: &Corner| {
                let bone = m.nodes.get(c.node as usize).copied().unwrap_or(0);
                let (at, bones) = if bone >= 0 { (world[bone as usize], [(bone as u16, 1.), (0, 0.), (0, 0.), (0, 0.)]) } else {
                    let mut w = [(0u16, 0f32); 4];
                    let mut l: Vec<_> = mixes.get(&c.node).into_iter().flatten().filter_map(|(n, w)| Some((*m.nodes.get(*n as usize)? as u16, *w))).collect();
                    l.sort_by(|a, b| b.1.total_cmp(&a.1)); for (a, b) in w.iter_mut().zip(l) { *a = b; }
                    (Mat4::IDENTITY, w)
                };
                let u = c.uv[0];
                Point { pos: at.transform_point3(c.pos), nrm: at.transform_vector3(c.nrm).normalize_or(Vec3::Y), uv: Vec2::from(rows.map(|r| r[0] * u[0] + r[1] * u[1] + r[2] + r[3])), col: if g.colours > 0 { c.col[0] } else { [255; 4] }, bones }
            };
            s.parts.push(Part { name: m.objs[d.obj].name.clone(), mat: d.mat, tris: g.tris.iter().map(|t| [put(&t[0]), put(&t[2]), put(&t[1])]).collect() });
        }
        Ok(s)
    }
}
fn same_picture(b: &Brres, name: &str, i: &Image, fmt: u32) -> bool {
    let Some(t) = b.textures().into_iter().find(|t| t.name == name) else { return false };
    if (t.w, t.h, t.format) != (i.w as usize, i.h as usize, fmt) { return false; }
    let Ok(d) = encode(fmt, i) else { return false };
    let Some(f) = b.list(PICTURES).find(|f| f.name == name) else { return false };
    let at = f.at + B(&b.bytes).u32(f.at + 0x10).unwrap_or(0) as usize;
    b.bytes.get(at..at + d.len()) == Some(&d[..])
}
/// Names the game's tools and lists can live with.
pub fn clean(s: &str, most: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || "_-.$".contains(c) { c } else { '_' }).take(most).collect();
    if t.is_empty() { "part".into() } else { t }
}
impl Brres {
    /// A model file with nothing in it yet.
    pub fn empty() -> Self {
        let mut o = b"bres\xFE\xFF\0\0".to_vec();
        o.extend(64u32.to_be_bytes()); o.extend([0, 16, 0, 1]);
        o.extend(b"root"); o.extend(0x20u32.to_be_bytes()); o.extend(0x18u32.to_be_bytes()); o.extend([0; 4]);
        o.extend([0xFF, 0xFF]); o.resize(64, 0);
        Self::parse(&o).expect("an empty file reads")
    }
    /// What a file inside is made of, byte for byte.
    pub fn part(&self, folder: &str, name: &str) -> Option<&[u8]> { let f = self.list(folder).find(|f| f.name == name)?; self.bytes.get(f.at..f.at + f.len) }
}
