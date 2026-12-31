//! More ways to build without another program: rows of copies, words, signs, faces pulled out, bent pieces, light and shadows.
use std::collections::HashSet;

use mkw_models::{light::{Lamp, Rays, Sun}, tex::Image};
use serde::{Deserialize, Serialize};

use super::*;

/// A place as a key, for corners that belong together.
fn key(p: Vec3) -> [i32; 3] { (p * 2.).round().as_ivec3().to_array() }
/// The same number every time, from 0 to 1.
pub fn chance(i: usize, k: u32, seed: u32) -> f32 { let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); (h ^ h >> 15) as f32 / u32::MAX as f32 }

// ---- many of one thing
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way { #[default] Line, Grid, Ring, Lap, Scatter }
pub const WAYS: [(Way, &str, &str); 5] = [(Way::Line, "Line", "One behind the other, also upwards, turning or growing on the way"), (Way::Grid, "Grid", "Rows and columns, like parked cars"), (Way::Ring, "Ring", "Around the middle of what's chosen"), (Way::Lap, "Beside the road", "Along the whole lap or a part of it, on one side or both"), (Way::Scatter, "Scattered", "Anywhere around, as nature does it")];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rows {
    pub way: Way, /** How many copies come out; along the lap the spacing decides. */ pub count: usize, /** From one to the next: right, up, forward. */ pub step: Vec3, /** Degrees more for each. */ pub turn: f32, /** Size of each against the one before. */ pub grow: f32,
    pub columns: usize, /** Radius of the ring or the scattering. */ pub around: f32, /** Units between two along the lap, and at least between scattered ones. */ pub gap: f32, /** From the middle of the road. */ pub beside: f32, /** 0 left, 1 right, 2 both */ pub side: u8, /** Part of the lap, 0 to 1. */ pub from: f32, pub to: f32,
    /** Each looks along the road or to the middle of the ring. */ pub face: bool, /** Random degrees each way. */ pub wild: f32, /** Random size, 0.3 is up to 30% more or less. */ pub vary: f32, /** Each stands on the ground below it. */ pub land: bool, pub seed: u32,
}
impl Default for Rows { fn default() -> Self { Self { way: Way::Line, count: 5, step: vec3(0., 0., -2000.), turn: 0., grow: 1., columns: 4, around: 5000., gap: 3000., beside: 2200., side: 2, from: 0., to: 1., face: true, wild: 0., vary: 0., land: false, seed: 1 } } }
impl Rows {
    /// Where every copy goes, for something that stands at `foot`.
    pub fn places(&self, c: &Course, foot: Vec3) -> Res<Vec<Mat4>> {
        let high = crate::road::land(c); let mut o: Vec<(Vec3, f32, f32)> = vec![];
        match self.way {
            Way::Line => { let (mut at, mut size) = (foot, 1.); for i in 1..=self.count { at += Mat4::from_rotation_y((self.turn * (i - 1) as f32).to_radians()).transform_vector3(self.step * size); size *= self.grow.max(0.01); o.push((at, self.turn * i as f32, size)); } }
            Way::Grid => { let n = self.columns.max(1); for i in 1..=self.count { o.push((foot + vec3((i % n) as f32 * self.step.x, (i / n) as f32 * self.step.y, (i / n) as f32 * self.step.z), 0., 1.)); } }
            Way::Ring => for i in 0..self.count { let a = i as f32 / self.count as f32 * 360.; let (s, k) = a.to_radians().sin_cos(); o.push((foot + vec3(s, 0., k) * self.around, if self.face { a + 180. } else { 0. }, 1.)); },
            Way::Lap => {
                if c.lap.len() < 3 { return Err("This track has no lap yet to go along.".into()); } let gap = self.gap.max(50.); let n = c.lap.len(); let mut left = 0.;
                let (a, b) = ((self.from.clamp(0., 1.) * n as f32) as usize, (self.to.clamp(0., 1.) * n as f32) as usize);
                for i in a..b { let (p, q) = (c.lap[i], c.lap[(i + 1) % n]); let d = (q - p).with_y(0.); let l = d.length(); if l < 1. { continue; } let d = d / l; let r = vec3(-d.z, 0., d.x); let yaw = d.x.atan2(d.z).to_degrees();
                    while left < l { let m = p.lerp(q, left / l); for (on, s) in [(self.side != 1, -1.), (self.side != 0, 1.)] { if on { o.push((m + r * s * self.beside, if self.face { yaw + 180. + if s < 0. { 180. } else { 0. } } else { 0. }, 1.)); } } left += gap; } left -= l; }
            }
            Way::Scatter => {
                let gap = self.gap.max(1.); let road: Vec<Vec3> = c.lap.clone(); let mut near: HashSet<(i32, i32)> = HashSet::new(); let mut tries = 0; let cell = gap / 1.415;
                while o.len() < self.count && tries < self.count * 60 + 200 {
                    tries += 1; let (a, r) = (chance(tries, 1, self.seed) * std::f32::consts::TAU, chance(tries, 2, self.seed).sqrt() * self.around); let p = foot + vec3(a.sin() * r, 0., a.cos() * r);
                    if road.iter().any(|q| (*q - p).with_y(0.).length() < self.beside) { continue; }
                    let k = ((p.x / cell).floor() as i32, (p.z / cell).floor() as i32); if (-2..=2).any(|x| (-2..=2).any(|z| near.contains(&(k.0 + x, k.1 + z)))) { continue; }
                    if self.land && high(p + Vec3::Y * 20_000.).is_none() { continue; } near.insert(k); o.push((p, 0., 1.));
                }
            }
        }
        if o.is_empty() { return Err("There's no room for even one copy like this.".into()); }
        Ok(o.into_iter().enumerate().map(|(i, (mut p, yaw, size))| {
            if self.land && let Some(y) = high(p + Vec3::Y * if self.way == Way::Scatter { 20_000. } else { 1500. }) { p.y = y; }
            let yaw = yaw + (chance(i, 3, self.seed) * 2. - 1.) * self.wild; let size = size * (1. + (chance(i, 4, self.seed) * 2. - 1.) * self.vary.clamp(0., 0.95));
            Mat4::from_translation(p) * Mat4::from_rotation_y(yaw.to_radians()) * Mat4::from_scale(Vec3::splat(size)) * Mat4::from_translation(-foot)
        }).collect())
    }
}
/// Objects at new places, each with a route of its own if it follows one.
fn more_things(c: &mut Course, things: &BTreeSet<usize>, at: &[Mat4]) -> usize {
    let mut n = 0;
    for i in things { let Some(r) = c.doc.kmp.rows(b"GOBJ").get(*i).cloned() else { continue }; if mkw_formats::cond::is_question(&r) { continue; }
        for m in at {
            let mut r = r.clone(); let p: Vec3 = get_vec(&r, 4).into(); set_vec(&mut r, 4, m.transform_point3(p).into()); let f = m.transform_vector3(Vec3::Z); let y = get_f32(&r, 20); set_f32(&mut r, 20, y + f.x.atan2(f.z).to_degrees()); let k = f.length(); let s: Vec3 = get_vec(&r, 28).into(); set_vec(&mut r, 28, (s * k).into());
            let way = get_u16(&r, 40); if way != 0xFFFF && let Some(mut w) = c.doc.kmp.rows(b"POTI").get(way as usize).cloned() { for k in 0..(w.len() - 4) / 16 { let p: Vec3 = get_vec(&w, 4 + k * 16).into(); set_vec(&mut w, 4 + k * 16, m.transform_point3(p).into()); } let l = c.doc.kmp.rows_mut(b"POTI"); l.push(w); set_u16(&mut r, 40, (l.len() - 1) as u16); }
            c.doc.kmp.rows_mut(b"GOBJ").push(r); n += 1;
        }
    }
    n
}
/// Copies of objects alone, as one step to undo.
pub fn repeat_things(c: &mut Course, things: &BTreeSet<usize>, at: &[Mat4]) -> usize { c.mark(format!("{} copies", at.len())); more_things(c, things, at) }
/// Copies of everything chosen, and of the objects, at all the places. Answers how many objects were added.
pub fn repeat(c: &mut Course, m: Mesh, s: &Chosen, things: &BTreeSet<usize>, at: &[Mat4], w: &With) -> Res<(Mesh, Chosen, usize)> {
    let file = m.file.clone(); if s.is_empty() && things.is_empty() { return Err("Nothing is chosen.".into()); }
    let mut things = things.clone(); if w.race && !s.is_empty() { let pull = Pull::new(&m, c, s, 0.); things.extend(riders(&m, c, s, &pull).iter().filter(|p| &p.0.tag == b"GOBJ" && p.1 >= 1.).map(|p| p.0.row)); }
    step(c, format!("{} copies", at.len()), |c| {
        let mut m = m; let mut names = HashSet::new();
        if w.model && !s.faces.is_empty() {
            for (o, on) in with_faces(&m, s) {
                let old = &m.geos[o as usize]; let own: Vec<[Corner; 3]> = old.tris.iter().enumerate().filter(|t| on.contains(&(t.0 as u32))).map(|t| *t.1).collect(); let like = Geo { tris: vec![], ..old.clone() };
                for lot in at.chunks((16_000 / own.len().max(1)).max(1)) {
                    let mut g = like.clone();
                    for go in lot { let turn = go.inverse().transpose(); for t in &own { let mut t = *t; for v in &mut t { let a = m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); let back = a.inverse(); v.pos = back.transform_point3(go.transform_point3(a.transform_point3(v.pos))); v.nrm = back.transform_vector3(turn.transform_vector3(a.transform_vector3(v.nrm))).normalize_or(v.nrm); } if go.determinant() < 0. { t.swap(1, 2); } g.tris.push(t); } }
                    let name = new_name(&m.mdl, &m.mdl.objs[o as usize].name); let id = m.mdl.set_geo(None, &name, &g)?; names.insert(name); let d: Vec<Draw> = m.mdl.draws.iter().filter(|d| d.obj == o as usize).copied().collect(); m.mdl.draws.extend(d.into_iter().map(|d| Draw { obj: id, ..d }));
                }
            }
            m.save(c)?;
        }
        let mut ground = BTreeSet::new();
        if w.ground && !s.ground.is_empty() {
            let mut t = ground_of(c); let n = t.len(); let own: Vec<_> = s.ground.iter().map(|i| t[*i as usize]).collect();
            for go in at { for (q, f) in &own { let mut q = q.map(|p| go.transform_point3(p.into()).to_array()); if go.determinant() < 0. { q.swap(1, 2); } t.push((q, *f)); } }
            ground = set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect();
        }
        let n = more_things(c, &things, at); let m = mesh(c, &file)?;
        let faces = (0..m.faces.len() as u32).filter(|i| names.contains(&m.mdl.objs[m.faces[*i as usize].obj as usize].name)).collect(); Ok((m, Chosen { faces, ground, ..Default::default() }, n))
    })
}

// ---- pulling faces out
/// Corners of a face with all they need, for the model and for the ground alike.
#[derive(Clone, Copy)]
struct Edge { a: usize, b: usize, c: usize, face: usize }
/// The open edges of some faces, and which faces hang together.
fn rims(t: &[Tri]) -> (Vec<Edge>, Vec<usize>) {
    let mut find: HashMap<([i32; 3], [i32; 3]), usize> = HashMap::new(); for (i, t) in t.iter().enumerate() { for k in 0..3 { find.insert((key(t[k]), key(t[(k + 1) % 3])), i); } }
    let mut up: Vec<usize> = (0..t.len()).collect(); fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    let mut o = vec![]; for (i, t) in t.iter().enumerate() { for k in 0..3 { match find.get(&(key(t[(k + 1) % 3]), key(t[k]))) { Some(j) => { let (a, b) = (root(&mut up, i), root(&mut up, *j)); up[a.max(b)] = a.min(b); } None => o.push(Edge { a: k, b: (k + 1) % 3, c: (k + 2) % 3, face: i }) } } }
    let lot = (0..t.len()).map(|i| root(&mut up, i)).collect(); (o, lot)
}
/// Where the corners of some faces go when they're pulled out by `far` and shrunk to `keep` of their size. `front` is 1 if the faces are seen where they turn left round.
fn pulled(t: &[Tri], far: f32, keep: f32, each: bool, front: f32) -> (Vec<Tri>, Vec<Edge>, Vec<Vec3>) {
    let (rim, mut lot) = rims(t); let rim = if each { lot = (0..t.len()).collect(); (0..t.len()).flat_map(|i| (0..3).map(move |k| Edge { a: k, b: (k + 1) % 3, c: (k + 2) % 3, face: i })).collect() } else { rim };
    let mut sum: HashMap<usize, (Vec3, Vec3, f32)> = HashMap::new(); for (i, t) in t.iter().enumerate() { let n = (t[1] - t[0]).cross(t[2] - t[0]) * front; let s = sum.entry(lot[i]).or_default(); s.0 += n; s.1 += (t[0] + t[1] + t[2]) / 3. * n.length(); s.2 += n.length(); }
    let dir = |i: usize| { let s = &sum[&lot[i]]; s.0.normalize_or(Vec3::Y) };
    (t.iter().enumerate().map(|(i, t)| { let s = &sum[&lot[i]]; let mid = s.1 / s.2.max(1e-6); t.map(|p| mid + (p - mid) * keep + dir(i) * far) }).collect(), rim, (0..t.len()).map(dir).collect())
}
/// Pulls faces out of the shape, or pushes them in, with new walls around: houses from floors, doors from walls, steps, pits and ledges.
pub fn pull(c: &mut Course, m: Mesh, s: &Chosen, far: f32, keep: f32, each: bool, w: &With) -> Res<(Mesh, Chosen)> {
    if s.faces.is_empty() && s.ground.is_empty() { return Err("Choose some faces first.".into()); } if far.abs() < 0.5 && (keep - 1.).abs() < 0.001 { return Err("That wouldn't change anything.".into()); } let file = m.file.clone();
    step(c, if far < 0. { "push faces in" } else { "pull faces out" }.into(), |c| {
        let mut m = m; let mut was = vec![];
        if w.model && !s.faces.is_empty() {
            // faces of several shapes can hang together, so they are looked at as one
            let l: Vec<u32> = s.faces.iter().copied().collect(); let t: Vec<Tri> = l.iter().map(|i| m.faces[*i as usize].p).collect(); let (new, rim, _) = pulled(&t, far, keep, each, -1.); let mut touched = BTreeSet::new(); let mut sides: Vec<(u32, [Corner; 3])> = vec![];
            for e in rim {
                let f = m.faces[l[e.face] as usize]; let g = m.geos[f.obj as usize].tris[f.tri as usize]; let (old, now) = (t[e.face], new[e.face]);
                // the picture goes on over the edge instead of being smeared
                let d = old[e.b] - old[e.a]; let len = d.length().max(1.); let k = (old[e.c] - old[e.a]).dot(d / len); let h = (old[e.c] - old[e.a] - d / len * k).length().max(1.); let deep = now[e.a].distance(old[e.a]);
                let grad: [[f32; 2]; 8] = std::array::from_fn(|u| std::array::from_fn(|x| (g[e.c].uv[u][x] - (g[e.a].uv[u][x] + (g[e.b].uv[u][x] - g[e.a].uv[u][x]) * k / len)) / h));
                let n = -(old[e.b] - now[e.b]).cross(now[e.a] - now[e.b]).normalize_or(Vec3::Y);
                let at = |v: &Corner, p: Vec3, low: bool| { let mut v = *v; let b = m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY).inverse(); v.pos = b.transform_point3(p); v.nrm = b.transform_vector3(n).normalize_or(n); if low { for u in 0..8 { for x in 0..2 { v.uv[u][x] -= grad[u][x] * deep; } } } v };
                let (hb, ha, la, lb) = (at(&g[e.b], now[e.b], false), at(&g[e.a], now[e.a], false), at(&g[e.a], old[e.a], true), at(&g[e.b], old[e.b], true)); sides.push((f.obj, [hb, ha, la])); sides.push((f.obj, [hb, la, lb]));
            }
            for (i, p) in l.iter().zip(&new) { let f = m.faces[*i as usize]; touched.insert(f.obj as usize); let g = &mut m.geos[f.obj as usize].tris[f.tri as usize]; for k in 0..3 { let b = m.place.get(g[k].node as usize).copied().unwrap_or(Mat4::IDENTITY).inverse(); g[k].pos = b.transform_point3(p[k]); } was.push((f.obj, (p[0] + p[1] + p[2]) / 3.)); }
            for (o, t) in sides { m.geos[o as usize].tris.push(t); }
            for o in touched { let g = m.geos[o].clone(); keep_geo(&mut m, o, g)?; } m.save(c)?;
        }
        let mut ground = s.ground.clone();
        if w.ground && !s.ground.is_empty() {
            let mut t = ground_of(c); let l: Vec<u32> = s.ground.iter().copied().collect(); let own: Vec<Tri> = l.iter().map(|i| c.tris[*i as usize]).collect(); let (new, rim, _) = pulled(&own, far, keep, each, 1.);
            for (i, p) in l.iter().zip(&new) { t[*i as usize].0 = p.map(|p| p.to_array()); }
            for e in rim { let (o, n) = (own[e.face], new[e.face]); let f = t[l[e.face] as usize].1; for q in [[n[e.b], n[e.a], o[e.a]], [n[e.b], o[e.a], o[e.b]]] { let up = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y).y; t.push((q.map(|p| p.to_array()), if up < 0.45 && crate::view::solid_ground(f) { 0x0C } else { f })); } }
            let at = set_ground(c, &t)?; ground = l.iter().filter_map(|i| at[*i as usize]).map(|i| i as u32).collect();
        }
        again(c, &file, &was, ground)
    })
}

// ---- bending and cutting
/// Moves every corner of what's chosen as `f` says, after cutting edges longer than `long` where `reach` says so. Neighbours that share an edge are cut with it, so no gaps open.
pub fn remodel(c: &mut Course, m: Mesh, s: &Chosen, long: f32, reach: &(dyn Fn(Vec3, Vec3) -> bool + Sync), f: &(dyn Fn(Vec3) -> Vec3 + Sync), w: &With, what: &str) -> Res<(Mesh, Chosen)> {
    if s.is_empty() { return Err("Nothing is chosen.".into()); } let file = m.file.clone();
    step(c, what.into(), |c| {
        let mut m = m; let mut was = vec![]; let e = 4.;
        let turned = |p: Vec3, n: Vec3| { let (a, b) = n.normalize_or(Vec3::Y).any_orthonormal_pair(); let q = f(p); (f(p + a * e) - q).cross(f(p + b * e) - q).normalize_or(n) };
        if w.model && !s.faces.is_empty() {
            let rim: HashSet<([i32; 3], [i32; 3])> = s.faces.iter().flat_map(|i| { let p = m.faces[*i as usize].p; (0..3).map(move |k| (key(p[(k + 1) % 3]), key(p[k]))) }).collect();
            let on = with_faces(&m, s); let place = &m.place;
            let new: Vec<Option<(Geo, Vec<bool>)>> = m.geos.par_iter().enumerate().map(|(o, g)| {
                let mine = on.get(&(o as u32)); let mut l = vec![]; let mut full = vec![]; let mut any = false;
                for (i, t) in g.tris.iter().enumerate() {
                    let p: Tri = std::array::from_fn(|k| place.get(t[k].node as usize).copied().unwrap_or(Mat4::IDENTITY).transform_point3(t[k].pos)); let inside = mine.is_some_and(|x| x.contains(&(i as u32)));
                    if t.iter().any(|v| v.node != t[0].node) || !inside && !(0..3).any(|k| rim.contains(&(key(p[k]), key(p[(k + 1) % 3])))) { l.push(*t); full.resize(l.len(), inside); any |= inside; continue; } any = true;
                    let at = place.get(t[0].node as usize).copied().unwrap_or(Mat4::IDENTITY); let shared: Vec<[Vec3; 2]> = if inside { vec![] } else { (0..3).filter(|k| rim.contains(&(key(p[*k]), key(p[(*k + 1) % 3])))).map(|k| [p[k], p[(k + 1) % 3]]).collect() };
                    let along = |a: Vec3, b: Vec3| reach(a, b) && (inside || shared.iter().any(|[q, r]| [a, b].iter().all(|x| { let d = *r - *q; let t = ((*x - *q).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.); x.distance(*q + d * t) < 0.6 })));
                    finer(*t, &|v| at.transform_point3(v.pos), &between, &along, long, &mut l); full.resize(l.len(), inside);
                }
                any.then(|| (Geo { tris: l, ..g.clone() }, full))
            }).collect();
            for (o, x) in new.into_iter().enumerate() { let Some((mut g, full)) = x else { continue };
                for (t, on) in g.tris.iter_mut().zip(&full) { if !on { continue; } let mut mid = Vec3::ZERO; for v in t.iter_mut() { let a = m.place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY); let b = a.inverse(); let p = a.transform_point3(v.pos); let n = a.transform_vector3(v.nrm); v.nrm = b.transform_vector3(turned(p, n)).normalize_or(v.nrm); let q = f(p); mid += q / 3.; v.pos = b.transform_point3(q); } was.push((o as u32, mid)); }
                keep_geo(&mut m, o, g)?; }
            m.save(c)?;
        }
        let mut ground = s.ground.clone();
        if w.ground && !s.ground.is_empty() {
            let mut t = vec![]; let mut own = vec![]; for (i, (q, k)) in ground_of(c).into_iter().enumerate() { if !s.ground.contains(&(i as u32)) { t.push((q, k)); continue; } let mut l = vec![]; finer(q.map(Vec3::from), &|v| *v, &|a, b| (*a + *b) / 2., reach, long, &mut l); for q in l { own.push(t.len()); t.push((q.map(|p| f(p).to_array()), k)); } }
            let at = set_ground(c, &t)?; ground = own.iter().filter_map(|i| at[*i]).map(|i| i as u32).collect();
        }
        again(c, &file, &was, ground)
    })
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Form { #[default] Bend, Twist, Arch, Taper, Bulge, Waves, Rough }
pub const FORMS: [(Form, &str, &str, f32, (f32, f32)); 7] = [(Form::Bend, "Bend", "Curves it left or right, in degrees", 45., (-360., 360.)), (Form::Twist, "Twist", "Turns one end against the other, in degrees", 90., (-1080., 1080.)), (Form::Arch, "Arch", "Curves it up or down, in degrees", 60., (-360., 360.)), (Form::Taper, "Taper", "Makes the far end narrower or wider: 0.5 is half", 0.5, (0.01, 4.)), (Form::Bulge, "Bulge", "Pushes the middle out: 1 is once its own size", 0.5, (-0.95, 4.)), (Form::Waves, "Waves", "Goes up and down along its length, in units", 300., (-5000., 5000.)), (Form::Rough, "Rough", "Uneven, as rock is, in units", 150., (0., 5000.))];
/// Bends, twists or roughens what's chosen along its longest side.
pub fn form(c: &mut Course, m: Mesh, s: &Chosen, k: Form, much: f32, parts: usize, w: &With) -> Res<(Mesh, Chosen)> {
    let (lo, hi) = bounds(&m, c, s).ok_or("Nothing is chosen.")?; let size = (hi - lo).max(Vec3::ONE); let mid = (lo + hi) / 2.; let ax = if size.y > size.x && size.y > size.z { 1 } else if size.x > size.z { 0 } else { 2 };
    let (wide, high, len) = match ax { 0 => (size.z, size.y, size.x), 1 => (size.x, size.z, size.y), _ => (size.x, size.y, size.z) };
    // turned so that its length lies along z, with the far end or the top at the front
    let to = move |p: Vec3| { let q = p - mid; match ax { 0 => vec3(-q.z, q.y, q.x), 1 => vec3(q.x, q.z, -q.y), _ => q } }; let back = move |q: Vec3| mid + match ax { 0 => vec3(q.z, q.y, -q.x), 1 => vec3(q.x, -q.z, q.y), _ => q };
    let foot = if ax == 1 { 0. } else { high / 2. };
    let r = much.to_radians(); let go = move |p: Vec3| -> Vec3 {
        let q = to(p); let t = q.z / len + 0.5;
        back(match k {
            Form::Bend if r.abs() > 0.001 => { let rad = len / r; let a = q.z / rad; let d = rad - q.x; vec3(rad - d * a.cos(), q.y, d * a.sin()) } Form::Arch if r.abs() > 0.001 => { let rad = len / r; let a = q.z / rad; let d = rad + q.y + foot; vec3(q.x, d * a.cos() - rad - foot, d * a.sin()) }
            Form::Twist => { let (s, c) = (r * t).sin_cos(); vec3(q.x * c - q.y * s, q.x * s + q.y * c, q.z) } Form::Taper => { let k = 1. + (much - 1.) * (1. - t); vec3(q.x * k, (q.y + foot) * k - foot, q.z) }
            Form::Bulge => { let k = 1. + much * (std::f32::consts::PI * t.clamp(0., 1.)).sin(); vec3(q.x * k, q.y * k, q.z) } Form::Waves => vec3(q.x, q.y + (t * std::f32::consts::TAU * (len / wide.max(len / 12.)).clamp(1., 12.).round()).sin() * much, q.z),
            Form::Rough => { let n = |i: u32| { let c = (p / 700.).floor(); let f = p / 700. - c; let f = f * f * (Vec3::splat(3.) - f * 2.); let h = |d: Vec3| { let v = c + d; chance((v.x as i32 as u32).wrapping_mul(73) as usize, i ^ (v.y as i32 as u32).wrapping_mul(31), (v.z as i32 as u32).wrapping_add(7)) * 2. - 1. }; let l = |a: f32, b: f32, t: f32| a + (b - a) * t; let x = |y: f32, z: f32| l(h(vec3(0., y, z)), h(vec3(1., y, z)), f.x); l(l(x(0., 0.), x(1., 0.), f.y), l(x(0., 1.), x(1., 1.), f.y), f.z) }; q + vec3(n(1), n(2), n(3)) * much }
            _ => q,
        })
    };
    // only cuts across its length help, except for rocks
    let long = (len / parts.clamp(1, 1000) as f32).max(20.); let across = move |a: Vec3, b: Vec3| k == Form::Rough || (a[ax] - b[ax]).abs() > long;
    remodel(c, m, s, long, &across, &go, w, &format!("{} a piece", FORMS.iter().find(|f| f.0 == k).unwrap().1.to_lowercase()))
}
/// Cuts what's chosen into smaller faces, for pulling at single places.
pub fn split(c: &mut Course, m: Mesh, s: &Chosen, long: f32, w: &With) -> Res<(Mesh, Chosen)> { remodel(c, m, s, long.max(20.), &|_, _| true, &|p| p, w, "cut faces finer") }

// ---- light and shadows
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bake { /** Where the sun stands: degrees around and above. */ pub around: f32, pub above: f32, pub sun: [u8; 3], pub shade: [u8; 3], /** How dark corners get, 0 to 1. */ pub corners: f32, /** Faces are cut down to this for finer shadows, 0 leaves them. */ pub fine: f32, /** Darkens the present colours instead of replacing them. */ pub keep: bool }
impl Default for Bake { fn default() -> Self { Self { around: 56., above: 55., sun: [255, 245, 225], shade: [150, 160, 188], corners: 0.6, fine: 0., keep: false } } }
/// Works out sunlight, shadows and dark corners for a model and paints them into the colours of its points. Answers how many corners it lit.
pub fn light(c: &mut Course, m: Mesh, b: &Bake) -> Res<usize> {
    let mut m = m; let (a, h) = (b.around.to_radians(), b.above.to_radians()); let f = |c: [u8; 3]| c.map(|v| v as f32 / 255.);
    let sun = Sun { from: vec3(a.sin() * h.cos(), h.sin(), a.cos() * h.cos()), colour: f(b.sun), shade: f(b.shade), corners: b.corners };
    // glass, water and glow neither throw shadows nor take them
    let matters: Vec<_> = (0..m.mdl.mats.len()).map(|i| m.mdl.matter(i)).collect(); let clear = |o: usize| m.mat[o].and_then(|i| matters[i].as_ref()).is_none_or(|x| x.late && x.blend == 1); let skip: Vec<bool> = (0..m.geos.len()).map(clear).collect();
    if skip.iter().all(|s| *s) { return Err("This model has nothing solid to light.".into()); }
    let lamp = Lamp::new(Rays::new(m.faces.iter().filter(|f| !skip[f.obj as usize]).map(|f| f.p).collect()), sun); let place = &m.place;
    // some materials show their shade twice as bright as it's written
    let twice: Vec<bool> = matters.iter().map(|x| x.as_ref().is_some_and(|x| x.stages.iter().any(|s| s.shade < 2 && s.colour.scale == 1 && [s.colour.a, s.colour.b, s.colour.c, s.colour.d].contains(&10)))).collect();
    let new: Vec<Option<Geo>> = m.geos.par_iter().enumerate().map(|(o, g)| {
        if skip[o] || g.tris.is_empty() { return None; } let mut g = g.clone(); if b.fine > 0. { let mut l = vec![]; for t in &g.tris { if t.iter().any(|v| v.node != t[0].node) { l.push(*t); continue; } let a = place.get(t[0].node as usize).copied().unwrap_or(Mat4::IDENTITY); finer(*t, &|v| a.transform_point3(v.pos), &between, &|_, _| true, b.fine.max(150.), &mut l); } g.tris = l; }
        let had = g.colours > 0; g.colours = g.colours.max(1); let dim = if m.mat[o].is_some_and(|i| twice[i]) { 0.5 } else { 1. }; let mut seen: HashMap<([i32; 3], [i8; 3]), [f32; 3]> = HashMap::new();
        for t in &mut g.tris { let p: Tri = std::array::from_fn(|k| place.get(t[k].node as usize).copied().unwrap_or(Mat4::IDENTITY).transform_point3(t[k].pos)); let flat = -(p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::NEG_Y);
            for (v, p) in t.iter_mut().zip(p) { let n = if g.normals { let n = place.get(v.node as usize).copied().unwrap_or(Mat4::IDENTITY).transform_vector3(v.nrm).normalize_or(flat); if n.dot(flat) < 0. { flat } else { n } } else { flat }; let l = *seen.entry((key(p), (n * 24.).round().to_array().map(|x| x as i8))).or_insert_with(|| lamp.at(p, n)); if !had { v.col[0] = [255; 4]; } for k in 0..3 { v.col[0][k] = if b.keep && had { (v.col[0][k] as f32 * l[k]) as u8 } else { (255. * l[k] * dim) as u8 }; } } }
        Some(g)
    }).collect();
    let n = new.iter().flatten().map(|g| g.tris.len() * 3).sum();
    step(c, "light and shadows".into(), |c| {
        let worn: BTreeSet<usize> = new.iter().enumerate().filter(|g| g.1.is_some()).filter_map(|g| m.mat[g.0]).collect();
        for i in worn { let Some(mut x) = matters[i].clone() else { continue }; let was = x.clone(); x.points[0] = true; x.lit[0] = false; if x.stages.len() == 1 && !x.stages[0].colour_uses_shade() && x.stages[0].picture >= 0 { x.stages = mkw_models::matter::ready("Shaded").unwrap(); } if x != was { m.mdl.set_matter(i, &x)?; } }
        for (o, g) in new.into_iter().enumerate() { if let Some(g) = g { keep_geo(&mut m, o, g)?; } } m.save(c)
    })?; Ok(n)
}

// ---- words and signs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Words { pub text: String, /** A font file; the studio's own if left out. */ pub font: Option<std::path::PathBuf>, /** Height of a capital letter. */ pub high: f32, /** How thick the letters are, 0 for flat ones. */ pub deep: f32, pub colour: [u8; 3], pub edge: [u8; 3], /** What karts feel, -1 for nothing. */ pub surface: i32 }
impl Default for Words { fn default() -> Self { Self { text: "FINISH".into(), font: None, high: 1000., deep: 200., colour: [255, 214, 40], edge: [150, 84, 10], surface: -1 } } }
fn area(p: &[Vec2]) -> f32 { (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() / 2. }
fn within(p: Vec2, l: &[Vec2]) -> bool { let mut on = false; for i in 0..l.len() { let (a, b) = (l[i], l[(i + 1) % l.len()]); if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { on = !on; } } on }
/// Fills outlines, holes left out, with triangles that turn left round.
pub fn fill(lines: &[Vec<Vec2>]) -> Vec<[Vec2; 3]> {
    let lines: Vec<&Vec<Vec2>> = lines.iter().filter(|l| l.len() > 2 && area(l).abs() > 1e-4).collect(); let deep: Vec<usize> = lines.iter().enumerate().map(|(i, l)| lines.iter().enumerate().filter(|(j, o)| *j != i && within(l[0], o)).count()).collect(); let mut out = vec![];
    for (i, l) in lines.iter().enumerate().filter(|x| deep[x.0] % 2 == 0) {
        let mut p: Vec<Vec2> = (*l).clone(); if area(&p) < 0. { p.reverse(); }
        let mut holes: Vec<Vec<Vec2>> = lines.iter().enumerate().filter(|(j, h)| deep[*j] == deep[i] + 1 && within(h[0], l)).map(|(_, h)| { let mut h = (*h).clone(); if area(&h) > 0. { h.reverse(); } h }).collect(); let right = |h: &Vec<Vec2>| h.iter().fold(f32::MIN, |a, v| a.max(v.x)); holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
        // a hole is joined to the outline by a cut, the shortest that crosses nothing
        for h in holes {
            let crosses = |a: Vec2, b: Vec2, l: &[Vec2]| (0..l.len()).any(|k| { let (c, d) = (l[k], l[(k + 1) % l.len()]); if [c, d].iter().any(|v| *v == a || *v == b) { return false; } let s = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p); s(a, b, c) * s(a, b, d) < 0. && s(c, d, a) * s(c, d, b) < 0. });
            let mut l: Vec<(f32, usize, usize)> = (0..p.len()).flat_map(|i| (0..h.len()).map(move |j| (i, j))).map(|(i, j)| (p[i].distance_squared(h[j]), i, j)).collect(); l.sort_by(|a, b| a.0.total_cmp(&b.0)); let (_, a, b) = l.iter().find(|(_, i, j)| !crosses(p[*i], h[*j], &p) && !crosses(p[*i], h[*j], &h)).copied().unwrap_or(l[0]);
            let mut q = p[..=a].to_vec(); q.extend(h[b..].iter().chain(&h[..=b])); q.extend(&p[a..]); p = q;
        }
        let mut n: Vec<usize> = (0..p.len()).collect(); let mut stuck = 0;
        while n.len() > 2 && stuck < 2 {
            let ear = (0..n.len()).find(|k| { let (a, b, c) = (p[n[(k + n.len() - 1) % n.len()]], p[n[*k]], p[n[(k + 1) % n.len()]]); let s = (b - a).perp_dot(c - b); if s <= 0. { return stuck > 0 && s > -1e-3; } !n.iter().any(|i| { let q = p[*i]; q != a && q != b && q != c && (b - a).perp_dot(q - a) >= 0. && (c - b).perp_dot(q - b) >= 0. && (a - c).perp_dot(q - c) >= 0. }) });
            match ear { Some(k) => { let t = [p[n[(k + n.len() - 1) % n.len()]], p[n[k]], p[n[(k + 1) % n.len()]]]; if (t[1] - t[0]).perp_dot(t[2] - t[0]) > 1e-6 { out.push(t); } n.remove(k); stuck = 0; } None => stuck += 1 }
        }
    }
    out
}
/// Letters as shapes, standing on the zero point and read from the front (+Z).
pub fn words(w: &Words) -> Res<(Scene, maker::Order)> {
    use ab_glyph::{Font, OutlineCurve as Curve};
    let own = w.font.as_ref().map(|p| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?; let font = ab_glyph::FontRef::try_from_slice(own.as_deref().unwrap_or(include_bytes!("../../assets/ExtraBold.ttf"))).map_err(|_| "This font can't be read. Use a .ttf or .otf file.")?;
    let cap = font.outline(font.glyph_id('H')).map_or(700., |o| o.curves.iter().fold(0f32, |a, c| a.max(match c { Curve::Line(a, b) => a.y.max(b.y), Curve::Quad(a, _, b) => a.y.max(b.y), Curve::Cubic(a, _, _, b) => a.y.max(b.y) }))).max(1.); let k = w.high.max(10.) / cap;
    let mut s = Scene::default(); let f = |c: [u8; 3]| [c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255., 1.]; let (face, side) = (s.mat(Mat { paint: Paint { both: w.deep <= 0., ..Default::default() }, ..Mat::plain("words", f(w.colour)) }), s.mat(Mat::plain("words_side", f(w.edge)))); let z = w.deep.max(0.) / 2.; let lines: Vec<&str> = w.text.lines().collect();
    for (row, line) in lines.iter().enumerate() {
        let ids: Vec<_> = line.chars().map(|c| font.glyph_id(c)).collect(); let mut at = vec![]; let mut x = 0.; for (i, g) in ids.iter().enumerate() { if i > 0 { x += font.kern_unscaled(ids[i - 1], *g); } at.push(x); x += font.h_advance_unscaled(*g); } let y = (lines.len() - 1 - row) as f32 * w.high * 1.35;
        for (g, gx) in ids.iter().zip(at) { let Some(o) = font.outline(*g) else { continue }; let v = |p: ab_glyph::Point| vec2((p.x + gx - x / 2.) * k, p.y * k + y); let mut l: Vec<Vec<Vec2>> = vec![]; let mut end = None;
            for c in &o.curves { let (a, b) = match c { Curve::Line(a, b) => (v(*a), v(*b)), Curve::Quad(a, _, b) => (v(*a), v(*b)), Curve::Cubic(a, _, _, b) => (v(*a), v(*b)) }; if end.is_none_or(|e: Vec2| e.distance(a) > 0.01) { l.push(vec![a]); } let p = l.last_mut().unwrap(); match c { Curve::Line(..) => {} Curve::Quad(_, m, _) => { let m = v(*m); for t in if w.high < 800. { &[0.5][..] } else { &[0.25, 0.5, 0.75] } { let t = *t; p.push(a.lerp(m, t).lerp(m.lerp(b, t), t)); } } Curve::Cubic(_, m, n, _) => { let (m, n) = (v(*m), v(*n)); let parts = if w.high < 800. { 3 } else { 6 }; for i in 1..parts { let t = i as f32 / parts as f32; let (q, r, u) = (a.lerp(m, t), m.lerp(n, t), n.lerp(b, t)); p.push(q.lerp(r, t).lerp(r.lerp(u, t), t)); } } } p.push(b); end = Some(b); }
            for q in &mut l { q.dedup_by(|a, b| a.distance(*b) < 0.01); if q.len() > 1 && q[0].distance(*q.last().unwrap()) < 0.01 { q.pop(); } }
            let part = s.part("words", face); for t in fill(&l) { for (z, turn) in [(z, false), (-z, true)] { if turn && z == 0. { continue; } let mut t = t.map(|p| Point { pos: vec3(p.x, p.y, z), nrm: if turn { Vec3::NEG_Z } else { Vec3::Z }, uv: p / 1000., ..Default::default() }); if turn { t.swap(1, 2); } s.parts[part].tris.push(t); } }
            if z > 0. { for (i, q) in l.iter().enumerate() { let hole = l.iter().enumerate().filter(|(j, o)| *j != i && o.len() > 2 && within(q[0], o)).count() % 2 == 1; let left = (area(q) > 0.) != hole; for i in 0..q.len() { let (mut a, mut b) = (q[i], q[(i + 1) % q.len()]); if !left { std::mem::swap(&mut a, &mut b); } let n = ((b - a).perp() * -1.).normalize_or(Vec2::Y); let l = 0.8 + 0.2 * n.y; s.quad("words_side", side, [vec3(a.x, a.y, z), vec3(a.x, a.y, -z), vec3(b.x, b.y, -z), vec3(b.x, b.y, z)], [Vec2::ZERO; 4], [(255. * l) as u8, (255. * l) as u8, (255. * l) as u8, 255]); } } }
        }
    }
    if s.tris() == 0 { return Err("Write something first. This font may not have these letters.".into()); }
    Ok((s, maker::Order { surfaces: BTreeMap::from([("words".into(), w.surface), ("words_side".into(), w.surface)]), ..Default::default() }))
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sign { pub wide: f32, /** Clear space below, bridged by two posts. */ pub legs: f32, pub frame: [u8; 3], /** Always fully bright, like a screen. */ pub bright: bool, /** Karts bump into it instead of passing through. */ pub solid: bool }
impl Default for Sign { fn default() -> Self { Self { wide: 3000., legs: 800., frame: [70, 70, 78], bright: false, solid: true } } }
/// A picture on a board, seen from the front and the back.
pub fn sign(name: &str, pic: Image, k: &Sign) -> (Scene, maker::Order) {
    let mut s = Scene::default(); let (w, h) = (k.wide, k.wide * pic.h as f32 / pic.w.max(1) as f32); let p = s.pic(name, pic); let f = |c: [u8; 3]| [c[0] as f32 / 255., c[1] as f32 / 255., c[2] as f32 / 255., 1.]; let (front, wood) = (s.mat(Mat { pic: Some(p), paint: Paint { wrap: [0, 0], fog: !k.bright, ..Default::default() }, ..Mat::plain(&format!("sign_{name}"), [1.; 4]) }), s.mat(Mat::plain("sign_frame", f(k.frame))));
    let edge = (w.min(h) * 0.04).clamp(20., 200.); let z = edge * 0.6; let mid = vec3(0., k.legs + h / 2. + edge, 0.); s.cube("sign_frame", wood, Mat4::from_translation(mid), vec3(w + edge * 2., h + edge * 2., z * 2.), 900.);
    for d in [1f32, -1.] { let q = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)].map(|c| mid + vec3(c.x * d * w / 2., c.y * h / 2., d * (z + 4.))); s.quad("sign", front, q, [vec2(0., 1.), vec2(1., 1.), vec2(1., 0.), vec2(0., 0.)], [255; 4]); }
    if k.legs > 0. { for d in [-1., 1.] { s.column("sign_frame", wood, Mat4::from_translation(vec3(d * (w / 2. - edge * 2.), 0., 0.)), edge, edge, k.legs + edge, 8, 900.); } }
    let n = if k.solid { 0x0C } else { -1 }; let o = maker::Order { surfaces: BTreeMap::from([("sign_frame".into(), n), (s.mats[front].name.clone(), -1)]), ..Default::default() }; (s, o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_have_holes_and_closed_sides() {
        let (s, _) = words(&Words { text: "OB8\nй".into(), deep: 100., ..Default::default() }).unwrap();
        // every edge of a closed shape is used once in each direction
        let mut n: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new(); for t in s.parts.iter().flat_map(|p| &p.tris) { for k in 0..3 { let (a, b) = (key(t[k].pos), key(t[(k + 1) % 3].pos)); *n.entry((a, b)).or_default() += 1; *n.entry((b, a)).or_default() -= 1; } }
        let open = n.values().filter(|v| **v != 0).count(); assert!(open * 50 < n.len(), "{open} of {}", n.len());
        let ring = |r: f32| (0..24).map(|i| Vec2::from_angle(i as f32 / 24. * std::f32::consts::TAU) * r).collect::<Vec<_>>(); let a: f32 = fill(&[ring(10.), ring(5.)]).iter().map(|t| (t[1] - t[0]).perp_dot(t[2] - t[0]) / 2.).sum(); assert!((a - (area(&ring(10.)) - area(&ring(5.)))).abs() < 0.1, "{a}");
    }
    #[test]
    fn a_square_pulled_out_is_a_closed_box_without_a_bottom() {
        let q = [vec3(0., 0., 0.), vec3(0., 0., 100.), vec3(100., 0., 100.), vec3(100., 0., 0.)]; let t = [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]; let (new, rim, dir) = pulled(&t, 50., 1., false, 1.); assert_eq!((rim.len(), dir[0], new[1][2]), (4, Vec3::Y, vec3(100., 50., 0.)));
        for e in rim { let (o, n) = (t[e.face], new[e.face]); let out = (n[e.a] - n[e.b]).cross(o[e.a] - n[e.b]).normalize(); let mid = (o[e.a] + o[e.b]) / 2. - vec3(50., 0., 50.); assert!(out.dot(mid) > 0.); }
    }
}
