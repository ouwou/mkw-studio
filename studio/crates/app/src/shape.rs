//! Changing the shape of a track: its model, the ground karts drive on, and the race points on top, all together.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use mkw_formats::{archive::Archive, kcl, kmp::*};
use mkw_models::{anim::Anims, art, brres::Brres, mdl::{Corner, Draw, Geo, MODELS, Mdl, Paint, bare_shader}, scene::{Mat, Point, Scene}};
use rayon::prelude::*;

use crate::course::{Course, Pick, load_model};
use crate::maker;

pub mod more;
pub mod kit;
pub mod track;

type Res<T> = Result<T, String>;
type Tri = [Vec3; 3];
#[derive(Clone, Copy, Debug)]
pub struct Face { pub obj: u32, pub tri: u32, pub piece: u32, pub p: Tri }
/// One model of the track, taken apart into faces in the track's own space.
pub struct Mesh { pub file: String, bres: Brres, pub mdl: Mdl, geos: Vec<Geo>, place: Vec<Mat4>, pub faces: Vec<Face>, /** Material of every object. */ pub mat: Vec<Option<usize>>, pub pieces: u32, of: Arc<Archive> }
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Move { /** Units to the right, up and towards the viewer. */ pub by: Vec3, /** Degrees about the three axes. */ pub turn: Vec3, pub size: Vec3 }
impl Default for Move { fn default() -> Self { Self { by: Vec3::ZERO, turn: Vec3::ZERO, size: Vec3::ONE } } }
impl Move { pub fn about(&self, c: Vec3) -> Mat4 { crate::course::turn(c + self.by, self.turn, self.size) * Mat4::from_translation(-c) } }
/// What takes part in a change.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct With { pub model: bool, pub ground: bool, pub race: bool, /** Everything closer than this is pulled along, less the further away. */ pub soft: f32 }
impl Default for With { fn default() -> Self { Self { model: true, ground: true, race: true, soft: 0. } } }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen { pub faces: BTreeSet<u32>, pub ground: BTreeSet<u32>, /** Single corners by their place: whatever meets there moves together. */ pub corners: Vec<Vec3> }
impl Chosen { pub fn is_empty(&self) -> bool { self.faces.is_empty() && self.ground.is_empty() && self.corners.is_empty() } }

pub fn mesh(c: &Course, file: &str) -> Res<Mesh> {
    let bres = Brres::parse(c.doc.files.get(file).ok_or("This model isn't in the track.")?)?;
    let mdl = Mdl::read(&bres, None)?;
    let world = mdl.world();
    let place: Vec<Mat4> = mdl.nodes.iter().map(|b| usize::try_from(*b).ok().and_then(|b| world.get(b)).copied().unwrap_or(Mat4::IDENTITY)).collect();
    let geos: Vec<Geo> = (0..mdl.objs.len()).into_par_iter().map(|i| mdl.geo(i)).collect::<Res<_>>()?;
    let mut faces = vec![]; let mut pieces = 0;
    for (o, g) in geos.iter().enumerate() {
        // faces that share a corner belong together
        let mut spots: HashMap<[i32; 3], u32> = HashMap::new();
        let mut up: Vec<u32> = vec![];
        fn root(up: &mut [u32], mut i: u32) -> u32 { while up[i as usize] != i { up[i as usize] = up[up[i as usize] as usize]; i = up[i as usize]; } i }
        let at: Vec<(Tri, u32)> = g.tris.iter().map(|t| {
            let p = t.map(|v| place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY).transform_point3(v.pos));
            let k = p.map(|q| *spots.entry((q * 2.).round().as_ivec3().to_array()).or_insert_with(|| { up.push(up.len() as u32); up.len() as u32 - 1 }));
            for j in 1..3 { let (a, b) = (root(&mut up, k[0]), root(&mut up, k[j])); up[a.max(b) as usize] = a.min(b); }
            (p, k[0])
        }).collect();
        let mut name: HashMap<u32, u32> = HashMap::new();
        for (t, (p, k)) in at.into_iter().enumerate() { let r = root(&mut up, k); let piece = *name.entry(r).or_insert_with(|| { pieces += 1; pieces - 1 }); faces.push(Face { obj: o as u32, tri: t as u32, piece, p }); }
    }
    let mat = (0..mdl.objs.len()).map(|o| mdl.draws.iter().find(|d| d.obj == o).map(|d| d.mat)).collect();
    Ok(Mesh { file: file.into(), bres, mdl, geos, place, faces, mat, pieces, of: c.doc.files.clone() })
}
impl Mesh {
    /// False once the track's files changed since this was read.
    pub fn fresh(&self, c: &Course) -> bool { Arc::ptr_eq(&self.of, &c.doc.files) }
    pub fn mat_name(&self, obj: u32) -> &str { self.mat[obj as usize].map_or("", |m| &self.mdl.mats[m].block.name) }
    pub fn piece(&self, p: u32) -> impl Iterator<Item = u32> + '_ { self.faces.iter().enumerate().filter(move |f| f.1.piece == p).map(|f| f.0 as u32) }
    pub fn of_mat(&self, m: usize) -> impl Iterator<Item = u32> + '_ { self.faces.iter().enumerate().filter(move |f| self.mat[f.1.obj as usize] == Some(m)).map(|f| f.0 as u32) }
    pub fn hit(&self, o: Vec3, d: Vec3, roof: f32) -> Option<(f32, u32)> { self.faces.par_iter().enumerate().filter_map(|(i, f)| Some((crate::view::hit(o, d, f.p)?, i as u32))).filter(|(t, _)| (o + d * *t).y < roof).min_by(|a, b| a.0.total_cmp(&b.0)) }
    /// Cuts faces near a brush finer, then moves every corner up and tints it as `f` answers. True if anything changed.
    pub fn bend(&mut self, near: &(dyn Fn(Vec3, Vec3) -> bool + Sync), long: f32, f: &(dyn Fn(Vec3) -> (f32, f32) + Sync), tint: [u8; 3]) -> Res<bool> {
        let place = &self.place; let new: Vec<Option<Geo>> = self.geos.par_iter().map(|g| {
            let at = |v: &Corner| place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); let mut l = vec![]; let mut any = false;
            for t in &g.tris { let p = [0, 1, 2].map(|k| at(&t[k]).transform_point3(t[k].pos)); if !(near(p[0], p[1]) || near(p[1], p[2]) || near(p[2], p[0])) { l.push(*t); continue; } let from = l.len(); if t.iter().any(|v| v.node != t[0].node) { l.push(*t); } else { let m = at(&t[0]); finer(*t, &|v| m.transform_point3(v.pos), &between, near, long, &mut l); }
                for t in &mut l[from..] { for v in t.iter_mut() { let m = at(v); let p = m.transform_point3(v.pos); let (up, paint) = f(p); if paint > 0. && g.colours > 0 { any = true; for k in 0..3 { v.col[0][k] = (v.col[0][k] as f32 + (tint[k] as f32 - v.col[0][k] as f32) * paint).round() as u8; } } if up == 0. { continue; } any = true;
                    // the slope of the change turns the light along
                    let e = 8.; let slope = |d: Vec3| (f(p + d * e).0 - f(p - d * e).0) / (2. * e); let n = m.transform_vector3(v.nrm); let n = n - vec3(slope(Vec3::X), 0., slope(Vec3::Z)) * n.y; let back = m.inverse(); v.pos = back.transform_point3(p + Vec3::Y * up); v.nrm = back.transform_vector3(n).normalize_or(v.nrm); } } }
            any.then(|| Geo { tris: l, ..g.clone() })
        }).collect();
        let mut any = false; for (o, g) in new.into_iter().enumerate() { if let Some(g) = g { any = true; let n = self.mdl.objs[o].name.clone(); self.mdl.set_geo(Some(o), &n, &g)?; self.geos[o] = g; } } Ok(any)
    }
    pub fn save(mut self, c: &mut Course) -> Res<()> {
        self.mdl.tidy();
        let made = self.mdl.write();
        self.bres.put(MODELS, &self.mdl.name.clone(), Some(&made))?;
        Arc::make_mut(&mut c.doc.files).set(&self.file, self.bres.bytes);
        let m = load_model(&c.doc.files, &self.file)?;
        c.models.insert(self.file, m);
        Ok(())
    }
}
pub fn bounds(m: &Mesh, c: &Course, s: &Chosen) -> Option<(Vec3, Vec3)> {
    let f = s.faces.iter().filter_map(|i| m.faces.get(*i as usize)).map(|f| f.p); let g = s.ground.iter().filter_map(|i| c.tris.get(*i as usize)).copied();
    f.chain(g).flatten().chain(s.corners.iter().copied()).fold(None, |a: Option<(Vec3, Vec3)>, p| Some(a.map_or((p, p), |a| (a.0.min(p), a.1.max(p)))))
}
/// Distance from a point to a triangle.
fn far(p: Vec3, t: &Tri) -> f32 {
    let [a, b, c] = *t; let n = (b - a).cross(c - a); let l = n.length_squared();
    if l > 1e-6 { let inside = |a: Vec3, b: Vec3| (b - a).cross(p - a).dot(n) >= 0.; if inside(a, b) && inside(b, c) && inside(c, a) { return (p - a).dot(n).abs() / l.sqrt(); } }
    let edge = |a: Vec3, b: Vec3| { let d = b - a; let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.); p.distance(a + d * t) };
    edge(a, b).min(edge(b, c)).min(edge(c, a))
}
struct Near { find: HashMap<[i32; 3], Vec<u32>>, tris: Vec<Tri>, size: f32 }
impl Near {
    fn new(tris: Vec<Tri>, size: f32) -> Self {
        let mut find: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, t) in tris.iter().enumerate() { let (lo, hi) = (t[0].min(t[1]).min(t[2]) - size * 0.2, t[0].max(t[1]).max(t[2]) + size * 0.2); let (a, b) = ((lo / size).floor().as_ivec3(), (hi / size).floor().as_ivec3()); for x in a.x..=b.x { for y in a.y..=b.y { for z in a.z..=b.z { find.entry([x, y, z]).or_default().push(i as u32); } } } }
        Self { find, tris, size }
    }
    fn within(&self, p: Vec3, d: f32) -> bool { self.find.get(&(p / self.size).floor().as_ivec3().to_array()).is_some_and(|l| l.iter().any(|i| far(p, &self.tris[*i as usize]) <= d)) }
}
/// The solid ground that belongs to these faces: every triangle that lies on them.
pub fn under(m: &Mesh, c: &Course, faces: &BTreeSet<u32>) -> BTreeSet<u32> {
    if faces.is_empty() { return BTreeSet::new(); }
    let near = Near::new(faces.iter().map(|i| m.faces[*i as usize].p).collect(), 600.);
    c.tris.par_iter().enumerate().filter(|(_, t)| { let mid = (t[0] + t[1] + t[2]) / 3.; near.within(mid, 70.) && t.iter().all(|p| near.within(p.lerp(mid, 0.12), 90.)) }).map(|x| x.0 as u32).collect()
}
/// Ground of one kind that hangs together with this triangle.
pub fn ground_piece(c: &Course, i: u32) -> BTreeSet<u32> {
    let k = |p: Vec3| (p / 2.).round().as_ivec3().to_array(); let f = c.flags[i as usize] & 31;
    let mut at: HashMap<[i32; 3], Vec<u32>> = HashMap::new(); for (j, t) in c.tris.iter().enumerate().filter(|x| c.flags[x.0] & 31 == f) { for p in t { at.entry(k(*p)).or_default().push(j as u32); } }
    let mut out = BTreeSet::from([i]); let mut todo = vec![i];
    while let Some(j) = todo.pop() { for p in c.tris[j as usize] { for n in at.remove(&k(p)).unwrap_or_default() { if out.insert(n) { todo.push(n); } } } }
    out
}
fn between(a: &Corner, b: &Corner) -> Corner { let c = |a: [u8; 4], b: [u8; 4]| std::array::from_fn(|k| ((a[k] as u16 + b[k] as u16) / 2) as u8); Corner { pos: (a.pos + b.pos) / 2., nrm: (a.nrm + b.nrm).normalize_or(a.nrm), col: [c(a.col[0], b.col[0]), c(a.col[1], b.col[1])], uv: std::array::from_fn(|i| std::array::from_fn(|k| (a.uv[i][k] + b.uv[i][k]) / 2.)), node: a.node } }
fn weight(d: f32, soft: f32) -> f32 { let x = 1. - (d / soft).clamp(0., 1.); x * x * (3. - 2. * x) }
/// How much every point goes along: fully if it's chosen, less further away.
struct Pull { own: Vec<Vec3>, soft: f32, corners: Vec<Vec3> }
impl Pull {
    fn new(m: &Mesh, c: &Course, s: &Chosen, soft: f32) -> Self {
        let mut own: Vec<Vec3> = if soft > 0. { s.faces.iter().flat_map(|i| m.faces[*i as usize].p).chain(s.ground.iter().flat_map(|i| c.tris[*i as usize])).collect() } else { vec![] };
        if soft > 0. { own.extend(&s.corners); } own.sort_by(|a, b| a.x.total_cmp(&b.x)); own.dedup(); let mut corners = s.corners.clone(); corners.sort_by(|a, b| a.x.total_cmp(&b.x)); Self { own, soft, corners }
    }
    /// True if a line comes close enough to be bent.
    fn near(&self, a: Vec3, b: Vec3) -> bool { let r = self.soft; let (lo, hi) = (a.min(b) - r, a.max(b) + r); let d = b - a; let l = d.length_squared().max(1e-6); let i = self.own.partition_point(|q| q.x < lo.x); self.own[i..].iter().take_while(|q| q.x <= hi.x).any(|q| { let t = ((*q - a).dot(d) / l).clamp(0., 1.); q.distance_squared(a + d * t) < r * r }) }
    fn at(&self, p: Vec3) -> f32 {
        // the ground may lie a little beside what is seen
        let r = 12.; let a = self.corners.partition_point(|q| q.x < p.x - r); if self.corners[a..].iter().take_while(|q| q.x <= p.x + r).any(|q| q.distance_squared(p) < r * r) { return 1.; }
        if self.soft <= 0. { return 0.; }
        let a = self.own.partition_point(|q| q.x < p.x - self.soft); let mut best = self.soft * self.soft;
        for q in &self.own[a..] { if q.x > p.x + self.soft { break; } best = best.min(q.distance_squared(p)); }
        weight(best.sqrt(), self.soft)
    }
}
/// Cuts faces near a pull finer, so the land bends instead of tilting in big plates.
pub fn finer<T: Copy>(t: [T; 3], pos: &dyn Fn(&T) -> Vec3, mid: &dyn Fn(&T, &T) -> T, near: &dyn Fn(Vec3, Vec3) -> bool, long: f32, o: &mut Vec<[T; 3]>) { cut(t, pos, mid, near, long, o, 48); }
fn cut<T: Copy>(t: [T; 3], pos: &dyn Fn(&T) -> Vec3, mid: &dyn Fn(&T, &T) -> T, near: &dyn Fn(Vec3, Vec3) -> bool, long: f32, o: &mut Vec<[T; 3]>, deep: u32) {
    let p = [pos(&t[0]), pos(&t[1]), pos(&t[2])];
    // a corner that isn't a place can be halved forever
    if deep == 0 || o.len() > 2_000_000 || !p.iter().all(|p| p.is_finite()) { o.push(t); return; }
    let k = (0..3).filter(|k| { let (a, b) = (p[*k], p[(k + 1) % 3]); a.distance(b) > long && near(a, b) }).max_by(|a, b| p[*a].distance_squared(p[(a + 1) % 3]).total_cmp(&p[*b].distance_squared(p[(b + 1) % 3])));
    let Some(k) = k else { o.push(t); return };
    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]); let m = mid(&a, &b);
    cut([a, m, c], pos, mid, near, long, o, deep - 1); cut([m, b, c], pos, mid, near, long, o, deep - 1);
}
pub fn ground_of(c: &Course) -> Vec<([[f32; 3]; 3], u16)> { c.tris.iter().zip(&c.flags).map(|(t, f)| (t.map(|p| p.to_array()), *f)).collect() }
/// Puts new ground into the track. Answers where each triangle went.
pub fn set_ground(c: &mut Course, t: &[([[f32; 3]; 3], u16)]) -> Res<Vec<Option<usize>>> {
    if t.is_empty() { return Err("The track would have no ground left. Keep at least one solid piece.".into()); }
    let b = kcl::build(t)?;
    c.doc.kcl = Arc::new(b.bytes); c.collision()?;
    Ok(b.at)
}
/// Runs a change as one step; if it can't be done, nothing is changed.
pub fn step<T>(c: &mut Course, name: String, f: impl FnOnce(&mut Course) -> Res<T>) -> Res<T> {
    let old = c.doc.clone(); let models = c.models.clone();
    c.mark(name);
    let r = f(c);
    if r.is_err() { c.doc = old; c.models = models; c.undo.pop(); _ = c.collision(); c.saved = false; }
    r
}
/// Finds faces again after the model was written anew.
fn again(c: &Course, file: &str, was: &[(u32, Vec3)], ground: BTreeSet<u32>) -> Res<(Mesh, Chosen)> {
    let m = mesh(c, file)?;
    let mut find: HashMap<[i32; 3], Vec<(u32, u32)>> = HashMap::new();
    for (i, f) in m.faces.iter().enumerate() { find.entry(((f.p[0] + f.p[1] + f.p[2]) / 3. / 16.).round().as_ivec3().to_array()).or_default().push((f.obj, i as u32)); }
    let mid = |i: u32| { let f = &m.faces[i as usize]; (f.p[0] + f.p[1] + f.p[2]) / 3. };
    let faces = was.iter().flat_map(|(o, p)| { let k = (*p / 16.).round().as_ivec3(); let mut l = vec![]; for x in -1..=1 { for y in -1..=1 { for z in -1..=1 { for (b, i) in find.get(&[k.x + x, k.y + y, k.z + z]).into_iter().flatten() { if b == o && mid(*i).distance(*p) < 2. { l.push(*i); } } } } } l }).collect();
    Ok((m, Chosen { faces, ground, ..Default::default() }))
}
/// Moves, turns and stretches what is chosen, about its own middle.
pub fn change(c: &mut Course, m: Mesh, s: &Chosen, by: &Move, w: &With, what: &str) -> Res<(Mesh, Chosen)> {
    let (lo, hi) = bounds(&m, c, s).ok_or("Nothing is chosen.")?; let mid = (lo + hi) / 2.;
    if by.size.abs().min_element() < 0.001 { return Err("A size of 0 would flatten it to nothing.".into()); }
    let go = by.about(mid); let file = m.file.clone();
    let flip = go.determinant() < 0.;
    step(c, what.into(), |c| {
        let mut m = m;
        let pull = Pull::new(&m, c, s, w.soft);
        let long = (w.soft / 5.).max(250.);
        let race = if w.race { riders(&m, c, s, &pull) } else { vec![] };
        let mut corners = s.corners.clone(); let mut was: Vec<(u32, Vec3)> = s.faces.iter().map(|i| { let f = &m.faces[*i as usize]; (f.obj, (f.p[0] + f.p[1] + f.p[2]) / 3.) }).collect();
        if w.model {
            let turn = go.inverse().transpose();
            let chosen: Vec<BTreeSet<u32>> = { let mut l = vec![BTreeSet::new(); m.geos.len()]; for i in &s.faces { let f = &m.faces[*i as usize]; l[f.obj as usize].insert(f.tri); } l };
            // corners at the same place move together, or the faces would tear apart
            let place = &m.place;
            let new: Vec<Option<Geo>> = m.geos.par_iter().zip(&chosen).map(|(g, on)| {
                if on.is_empty() && w.soft <= 0. && s.corners.is_empty() { return None; }
                let mut g = g.clone(); let mut any = false;
                let mut full = vec![];
                if w.soft > 0. {
                    let mut l = vec![];
                    for (i, t) in g.tris.iter().enumerate() {
                        let on = on.contains(&(i as u32));
                        if on || t.iter().any(|v| v.node != t[0].node) { l.push(*t); } else { let at = place.get(t[0].node as usize).copied().unwrap_or(Mat4::IDENTITY); finer(*t, &|v| at.transform_point3(v.pos), &between, &|a, b| pull.near(a, b), long, &mut l); }
                        full.resize(l.len(), on);
                    }
                    g.tris = l;
                } else { full = (0..g.tris.len()).map(|i| on.contains(&(i as u32))).collect(); }
                for (i, t) in g.tris.iter_mut().enumerate() {
                    let full = full[i]; let mut moved = false;
                    for v in t.iter_mut() {
                        let at = place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); let p = at.transform_point3(v.pos);
                        let k = if full { 1. } else { pull.at(p) };
                        if k <= 0. { continue; }
                        let back = at.inverse(); moved = true;
                        v.pos = back.transform_point3(p.lerp(go.transform_point3(p), k));
                        let n = at.transform_vector3(v.nrm); v.nrm = back.transform_vector3(n.lerp(turn.transform_vector3(n).normalize_or(n), k)).normalize_or(v.nrm);
                    }
                    if full && flip { t.swap(1, 2); }
                    any |= moved;
                }
                any.then_some(g)
            }).collect();
            for (o, g) in new.into_iter().enumerate() { if let Some(g) = g { keep_geo(&mut m, o, g)?; } }
            for f in &mut was { f.1 = go.transform_point3(f.1); } corners = corners.iter().map(|p| go.transform_point3(*p)).collect();
            m.save(c)?;
        }
        let mut ground = s.ground.clone();
        if w.ground && (!s.ground.is_empty() || w.soft > 0. || !s.corners.is_empty()) {
            let mut t = ground_of(c); let mut own: Vec<Option<usize>> = (0..t.len()).map(|i| s.ground.contains(&(i as u32)).then_some(i)).collect();
            if w.soft > 0. {
                let mut l = vec![]; let mut o = vec![];
                for (i, (q, f)) in t.iter().enumerate() { let q = q.map(Vec3::from); if own[i].is_some() { l.push((q, *f)); } else { let mut n = vec![]; finer(q, &|v| *v, &|a, b| (*a + *b) / 2., &|a, b| pull.near(a, b), long, &mut n); l.extend(n.into_iter().map(|q| (q, *f))); } o.resize(l.len(), own[i]); }
                t = l.into_iter().map(|(q, f)| (q.map(|p| p.to_array()), f)).collect(); own = o;
            }
            t.par_iter_mut().enumerate().for_each(|(i, t)| { let full = own[i].is_some(); for p in &mut t.0 { let q = Vec3::from(*p); let k = if full { 1. } else { pull.at(q) }; if k > 0. { *p = q.lerp(go.transform_point3(q), k).to_array(); } } if full && flip { t.0.swap(1, 2); } });
            let at = set_ground(c, &t)?;
            ground = own.iter().zip(&at).filter(|x| x.0.is_some()).filter_map(|x| *x.1).map(|i| i as u32).collect();
        }
        for (p, k) in race { if let Some(at) = c.pos(p) { c.shift(p, (go.transform_point3(at) - at) * k); } if k >= 1. && by.turn.y != 0. { let at = match &p.tag { b"GOBJ" => 20, b"KTPT" | b"JGPT" => 16, _ => continue }; if let Some(r) = c.doc.kmp.rows_mut(&p.tag).get_mut(p.row) { let y = get_f32(r, at); set_f32(r, at, (y + by.turn.y + 540.).rem_euclid(360.) - 180.); } } }
        again(c, &file, &was, ground).map(|(m, on)| (m, Chosen { corners, ..on }))
    })
}
/// Race points and objects that stand on what is chosen, and how much they go along.
fn riders(m: &Mesh, c: &Course, s: &Chosen, pull: &Pull) -> Vec<(Pick, f32)> {
    let mut out = vec![];
    let under = |p: Vec3| -> f32 {
        let o = p + Vec3::Y * 60.; let mut best: Option<(f32, f32)> = None;
        let mut see = |t: &Tri, on: bool| if let Some(d) = crate::view::hit(o, Vec3::NEG_Y, *t) && d < 1500. && best.is_none_or(|b| d < b.0 - 30. || (on && d < b.0 + 30.)) { best = Some((d, on as u8 as f32)); };
        for (i, t) in c.tris.iter().enumerate() { see(t, s.ground.contains(&(i as u32))); }
        if s.ground.is_empty() { for i in &s.faces { see(&m.faces[*i as usize].p, true); } }
        match best { Some((_, 1.)) => 1., _ => pull.at(p) }
    };
    for t in [*b"GOBJ", *b"KTPT", *b"CKPT", *b"JGPT", *b"ENPT", *b"ITPT", *b"CNPT", *b"MSPT", *b"POTI"] { for p in c.picks(t) { if &t == b"CKPT" && p.pt == 2 { continue; } if let Some(at) = c.pos(p) { let k = under(at); if k > 0. { out.push((p, k)); } } } }
    out
}
/// Puts a changed shape back. One with more corners than the game can count is kept in parts.
fn keep_geo(m: &mut Mesh, o: usize, mut g: Geo) -> Res<()> {
    let n = m.mdl.objs[o].name.clone();
    if g.tris.len() > 20_000 { let d: Vec<Draw> = m.mdl.draws.iter().filter(|d| d.obj == o).copied().collect(); let rest = g.tris.split_off(20_000); for l in rest.chunks(20_000) { let id = m.mdl.set_geo(None, &new_name(&m.mdl, &n), &Geo { tris: l.to_vec(), ..g.clone() })?; m.mdl.draws.extend(d.iter().map(|d| Draw { obj: id, ..*d })); } }
    m.mdl.set_geo(Some(o), &n, &g)?; m.geos[o] = g; Ok(())
}
fn with_faces(m: &Mesh, s: &Chosen) -> BTreeMap<u32, BTreeSet<u32>> { let mut l: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new(); for i in &s.faces { let f = &m.faces[*i as usize]; l.entry(f.obj).or_default().insert(f.tri); } l }
fn new_name(m: &Mdl, n: &str) -> String { let stem = n.split("_new").next().unwrap_or(n).to_owned(); (1..).map(|k| format!("{stem}_new{k}")).find(|n| !m.objs.iter().any(|o| o.name == *n)).unwrap() }
/// A second one of everything chosen, moved by `by`. The copy is chosen afterwards.
pub fn copy(c: &mut Course, m: Mesh, s: &Chosen, by: &Move, w: &With) -> Res<(Mesh, Chosen)> {
    let (lo, hi) = bounds(&m, c, s).ok_or("Nothing is chosen.")?; let go = by.about((lo + hi) / 2.); let file = m.file.clone(); let flip = go.determinant() < 0.;
    step(c, "copy a piece".into(), |c| {
        let mut m = m; let mut was = vec![]; let turn = go.inverse().transpose();
        if w.model {
            for (o, on) in with_faces(&m, s) {
                let old = &m.geos[o as usize]; let mut g = Geo { tris: old.tris.iter().enumerate().filter(|t| on.contains(&(t.0 as u32))).map(|t| *t.1).collect(), ..old.clone() };
                let name = new_name(&m.mdl, &m.mdl.objs[o as usize].name); let id = m.mdl.objs.len() as u32;
                for t in &mut g.tris {
                    let mut mid = Vec3::ZERO;
                    for v in t.iter_mut() { let at = m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); let p = go.transform_point3(at.transform_point3(v.pos)); mid += p / 3.; let back = at.inverse(); v.pos = back.transform_point3(p); v.nrm = back.transform_vector3(turn.transform_vector3(at.transform_vector3(v.nrm))).normalize_or(v.nrm); }
                    if flip { t.swap(1, 2); } was.push((id, mid));
                }
                let id = m.mdl.set_geo(None, &name, &g)?; let d: Vec<Draw> = m.mdl.draws.iter().filter(|d| d.obj == o as usize).copied().collect(); m.mdl.draws.extend(d.into_iter().map(|d| Draw { obj: id, ..d }));
            }
            m.save(c)?;
        }
        let mut ground = BTreeSet::new();
        if w.ground && !s.ground.is_empty() {
            let mut t = ground_of(c); let n = t.len();
            for i in &s.ground { let (mut q, f) = t[*i as usize]; for p in &mut q { *p = go.transform_point3(Vec3::from(*p)).to_array(); } if flip { q.swap(1, 2); } t.push((q, f)); }
            ground = set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect();
        }
        again(c, &file, &was, ground)
    })
}
pub fn delete(c: &mut Course, m: Mesh, s: &Chosen, w: &With) -> Res<Mesh> {
    if s.is_empty() { return Err("Nothing is chosen.".into()); }
    let file = m.file.clone();
    step(c, "delete a piece".into(), |c| {
        let mut m = m;
        if w.model && !s.faces.is_empty() {
            let mut gone = vec![];
            for (o, on) in with_faces(&m, s) {
                let g = &mut m.geos[o as usize]; let mut i = 0; g.tris.retain(|_| { i += 1; !on.contains(&(i - 1)) });
                if g.tris.is_empty() { gone.push(o as usize); } else { let n = m.mdl.objs[o as usize].name.clone(); m.mdl.set_geo(Some(o as usize), &n, &m.geos[o as usize])?; }
            }
            if gone.len() == m.mdl.objs.len() { return Err("This would delete the whole model. Leave at least one piece, or put in another model on the Files page.".into()); }
            m.mdl.remove_objs(&gone); m.save(c)?;
        }
        if w.ground && !s.ground.is_empty() { let t: Vec<_> = ground_of(c).into_iter().enumerate().filter(|t| !s.ground.contains(&(t.0 as u32))).map(|t| t.1).collect(); set_ground(c, &t)?; }
        mesh(c, &file)
    })
}
/// An object that goes along with a piece: its row, its route, when it shows, and the files it needs.
#[derive(Clone)]
struct Along { row: Vec<u8>, way: Option<Vec<u8>>, when: Option<mkw_formats::cond::When> }
/// A piece on its way from one track to another: shapes, materials and pictures as they are, and the ground karts drive on. It stands on the zero point.
#[derive(Clone)]
pub struct Held { /** Kinds of objects made for the track it's from. */ kinds: Vec<crate::kinds::Packed>, shapes: Vec<(String, Geo, Draw)>, pub mats: Vec<mkw_models::mdl::MatBlock>, shaders: Vec<Vec<u8>>, from: Arc<Brres>, moves: Anims, pub ground: Vec<([[f32; 3]; 3], u16)>, things: Vec<Along>, files: BTreeMap<String, Vec<u8>> }
impl Held { pub fn things(&self) -> usize { self.things.len() } pub fn faces(&self) -> usize { self.shapes.iter().map(|s| s.1.tris.len()).sum() } }
pub const PICTURES: &str = "Textures(NW4R)";
const PALETTES: &str = "Palettes(NW4R)";
pub fn lift(c: &Course, file: &str, s: &Chosen) -> Res<Held> {
    let m = mesh(c, file)?; let (lo, hi) = bounds(&m, c, s).ok_or("Nothing is chosen.")?; let to = Mat4::from_translation(-((lo + hi) / 2.).with_y(lo.y)); let (mut shapes, mut worn) = (vec![], vec![]);
    for (o, on) in with_faces(&m, s) {
        let old = &m.geos[o as usize]; let mut g = Geo { tris: old.tris.iter().enumerate().filter(|t| on.contains(&(t.0 as u32))).map(|t| *t.1).collect(), node: Some(0), follow: 0, ..old.clone() };
        for v in g.tris.iter_mut().flatten() { let at = to * m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); v.pos = at.transform_point3(v.pos); v.nrm = at.transform_vector3(v.nrm).normalize_or(v.nrm); v.node = 0; }
        for d in m.mdl.draws.iter().filter(|d| d.obj == o as usize) { let k = worn.iter().position(|w| *w == d.mat).unwrap_or_else(|| { worn.push(d.mat); worn.len() - 1 }); shapes.push((m.mdl.objs[o as usize].name.clone(), g.clone(), Draw { mat: k, bone: 0, ..*d })); }
    }
    let mats: Vec<_> = worn.iter().enumerate().map(|(k, i)| { let mut x = m.mdl.mats[*i].clone(); x.shader = k; x }).collect(); let shaders = worn.iter().map(|i| m.mdl.shaders[m.mdl.mats[*i].shader].clone()).collect();
    let ground = ground_of(c).into_iter().enumerate().filter(|t| s.ground.contains(&(t.0 as u32))).map(|(_, (t, f))| (t.map(|p| to.transform_point3(p.into()).to_array()), f)).collect();
    let mut files = BTreeMap::new(); let rows = c.doc.kmp.rows(b"GOBJ"); let pull = Pull::new(&m, c, s, 0.);
    let things = riders(&m, c, s, &pull).into_iter().filter(|p| &p.0.tag == b"GOBJ" && p.1 >= 1.).filter_map(|p| {
        let mut row = rows.get(p.0.row)?.clone(); if mkw_formats::cond::is_question(&row) { return None; } let at = to.transform_point3(Vec3::from(get_vec(&row, 4))); set_vec(&mut row, 4, at.into());
        let way = c.doc.kmp.rows(b"POTI").get(get_u16(&row, 40) as usize).cloned().map(|mut w| { for k in 0..(w.len() - 4) / 16 { let p: Vec3 = get_vec(&w, 4 + k * 16).into(); set_vec(&mut w, 4 + k * 16, to.transform_point3(p).into()); } w });
        for f in mkw_formats::objects::get(get_u16(&row, 0) & 0x3FF).iter().flat_map(|o| &o.files) { if let Some(b) = c.doc.files.get(f) { files.insert(f.clone(), b.to_vec()); } } Some(Along { row, way, when: mkw_formats::cond::read(rows, p.0.row) })
    }).collect();
    let mut kinds: Vec<crate::kinds::Packed> = vec![]; let _: &Vec<Along> = &things; for t in &things { let id = get_u16(&t.row, 0) & 0x3FF; if !kinds.iter().any(|k| k.kind.id == id) { kinds.extend(crate::kinds::pack(&c.doc.files, id)); } }
    Ok(Held { kinds, shapes, mats, shaders, moves: Anims::load(&m.bres, &m.mdl.name), from: Arc::new(m.bres), ground, things, files })
}
/// Puts a piece from another track in.
pub fn put(c: &mut Course, m: Mesh, h: &Held, at: Mat4) -> Res<(Mesh, Chosen)> {
    let file = m.file.clone(); let flip = at.determinant() < 0.;
    step(c, "put in a piece".into(), |c| {
        let mut m = m; let mut faces = vec![];
        if !h.shapes.is_empty() {
            // pictures that are here already are used, others come along, under another name if theirs is taken
            let mut names: BTreeMap<(&str, String), String> = BTreeMap::new(); let mut bring = |bres: &mut Brres, folder: &'static str, n: &String| -> Res<String> {
                if n.is_empty() || !h.from.list(folder).any(|f| f.name == *n) { return Ok(n.clone()); } if let Some(x) = names.get(&(folder, n.clone())) { return Ok(x.clone()); }
                let mut new = n.clone(); let mut k = 2; while bres.list(folder).any(|f| f.name == new) && !bres.same_as(folder, &new, &h.from, n) { new = format!("{n}_{k}"); k += 1; }
                if !bres.list(folder).any(|f| f.name == new) { let made = h.from.as_it_is(folder, n, &new).ok_or("A picture of the copied piece is damaged.")?; bres.put(folder, &new, Some(&made))?; } names.insert((folder, n.clone()), new.clone()); Ok(new)
            };
            let mut to = vec![]; let old = Anims::load(&m.bres, &m.mdl.name); let mut moves = old.clone();
            for x in &h.mats {
                let mut x = x.clone(); for l in &mut x.layers { *l = (bring(&mut m.bres, PICTURES, &l.0)?, bring(&mut m.bres, PALETTES, &l.1)?); }
                let n = x.block.name.clone(); let mut mine = h.moves.of(&n, &n); for s in mine.swaps.iter_mut().flat_map(|s| &mut s.tracks).flat_map(|t| &mut t.steps) { (s.1, s.2) = (bring(&mut m.bres, PICTURES, &s.1)?, bring(&mut m.bres, PALETTES, &s.2)?); }
                // the very same material may be here already, from an earlier piece
                if let Some(i) = m.mdl.mats.iter().position(|y| (y.block.name == n || y.block.name.strip_prefix(&format!("{n}_")).is_some_and(|k| k.parse::<u32>().is_ok())) && y.layers == x.layers && y.bare() == x.bare() && bare_shader(&m.mdl.shaders[y.shader]) == bare_shader(&h.shaders[x.shader]) && moves.of(&y.block.name, &n) == mine) { to.push(i); continue; }
                let mut k = 2; while m.mdl.mats.iter().any(|y| y.block.name == x.block.name) { x.block.name = format!("{n}_{k}"); k += 1; } m.mdl.shaders.push(h.shaders[x.shader].clone()); x.shader = m.mdl.shaders.len() - 1; mine = mine.of(&n, &x.block.name); moves.take(&m.mdl.name, &x.block.name, &mine); to.push(m.mdl.mats.len()); m.mdl.mats.push(x);
            }
            // everything hangs on the first bone
            let root = m.place.first().copied().unwrap_or(Mat4::IDENTITY).inverse(); let go = root * at; let turn = go.inverse().transpose();
            for (n, g, d) in &h.shapes {
                let mut g = g.clone(); for t in &mut g.tris { for v in t.iter_mut() { v.pos = go.transform_point3(v.pos); v.nrm = turn.transform_vector3(v.nrm).normalize_or(v.nrm); } if flip { t.swap(1, 2); } }
                let name = new_name(&m.mdl, n); let id = m.mdl.set_geo(None, &name, &g)?; faces.push(name); m.mdl.draws.push(Draw { mat: to[d.mat], obj: id, ..*d });
            }
            moves.save(&old, &mut m.bres)?;
            m.save(c)?;
        }
        let mut ground = BTreeSet::new();
        if !h.ground.is_empty() { let mut t = ground_of(c); let n = t.len(); t.extend(h.ground.iter().map(|(t, f)| { let mut t = t.map(|p| at.transform_point3(p.into()).to_array()); if flip { t.swap(1, 2); } (t, *f) })); ground = set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect(); }
        if !h.things.is_empty() {
            let mut new = false; for (n, b) in &h.files { if c.doc.files.get(n).is_none() { Arc::make_mut(&mut c.doc.files).set(n, b.clone()); new = true; } } let f = at.transform_vector3(Vec3::Z); let (yaw, size) = (f.x.atan2(f.z).to_degrees(), f.length());
            let mut ids = BTreeMap::new(); for k in &h.kinds { ids.insert(k.kind.id, crate::kinds::give(Arc::make_mut(&mut c.doc.files), k)?); } crate::kinds::know(Some(&c.doc.files));
            for t in &h.things {
                let mut r = t.row.clone(); if let Some(id) = ids.get(&(get_u16(&r, 0) & 0x3FF)) { set_u16(&mut r, 0, *id); } let p = at.transform_point3(get_vec(&r, 4).into()); set_vec(&mut r, 4, p.into()); let y = get_f32(&r, 20); set_f32(&mut r, 20, y + yaw); let s: Vec3 = get_vec(&r, 28).into(); set_vec(&mut r, 28, (s * size).into()); if t.when.is_some() { let v = get_u16(&r, 58); set_u16(&mut r, 58, v & 0xFFF); set_u16(&mut r, 2, 0); }
                if let Some(mut w) = t.way.clone() { for k in 0..(w.len() - 4) / 16 { let p: Vec3 = get_vec(&w, 4 + k * 16).into(); set_vec(&mut w, 4 + k * 16, at.transform_point3(p).into()); } let l = c.doc.kmp.rows_mut(b"POTI"); l.push(w); let n = l.len() - 1; set_u16(&mut r, 40, n as u16); } else { set_u16(&mut r, 40, 0xFFFF); }
                let l = c.doc.kmp.rows_mut(b"GOBJ"); l.push(r); let i = l.len() - 1; if t.when.is_some() { mkw_formats::cond::write(l, i, t.when.as_ref())?; }
            }
            if new { c.reload_models(); }
        }
        let m = mesh(c, &file)?; let faces = (0..m.faces.len() as u32).filter(|i| faces.contains(&m.mdl.objs[m.faces[*i as usize].obj as usize].name)).collect(); Ok((m, Chosen { faces, ground, ..Default::default() }))
    })
}
/// Makes the chosen faces solid with this surface, or takes their ground away.
pub fn make_solid(c: &mut Course, m: &Mesh, s: &Chosen, flag: Option<u16>) -> Res<BTreeSet<u32>> {
    if s.is_empty() { return Err("Nothing is chosen.".into()); }
    step(c, flag.map_or("make a piece not solid".into(), |f| format!("make a piece solid: {}", kcl::SURFACES[(f & 31) as usize].0.to_lowercase())), |c| {
        // ground that's there already only gets the new surface
        if let Some(f) = flag && !s.ground.is_empty() { let b = Arc::make_mut(&mut c.doc.kcl); for i in &s.ground { let n = c.flags[*i as usize] & !0x20FF | f; kcl::set_flag(b, *i as usize, n)?; c.flags[*i as usize] = n; } return Ok(s.ground.clone()); }
        let mut t: Vec<_> = ground_of(c).into_iter().enumerate().filter(|t| !s.ground.contains(&(t.0 as u32))).map(|t| t.1).collect(); let n = t.len();
        // the model shows its front where corners go clockwise, the ground the other way
        if let Some(f) = flag { t.extend(s.faces.iter().map(|i| { let p = m.faces[*i as usize].p; ([p[0], p[2], p[1]].map(|v| v.to_array()), f) })); }
        Ok(set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect())
    })
}
/// Gives the chosen faces another material of the same model.
pub fn dress(c: &mut Course, m: Mesh, s: &Chosen, mat: usize) -> Res<(Mesh, Chosen)> {
    if s.faces.is_empty() { return Err("Nothing is chosen.".into()); }
    let file = m.file.clone(); let name = m.mdl.mats.get(mat).ok_or("There's no such material.")?.block.name.clone();
    step(c, format!("material {name}"), |c| {
        let mut m = m; let mut was = vec![]; let mut gone = vec![];
        // the material may need more picture coordinates than these faces have
        let like = m.mdl.draws.iter().find(|d| d.mat == mat).copied(); let (uvs, colours) = like.map_or((1, 1), |d| (m.geos[d.obj].uvs, m.geos[d.obj].colours));
        let parts = with_faces(&m, s); let cut: u32 = parts.iter().filter(|(o, on)| on.len() == m.geos[**o as usize].tris.len()).count() as u32;
        for (o, on) in parts {
            let old = &mut m.geos[o as usize];
            let mut g = Geo { tris: vec![], uvs: old.uvs.max(uvs), colours: old.colours.max(colours), ..old.clone() };
            let mut i = 0; let have = old.uvs; old.tris.retain(|t| { i += 1; if on.contains(&(i - 1)) { let mut t = *t; for v in &mut t { for k in have..uvs { v.uv[k] = v.uv[0]; } } g.tris.push(t); false } else { true } });
            let id = m.mdl.objs.len() as u32;
            for t in &g.tris { was.push((id, t.iter().map(|v| m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY).transform_point3(v.pos)).sum::<Vec3>() / 3.)); }
            let n = new_name(&m.mdl, &m.mdl.objs[o as usize].name); m.mdl.set_geo(None, &n, &g)?;
            let d = m.mdl.draws.iter().find(|d| d.obj == o as usize).copied();
            m.mdl.draws.push(Draw { mat, obj: id as usize, bone: d.map_or(0, |d| d.bone), priority: like.map_or(0, |d| d.priority), see_through: like.is_some_and(|d| d.see_through) });
            if m.geos[o as usize].tris.is_empty() { gone.push(o as usize); } else { let n = m.mdl.objs[o as usize].name.clone(); m.mdl.set_geo(Some(o as usize), &n, &m.geos[o as usize])?; }
        }
        m.mdl.remove_objs(&gone); for w in &mut was { w.0 -= cut; }
        m.save(c)?;
        again(c, &file, &was, s.ground.clone())
    })
}
/// Puts a 3D scene into the track, standing at `at`. Its solid parts become ground.
pub fn add(c: &mut Course, m: Mesh, mut s: Scene, at: Mat4, solid: &maker::Order, what: &str) -> Res<(Mesh, Chosen)> {
    s.transform(at); let new = maker::solid(&s, solid).0; s.parts.retain(|p| !s.mats[p.mat].name.starts_with("collision_"));
    insert(c, m, s, new, format!("add {what}"))
}
fn insert(c: &mut Course, m: Mesh, mut s: Scene, new: Vec<([[f32; 3]; 3], u16)>, step_name: String) -> Res<(Mesh, Chosen)> {
    let file = m.file.clone();
    step(c, step_name, |c| {
        let mut m = m;
        // everything hangs on the first bone
        if let Some(b) = m.place.first().filter(|b| **b != Mat4::IDENTITY) { s.transform(b.inverse()); }
        let made = if s.parts.is_empty() { Default::default() } else { let made = s.fill(&mut m.mdl, &mut m.bres, 256, &|_| None)?; m.save(c)?; made };
        let mut ground = BTreeSet::new();
        if !new.is_empty() { let mut t = ground_of(c); let n = t.len(); t.extend(new); ground = set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect(); }
        let m = mesh(c, &file)?;
        let faces = (0..m.faces.len() as u32).filter(|i| made.contains(&(m.faces[*i as usize].obj as usize))).collect();
        Ok((m, Chosen { faces, ground, ..Default::default() }))
    })
}
pub const BLOCKS: [(&str, &str); 18] = [("Room", "Four walls, a floor and a roof, with a way through from front to back"), ("Box", "A plain block: a platform, a house, a wall"), ("Floor", "A flat piece of road or land"), ("Ramp", "Goes up towards the back"), ("Wall", "Thin and tall"), ("Pillar", "Round and tall"), ("Half pipe", "A gutter karts can ride up"), ("Tunnel", "An arch to drive through"), ("Ring", "A flat ring of road"), ("Hill", "A soft round hill"), ("Stairs", "Steps up towards the back, with a smooth ground to drive on"), ("Bend", "A quarter turn of road to the left"), ("Spiral", "A road that winds up once around"), ("Cone", "Round, with a point"), ("Ball", "Round all over"), ("Roof", "Two slopes that meet on top"), ("Bowl", "A round dip with a high rim"), ("Arch", "A gate to drive through, with two feet")];
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Block { pub kind: String, /** Width, height and length. */ pub size: Vec3, /** One of the painted pictures. */ pub look: String, /** Surface number, or -1 for something karts pass through. */ pub surface: i32 }
impl Default for Block { fn default() -> Self { Self { kind: "Box".into(), size: vec3(2000., 1000., 2000.), look: "asphalt".into(), surface: 0 } } }
/// A simple shape standing on the origin.
pub fn block(b: &Block) -> Res<(Scene, maker::Order)> {
    let look = art::KINDS.iter().find(|k| **k == b.look).ok_or_else(|| format!("There's no picture called {}. Use one of: {}", b.look, art::KINDS.join(", ")))?;
    let mut s = Scene::default();
    let pic = s.pic(look, art::picture(look, 1).ok_or("This picture is missing.")?);
    let kind = BLOCKS.iter().find(|k| k.0.eq_ignore_ascii_case(&b.kind)).ok_or_else(|| format!("There's no shape called {}. Use one of: {}", b.kind, BLOCKS.map(|b| b.0).join(", ")))?.0;
    let both = matches!(kind, "Half pipe" | "Tunnel");
    let m = s.mat(Mat { pic: Some(pic), paint: Paint { both, ..Default::default() }, ..Mat::plain(&format!("{look}_{}", kind.replace(' ', "").to_lowercase()), [1.; 4]) });
    let (z, h) = (b.size.max(Vec3::ONE), b.size.max(Vec3::ONE) / 2.); let tile = 900.;
    // a sheet bent along its width
    let mut sheet = |across: &[Vec2], ends: [f32; 2], inside: bool| {
        let mut gone = 0.; let i = s.part("piece", m);
        for w in across.windows(2) {
            let l = w[0].distance(w[1]); let n = ((ends[1] - ends[0]) / 1500.).ceil().max(1.) as usize;
            for k in 0..n { let (a, b) = (ends[0] + (ends[1] - ends[0]) * k as f32 / n as f32, ends[0] + (ends[1] - ends[0]) * (k + 1) as f32 / n as f32);
                let q = [(w[0], a, gone), (w[0], b, gone), (w[1], b, gone + l), (w[1], a, gone + l)].map(|(p, z, u)| (vec3(p.x, p.y, z), vec2(u, z) / tile)); let mut c = q.map(|(p, uv)| Point { pos: p, uv, ..Default::default() }); if inside { c.swap(1, 3); }
                let nrm = (c[1].pos - c[0].pos).cross(c[2].pos - c[0].pos).normalize_or(Vec3::Y); for v in &mut c { v.nrm = nrm; } s.parts[i].tris.extend([[c[0], c[1], c[2]], [c[0], c[2], c[3]]]); }
            gone += l;
        }
    };
    let arc = |a: f32, b: f32, n: usize, r: Vec2, up: f32| -> Vec<Vec2> { (0..=n).map(|k| { let t = (a + (b - a) * k as f32 / n as f32).to_radians(); vec2(t.cos() * r.x, up + t.sin() * r.y) }).collect() };
    match kind {
        "Box" => s.cube("piece", m, Mat4::from_translation(Vec3::Y * h.y), z, tile),
        "Room" => { let t = 120f32; let door = (z.x * 0.4).max(900.).min(z.x - t * 2.); let top = (z.y * 0.55).max(600.).min(z.y - t * 2.); let mut wall = |c: Vec3, d: Vec3| s.cube("piece", m, Mat4::from_translation(c), d, tile);
            wall(vec3(0., t / 2., 0.), vec3(z.x, t, z.z)); wall(vec3(0., z.y - t / 2., 0.), vec3(z.x, t, z.z)); for d in [-1., 1.] { wall(vec3(d * (h.x - t / 2.), h.y, 0.), vec3(t, z.y - t * 2., z.z)); let side = (z.x - t * 2. - door) / 2.; for e in [-1., 1.] { wall(vec3(e * (door / 2. + side / 2.), h.y, d * (h.z - t / 2.)), vec3(side, z.y - t * 2., t)); } wall(vec3(0., t + top + (z.y - t * 2. - top) / 2., d * (h.z - t / 2.)), vec3(door, z.y - t * 2. - top, t)); } }
        "Wall" => s.cube("piece", m, Mat4::from_translation(Vec3::Y * h.y), vec3(z.x, z.y, z.z.min(200.)), tile),
        "Floor" => sheet(&[vec2(-h.x, 0.), vec2(h.x, 0.)], [-h.z, h.z], false),
        "Half pipe" => sheet(&arc(-180., 0., 14, vec2(h.x, z.y), z.y), [-h.z, h.z], false),
        "Tunnel" => sheet(&arc(0., 180., 14, vec2(h.x, z.y), 0.), [-h.z, h.z], false),
        "Pillar" => s.column("piece", m, Mat4::IDENTITY, h.x, h.x, z.y, 14, tile),
        "Ramp" => {
            let v = |x: f32, y: f32, zz: f32| vec3(x * h.x, y * z.y, zz * h.z); let uv = |a: f32, b: f32| [vec2(0., 0.), vec2(a, 0.), vec2(a, b), vec2(0., b)].map(|u| u / tile); let slope = (z.y * z.y + z.z * z.z).sqrt();
            s.quad("piece", m, [v(-1., 0., 1.), v(1., 0., 1.), v(1., 1., -1.), v(-1., 1., -1.)], uv(z.x, slope), [255; 4]);
            s.quad("piece", m, [v(1., 0., -1.), v(-1., 0., -1.), v(-1., 1., -1.), v(1., 1., -1.)], uv(z.x, z.y), [215, 215, 215, 255]);
            for (k, q) in [(1., [v(1., 0., 1.), v(1., 0., -1.), v(1., 1., -1.), v(1., 1., -1.)]), (-1., [v(-1., 0., -1.), v(-1., 0., 1.), v(-1., 1., -1.), v(-1., 1., -1.)])] { _ = k; s.quad("piece", m, q, q.map(|p| vec2(p.z, -p.y) / tile), [200, 200, 200, 255]); }
        }
        "Ring" => { let n = 40; let w = (h.x * 0.3).min(1500.); for k in 0..n { let a = |k: usize| (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); let (p, q) = (a(k), a(k + 1)); let at = |t: (f32, f32), o: f32| vec3(t.0 * (h.x - o), 0., t.1 * (h.z - o)); let l = h.x * std::f32::consts::TAU / n as f32; s.quad("piece", m, [at(p, 0.), at(q, 0.), at(q, w), at(p, w)], [vec2(0., k as f32 * l), vec2(0., (k + 1) as f32 * l), vec2(w, (k + 1) as f32 * l), vec2(w, k as f32 * l)].map(|u| u / tile), [255; 4]); } }
        "Stairs" => {
            let n = (z.y / 150.).round().clamp(2., 60.) as usize; let (up, deep) = (z.y / n as f32, z.z / n as f32);
            for i in 0..n { let (y, b) = (i as f32 * up, h.z - i as f32 * deep); s.quad("piece", m, [vec3(-h.x, y, b), vec3(h.x, y, b), vec3(h.x, y + up, b), vec3(-h.x, y + up, b)], [vec2(0., 0.), vec2(z.x, 0.), vec2(z.x, up), vec2(0., up)].map(|u| u / tile), [205, 205, 205, 255]); s.quad("piece", m, [vec3(-h.x, y + up, b), vec3(h.x, y + up, b), vec3(h.x, y + up, b - deep), vec3(-h.x, y + up, b - deep)], [vec2(0., 0.), vec2(z.x, 0.), vec2(z.x, deep), vec2(0., deep)].map(|u| u / tile), [255; 4]);
                for d in [1., -1.] { let mut q = [vec3(d * h.x, 0., b), vec3(d * h.x, 0., b - deep), vec3(d * h.x, y + up, b - deep), vec3(d * h.x, y + up, b)]; if d < 0. { q.reverse(); } s.quad("piece", m, q, q.map(|p| vec2(p.z, -p.y) / tile), [215, 215, 215, 255]); } }
            s.quad("piece", m, [vec3(h.x, 0., -h.z), vec3(-h.x, 0., -h.z), vec3(-h.x, z.y, -h.z), vec3(h.x, z.y, -h.z)], [vec2(0., 0.), vec2(z.x, 0.), vec2(z.x, z.y), vec2(0., z.y)].map(|u| u / tile), [215, 215, 215, 255]);
        }
        "Bend" | "Spiral" => {
            // the inner side is a third of the width away from the middle
            let (n, turns, up) = if kind == "Bend" { (16, 0.25, 0.) } else { (64, 1., z.y) }; let (far, close) = if kind == "Bend" { (z.x, z.x * 0.35) } else { (h.x, h.x * 0.45) }; let deep = if kind == "Bend" { z.z / z.x } else { z.z / z.x };
            let at = |i: usize, r: f32| { let t = i as f32 / n as f32; let (b, a) = (t * turns * std::f32::consts::TAU).sin_cos(); vec3(a * r, t * up, -b * r * deep) }; let slab = 120f32.min(z.y); let low = |p: Vec3| p - Vec3::Y * if kind == "Bend" { 0. } else { slab }; let l = far * turns * std::f32::consts::TAU / n as f32;
            for i in 0..n { let (a, b, c, d) = (at(i, close), at(i, far), at(i + 1, far), at(i + 1, close)); let v = i as f32 * l; s.quad("piece", m, [a, b, c, d], [vec2(0., v), vec2(far - close, v), vec2(far - close, v + l), vec2(0., v + l)].map(|u| u / tile), [255; 4]); if kind == "Spiral" { for q in [[low(b), low(c), c, b], [low(d), low(a), a, d], [low(b), low(a), low(d), low(c)]] { s.quad("piece", m, q, [vec2(0., 0.), vec2(l, 0.), vec2(l, slab), vec2(0., slab)].map(|u| u / tile), [195, 195, 195, 255]); } } }
        }
        "Cone" => s.column("piece", m, Mat4::from_scale(vec3(1., 1., z.z / z.x)), h.x, 1., z.y, 20, tile),
        "Ball" => { let (n, k) = (20, 10); let at = |i: usize, j: usize| { let (a, b) = (i as f32 / n as f32 * std::f32::consts::TAU, (j as f32 / k as f32 - 0.5) * std::f32::consts::PI); vec3(a.sin() * b.cos() * h.x, h.y + b.sin() * h.y, a.cos() * b.cos() * h.z) }; for i in 0..n { for j in 0..k { s.quad("piece", m, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| vec2((i + a) as f32 / n as f32 * h.x * 6., -((j + b) as f32) / k as f32 * h.y * 3.) / tile), [255; 4]); } } }
        "Roof" => {
            let top = |zz: f32| vec3(0., z.y, zz); let slope = (h.x * h.x + z.y * z.y).sqrt(); let uv = [vec2(0., 0.), vec2(z.z, 0.), vec2(z.z, -slope), vec2(0., -slope)].map(|u| u / tile);
            s.quad("piece", m, [vec3(h.x, 0., h.z), vec3(h.x, 0., -h.z), top(-h.z), top(h.z)], uv, [255; 4]); s.quad("piece", m, [vec3(-h.x, 0., -h.z), vec3(-h.x, 0., h.z), top(h.z), top(-h.z)], uv, [235, 235, 235, 255]);
            for d in [1., -1.] { let q = [vec3(-h.x * d, 0., h.z * d), vec3(h.x * d, 0., h.z * d), top(h.z * d), top(h.z * d)]; s.quad("piece", m, q, q.map(|p| vec2(p.x, -p.y) / tile), [205, 205, 205, 255]); }
        }
        "Bowl" => { let (n, k) = (32, 10); let at = |i: usize, j: usize| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let r = j as f32 / k as f32; vec3(a.sin() * r * h.x, r * r * z.y, a.cos() * r * h.z) }; for i in 0..n { for j in 0..k { let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]; s.quad("piece", m, q, q.map(|p| vec2(p.x, p.z) / tile), [255; 4]); } } }
        "Arch" => { let foot = (z.x * 0.12).clamp(60., 600.); for d in [-1., 1.] { s.cube("piece", m, Mat4::from_translation(vec3(d * (h.x - foot / 2.), h.y, 0.)), vec3(foot, z.y, z.z), tile); } let beam = (z.y * 0.2).clamp(60., 700.); s.cube("piece", m, Mat4::from_translation(vec3(0., z.y - beam / 2., 0.)), vec3(z.x - foot * 2., beam, z.z), tile); }
        _ => { let n = 16; let at = |x: usize, y: usize| { let (u, v) = (x as f32 / n as f32 * 2. - 1., y as f32 / n as f32 * 2. - 1.); vec3(u * h.x, weight((u * u + v * v).sqrt(), 1.) * z.y, v * h.z) }; for x in 0..n { for y in 0..n { let q = [at(x, y), at(x, y + 1), at(x + 1, y + 1), at(x + 1, y)]; s.quad("piece", m, q, q.map(|p| vec2(p.x, p.z) / tile), [255; 4]); } } }
    }
    let mut o = maker::Order { surfaces: s.mats.iter().map(|m| (m.name.clone(), b.surface)).collect(), ..Default::default() };
    // steps would stop every wheel: karts feel a slope instead
    if kind == "Stairs" && b.surface >= 0 { o.surfaces.insert(s.mats[m].name.clone(), maker::NOTHING); let g = s.mat(Mat::plain("collision_stairs", [1.; 4])); o.surfaces.insert("collision_stairs".into(), b.surface); let v = |x: f32, y: f32, zz: f32| vec3(x * h.x, y * z.y, zz * h.z); let uv = [Vec2::ZERO; 4]; for q in [[v(-1., 0., 1.), v(1., 0., 1.), v(1., 1., -1.), v(-1., 1., -1.)], [v(1., 0., -1.), v(-1., 0., -1.), v(-1., 1., -1.), v(1., 1., -1.)], [v(1., 0., 1.), v(1., 0., -1.), v(1., 1., -1.), v(1., 1., -1.)], [v(-1., 0., -1.), v(-1., 0., 1.), v(-1., 1., -1.), v(-1., 1., -1.)]] { s.quad("collision_stairs", g, q, uv, [255; 4]); } }
    Ok((s, o))
}
/// Draws the small map anew from the ground.
pub fn redraw_map(c: &mut Course) -> Res<()> {
    let g = ground_of(c);
    step(c, "redraw the small map".into(), |c| { let b = maker::minimap(&g, false)?; Arc::make_mut(&mut c.doc.files).set("map_model.brres", b); let m = load_model(&c.doc.files, "map_model.brres")?; c.models.insert("map_model.brres".into(), m); Ok(()) })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Course {
        let (s, o) = block(&Block { kind: "Floor".into(), size: vec3(9000., 1., 9000.), ..Default::default() }).unwrap();
        let mut a = Archive::default(); let mut b = Brres::empty(); s.put(&mut b, "course", 256).unwrap();
        a.set("course_model.brres", b.bytes); a.set("course.kcl", kcl::build(&maker::solid(&s, &o).0).unwrap().bytes);
        let mut k = Kmp::new(); k.rows_mut(b"GOBJ").push(maker::object(101, vec3(100., 150., 100.), Vec3::ZERO)); a.set("course.kmp", k.write());
        Course::from_file("t", std::path::Path::new(""), a).unwrap()
    }
    #[test]
    fn pieces_can_be_added_moved_copied_and_deleted() {
        let mut c = track();
        let first = c.bytes();
        for (kind, _) in BLOCKS {
            let (s, o) = block(&Block { kind: kind.into(), ..Default::default() }).unwrap();
            let m = mesh(&c, "course_model.brres").unwrap(); let (floor, solid) = (m.faces.len(), c.tris.len());
            let (m, on) = add(&mut c, m, s, Mat4::from_translation(vec3(20000., 500., 0.)), &o, kind).unwrap();
            assert!(!on.faces.is_empty() && !on.ground.is_empty(), "{kind}");
            if kind != "Stairs" { assert_eq!(under(&m, &c, &on.faces).len(), on.ground.len(), "{kind}"); }
            let was = bounds(&m, &c, &on).unwrap(); let n = on.faces.len();
            let (m, on) = change(&mut c, m, &on, &Move { by: vec3(0., 1000., 300.), turn: vec3(0., 90., 0.), ..Default::default() }, &With::default(), "move").unwrap();
            let now = bounds(&m, &c, &on).unwrap();
            assert_eq!(on.faces.len(), n, "{kind}"); assert!(((now.0 + now.1) / 2. - (was.0 + was.1) / 2.).distance(vec3(0., 1000., 300.)) < 3., "{kind} {was:?} {now:?}");
            let (m, twin) = copy(&mut c, m, &on, &Move { by: vec3(6000., 0., 0.), size: vec3(-1., 1., 1.), ..Default::default() }, &With::default()).unwrap();
            assert_eq!(twin.faces.len(), n, "{kind}"); assert_eq!(twin.ground.len(), on.ground.len(), "{kind}");
            let (m, twin) = dress(&mut c, m, &twin, 0).unwrap(); assert_eq!(twin.faces.len(), n, "{kind}");
            delete(&mut c, m, &twin, &With::default()).unwrap();
            for _ in 0..5 { c.step(true); }
            let m = mesh(&c, "course_model.brres").unwrap(); assert_eq!((m.faces.len(), c.tris.len()), (floor, solid));
        }
        assert_eq!(c.bytes(), first);
    }
    #[test]
    fn a_piece_goes_to_another_track() {
        let (mut a, mut b) = (track(), track());
        let (s, o) = block(&Block { kind: "Arch".into(), surface: 3, ..Default::default() }).unwrap(); let m = mesh(&a, "course_model.brres").unwrap(); let (m, on) = add(&mut a, m, s, Mat4::from_translation(vec3(900., 40., -300.)), &o, "arch").unwrap(); let was = bounds(&m, &a, &on).unwrap();
        let h = lift(&a, "course_model.brres", &on).unwrap(); assert_eq!((h.faces(), h.ground.len()), (on.faces.len(), on.ground.len())); assert!(h.mats.len() < m.mdl.mats.len() || m.mdl.mats.len() == 1);
        let m = mesh(&b, "course_model.brres").unwrap(); let n = m.faces.len(); let (m, twin) = put(&mut b, m, &h, Mat4::from_translation(vec3(5000., 100., 0.))).unwrap(); let now = bounds(&m, &b, &twin).unwrap();
        assert_eq!((twin.faces.len(), twin.ground.len(), m.faces.len()), (on.faces.len(), on.ground.len(), n + on.faces.len())); assert!(((now.1 - now.0) - (was.1 - was.0)).length() < 3.); assert!((now.0.y - 100.).abs() < 2.);
        let kinds = |c: &Course, s: &Chosen| { let mut l: Vec<u16> = s.ground.iter().map(|i| c.flags[*i as usize]).collect(); l.sort(); l }; assert_eq!(kinds(&a, &on), kinds(&b, &twin));
    }
    /// Everything of a real course into another one: looks, pictures and movements arrive as they were.
    #[test]
    fn pieces_of_real_courses_arrive_as_they_were() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course"); if !dir.exists() { return; } let file = "course_model.brres"; let mut moving = 0;
        for (from, to) in [("water_course", "farm_course"), ("volcano_course", "castle_course"), ("rainbow_course", "boardcross_course")] {
            let open = |n: &str| Course::open(&dir.join(format!("{n}.szs"))).unwrap(); let (a, mut b) = (open(from), open(to));
            let m = mesh(&a, file).unwrap(); let theirs = Anims::load(&m.bres, &m.mdl.name); let sheet = |m: &Mesh, i: usize| { let x = m.mdl.matter(i).unwrap(); let t = m.bres.textures(); x.sheets.iter().map(|s| t.iter().find(|t| t.name == s.picture).map(|t| m.bres.image(t, &s.palette).unwrap().rgba)).collect::<Vec<_>>() };
            let mut l: Vec<usize> = (0..m.mdl.mats.len()).filter(|i| m.of_mat(*i).next().is_some()).collect(); l.sort_by_key(|i| theirs.slide_of(&m.mdl.mats[*i].block.name).is_none() && theirs.swap_of(&m.mdl.mats[*i].block.name).is_none() && theirs.tint_of(&m.mdl.mats[*i].block.name).is_none()); l.truncate(12);
            let on = Chosen { faces: l.iter().flat_map(|i| m.of_mat(*i)).collect(), ..Default::default() }; let h = lift(&a, file, &on).unwrap(); let mut size = 0;
            for turn in 0..2 {
                let t = mesh(&b, file).unwrap(); let before = t.mdl.mats.len(); let (t, twin) = put(&mut b, t, &h, Mat4::from_translation(vec3(0., 9000., 0.))).unwrap(); assert_eq!(twin.faces.len(), on.faces.len(), "{from}"); let ours = Anims::load(&t.bres, &t.mdl.name);
                if turn == 1 { assert_eq!(t.mdl.mats.len(), before, "{from}: a second time nothing new is needed"); assert!(b.doc.files.get(file).unwrap().len() < size + size / 2); continue; } size = b.doc.files.get(file).unwrap().len();
                for (k, x) in h.mats.iter().enumerate() {
                    let i = m.mdl.mats.iter().position(|y| y.block.name == x.block.name).unwrap(); let j = before + k; assert_eq!(sheet(&m, i), sheet(&t, j), "{from} {}", x.block.name); let (p, mut q) = (&m.mdl.mats[i], t.mdl.mats[j].clone()); assert!(q.layers.iter().zip(&p.layers).all(|(q, p)| q.0.starts_with(&p.0) && q.1.starts_with(&p.1))); q.layers = p.layers.clone(); assert_eq!(p.bare(), q.bare(), "{from} {}", x.block.name); assert_eq!(bare_shader(&m.mdl.shaders[p.shader]), bare_shader(&t.mdl.shaders[q.shader])); let new = &t.mdl.mats[j].block.name;
                    let (p, mut q) = (theirs.of(&x.block.name, ""), ours.of(new, "")); if !p.slides.is_empty() || !p.swaps.is_empty() || !p.tints.is_empty() { moving += 1; } for (s, r) in q.swaps.iter_mut().zip(&p.swaps) { for (s, r) in s.tracks.iter_mut().flat_map(|t| &mut t.steps).zip(r.tracks.iter().flat_map(|t| &t.steps)) { assert!(s.1.starts_with(&r.1)); (s.1, s.2) = (r.1.clone(), r.2.clone()); } } assert_eq!(p, q, "{from} {}", x.block.name);
                }
            }
        }
        assert!(moving > 5, "{moving}");
    }
    #[test]
    fn things_standing_on_a_piece_go_along() {
        let mut c = track(); let m = mesh(&c, "course_model.brres").unwrap();
        let on = Chosen { faces: (0..m.faces.len() as u32).collect(), ground: (0..c.tris.len() as u32).collect(), ..Default::default() };
        change(&mut c, m, &on, &Move { by: vec3(0., 500., 0.), ..Default::default() }, &With::default(), "up").unwrap();
        assert_eq!(get_vec(&c.doc.kmp.rows(b"GOBJ")[0], 4)[1], 650.);
    }
    #[test]
    fn a_soft_pull_makes_a_round_hill() {
        let mut c = track(); let (s, o) = block(&Block { kind: "Box".into(), size: Vec3::splat(100.), ..Default::default() }).unwrap();
        let m = mesh(&c, "course_model.brres").unwrap(); let (m, on) = add(&mut c, m, s, Mat4::from_translation(Vec3::Y * 10.), &o, "box").unwrap();
        let (m, _) = change(&mut c, m, &on, &Move { by: vec3(0., 1000., 0.), ..Default::default() }, &With { soft: 2500., ..Default::default() }, "pull").unwrap();
        let at = |d: f32| c.tris.iter().filter_map(|t| crate::view::hit(vec3(d, 5000., d * 0.2), Vec3::NEG_Y, *t)).map(|t| 5000. - t).fold(0f32, f32::max);
        assert!(at(300.) > 800. && (300. ..700.).contains(&at(1250.)) && at(3500.) < 5., "{} {} {}", at(300.), at(1250.), at(3500.));
        assert!(m.faces.len() > 100);
    }
}
