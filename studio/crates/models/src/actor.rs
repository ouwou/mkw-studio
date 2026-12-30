//! Putting a new body on one of the game's characters or vehicles: the skeleton and its movements stay, the looks change.
use std::collections::HashMap;

use glam::{EulerRot, Mat4, Quat, Vec3};
use rayon::prelude::*;

use crate::brres::{B, Brres, Res};
use crate::mdl::{MODELS, Mdl, PICTURES};
use crate::scene::{Point, Scene};

const MOVES: &str = "AnmChr(NW4R)";
/// Where every bone is at the first moment of a movement.
pub fn pose(m: &Mdl, b: &Brres, name: &str) -> Res<Vec<Mat4>> {
    let at = b.list(MOVES).find(|f| f.name == name).ok_or_else(|| format!("There's no movement called {name}."))?.at;
    let d = B(&b.bytes);
    let mut rows: HashMap<String, [[Option<f32>; 3]; 3]> = HashMap::new();
    for (n, e) in d.dict(at + d.u32(at + 0x10)? as usize)? {
        let f = d.u32(e + 4)?; let mut i = e + 8; let mut out = [[None; 3]; 3];
        for (g, (has, same, fixed, kind)) in [(22, 4, 13, f >> 25 & 3), (23, 5, 16, f >> 27 & 7), (24, 6, 19, f >> 30 & 3)].into_iter().enumerate() {
            if f >> has & 1 == 0 { continue; }
            let one = f >> same & 1 == 1;
            for k in 0..if one { 1 } else { 3 } {
                let v = if f >> (fixed + k) & 1 == 1 { d.f32(i)? } else { let p = e + d.u32(i)? as usize; match kind {
                    1 => { let w = d.u32(p + 16)?; d.f32(p + 12)? + d.f32(p + 8)? * (w >> 12 & 0xFFF) as f32 }
                    2 => d.f32(p + 12)? + d.f32(p + 8)? * d.u16(p + 18)? as f32,
                    3 => d.f32(p + 12)?,
                    4 => d.f32(p + 4)? + d.f32(p)? * d.u8(p + 8)? as f32,
                    5 => d.f32(p + 4)? + d.f32(p)? * d.u16(p + 8)? as f32,
                    _ => d.f32(p)?,
                } };
                i += 4;
                if one { out[g] = [Some(v); 3]; } else { out[g][k as usize] = Some(v); }
            }
        }
        rows.insert(n, out);
    }
    let mut out: Vec<Mat4> = vec![];
    for b in &m.bones {
        let o = B(&b.block.data); let still = [0x20, 0x2C, 0x38].map(|a| o.v3(a).unwrap_or_default());
        let v: [Vec3; 3] = std::array::from_fn(|g| Vec3::from(std::array::from_fn::<f32, 3, _>(|k| rows.get(&b.block.name).map_or(still[g][k], |r| r[g][k].unwrap_or(if g == 0 { 1. } else { 0. })))));
        let r = v[1] * (std::f32::consts::PI / 180.);
        let l = Mat4::from_scale_rotation_translation(v[0], Quat::from_euler(EulerRot::ZYX, r.z, r.y, r.x), v[2]);
        out.push(match b.parent { Some(p) if p < out.len() => out[p] * l, _ => l });
    }
    Ok(out)
}
/// Makes a scene fit an old model: its size, its place and the way it hangs on the bones. Bones are numbered as in `old` afterwards.
/// `stiff` keeps every loose piece on one bone, as vehicles need.
pub fn fit(mut s: Scene, old: &Scene, stiff: bool) -> Res<(Scene, bool)> {
    let (a, b) = old.bounds(); let (c, d) = s.bounds();
    if s.parts.iter().all(|p| p.tris.is_empty()) { return Err("There's nothing to see in this model: it has no faces.".into()); }
    let same: Vec<Option<usize>> = s.joints.iter().map(|j| old.joints.iter().position(|o| o.name == plain(&j.name))).collect();
    let pairs: Vec<(Vec3, Vec3)> = s.joints.iter().zip(&same).filter_map(|(j, o)| Some((j.world.w_axis.truncate(), old.joints[(*o)?].world.w_axis.truncate()))).collect();
    let skinned = s.parts.iter().flat_map(|p| p.tris.iter().flatten()).any(|v| v.bones[0].1 > 0.);
    if skinned && old.joints.len() > 1 && pairs.len() * 2 > old.joints.len() {
        // its own skeleton has our bones: only the unit may differ
        let far = |f: &dyn Fn(&(Vec3, Vec3)) -> Vec3| { let m = pairs.iter().map(f).sum::<Vec3>() / pairs.len() as f32; pairs.iter().map(|p| f(p).distance(m)).sum::<f32>() };
        let k = far(&|p| p.1) / far(&|p| p.0).max(1e-6);
        s.transform(Mat4::from_scale(Vec3::splat(k)));
        for v in s.parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) { for b in &mut v.bones { match same.get(b.0 as usize).copied().flatten() { Some(o) => b.0 = o as u16, None => { let mut j = b.0 as usize; b.0 = 0; while let Some(p) = s.joints.get(j).and_then(|x| x.parent) { if let Some(o) = same[p] { b.0 = o as u16; break; } j = p; } } } } }
        s.joints = old.joints.clone();
        return Ok((s, true));
    }
    // a size that's close already is meant that way
    let k = (b.y - a.y) / (d.y - c.y).max(1e-6);
    if !(0.8..1.25).contains(&k) || (((a + b) / 2.) - ((c + d) / 2.)).length() > (b - a).length() * 0.5 {
        s.transform(Mat4::from_translation(((a + b) / 2.).with_y(a.y)) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-((c + d) / 2.).with_y(c.y)));
    }
    // long limbs need points in between to bend
    let lively = !stiff && old.joints.len() > 1;
    if lively { let now: usize = s.parts.iter().map(|p| p.tris.len()).sum(); s.finer((b.y - a.y) / 9., (now * 2).max(2500)); }
    let same = if lively { Landmarks::of(old, &s) } else { Landmarks::none() };
    s.joints = old.joints.clone();
    let mut near: Vec<(Vec3, [(u16, f32); 4])> = old.parts.iter().flat_map(|p| p.tris.iter().flatten()).map(|v| (v.pos, v.bones)).collect();
    near.sort_by(|a, b| a.0.to_array().partial_cmp(&b.0.to_array()).unwrap()); near.dedup_by(|a, b| a.0 == b.0);
    if near.is_empty() { return Err("The old model has no points to go by.".into()); }
    let hang = |p: Vec3| -> [(u16, f32); 4] {
        let mut best = [(f32::MAX, 0usize); 4];
        for (i, q) in near.iter().enumerate() { let d = q.0.distance_squared(p); if d < best[3].0 { best[3] = (d, i); best.sort_by(|a, b| a.0.total_cmp(&b.0)); } }
        let mut sum: Vec<(u16, f32)> = vec![];
        for (d, i) in best { if d == f32::MAX { continue; } let w = 1. / (d.sqrt() + 0.5); for (b, x) in near[i].1 { if x > 0. { match sum.iter_mut().find(|s| s.0 == b) { Some(s) => s.1 += w * x, None => sum.push((b, w * x)) } } } }
        sum.sort_by(|a, b| b.1.total_cmp(&a.1)); sum.truncate(3);
        let t: f32 = sum.iter().map(|x| x.1).sum(); let mut o = [(0, 0.); 4]; for (o, x) in o.iter_mut().zip(sum) { *o = (x.0, x.1 / t); } o
    };
    for p in &mut s.parts {
        let mut spots: HashMap<[i32; 3], usize> = HashMap::new(); let mut list = vec![];
        let key = |p: Vec3| (p * 16.).round().as_ivec3().to_array();
        for v in p.tris.iter().flatten() { spots.entry(key(v.pos)).or_insert_with(|| { list.push(v.pos); list.len() - 1 }); }
        let mut w: Vec<_> = list.par_iter().map(|p| hang(same.old(*p))).collect();
        if stiff || lively {
            let mut up: Vec<usize> = (0..list.len()).collect();
            fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
            for t in &p.tris { let k = t.map(|v| spots[&key(v.pos)]); for j in 1..3 { let (a, b) = (root(&mut up, k[0]), root(&mut up, k[j])); up[a.max(b)] = a.min(b); } }
            let mut votes: HashMap<usize, HashMap<u16, f32>> = HashMap::new();
            for (i, w) in w.iter().enumerate() { let r = root(&mut up, i); for (b, x) in w { *votes.entry(r).or_default().entry(*b).or_default() += x; } }
            for i in 0..w.len() { let r = root(&mut up, i); let sum: f32 = votes[&r].values().sum(); if lively && votes[&r].values().all(|v| *v < sum * 0.62) { continue; } let b = votes[&r].iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0))).unwrap().0; w[i] = [(*b, 1.), (0, 0.), (0, 0.), (0, 0.)]; }
        }
        // every limb goes to where its joint is on the original
        for v in p.tris.iter_mut().flatten() { v.bones = w[spots[&key(v.pos)]]; let by: Vec3 = v.bones.iter().filter(|b| b.1 > 0.).map(|(b, x)| { let j = old.joints[*b as usize].world.w_axis.truncate(); (j - same.new(j)) * *x }).sum(); v.pos += by; }
    }
    Ok((s, false))
}
/// Heights and widths that belong together on two bodies standing with their arms out.
struct Landmarks { up: Vec<(f32, f32)>, wide: f32, mid: f32 }
impl Landmarks {
    fn none() -> Self { Self { up: vec![], wide: 1., mid: 0. } }
    fn of(old: &Scene, new: &Scene) -> Self {
        let arms = |s: &Scene| -> Option<(f32, f32)> {
            let (a, b) = s.bounds(); let (half, mid) = ((b.x - a.x) / 2., (a.x + b.x) / 2.); if half * 2. < (b.y - a.y) * 0.65 { return None; }
            let l: Vec<f32> = s.parts.iter().flat_map(|p| p.tris.iter().flatten()).filter(|v| (v.pos.x - mid).abs() > half * 0.7).map(|v| v.pos.y).collect();
            // arms that hang down aren't a T
            let (lo, hi) = l.iter().fold((f32::MAX, f32::MIN), |a, y| (a.0.min(*y), a.1.max(*y))); if hi - lo > (b.y - a.y) * 0.4 { return None; }
            Some((l.iter().sum::<f32>() / l.len() as f32, half))
        };
        let ((a, b), (c, d)) = (old.bounds(), new.bounds());
        let mut up = vec![(a.y, c.y), (b.y, d.y)]; let mut wide = 1.;
        if let (Some(o), Some(n)) = (arms(old), arms(new)) { up.insert(1, (o.0, n.0)); wide = o.1 / n.1; }
        Self { up, wide, mid: (a.x + b.x) / 2. }
    }
    fn along(&self, y: f32, back: bool) -> f32 {
        let l: Vec<(f32, f32)> = self.up.iter().map(|p| if back { (p.1, p.0) } else { *p }).collect(); if l.len() < 2 { return y; }
        let i = (1..l.len() - 1).find(|i| y < l[*i].0).unwrap_or(l.len() - 1); let (p, q) = (l[i - 1], l[i]);
        p.1 + (y - p.0) * (q.1 - p.1) / (q.0 - p.0).max(1e-3)
    }
    /// The place on the old body that matches one on the new.
    fn old(&self, p: Vec3) -> Vec3 { Vec3::new((p.x - self.mid) * self.wide + self.mid, self.along(p.y, true), p.z) }
    fn new(&self, p: Vec3) -> Vec3 { if self.up.is_empty() { return p; } Vec3::new((p.x - self.mid) / self.wide + self.mid, self.along(p.y, false), p.z) }
}
/// Blender adds .001 to names it has seen before.
fn plain(n: &str) -> &str { n.split('.').next().unwrap_or(n) }
/// Bends a body on its bones, for the copies of a model that stand still.
pub fn bend(s: &Scene, to: &[Mat4]) -> Scene {
    let mut s = s.clone();
    let m: Vec<Mat4> = s.joints.iter().zip(to).map(|(j, t)| *t * j.world.inverse()).collect();
    for v in s.parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) {
        let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO); let mut w = 0.;
        for (b, x) in v.bones { if x > 0. && let Some(m) = m.get(b as usize) { p += m.transform_point3(v.pos) * x; n += m.transform_vector3(v.nrm) * x; w += x; } }
        if w > 0. { *v = Point { pos: p / w, nrm: n.normalize_or(v.nrm), bones: [(0, 1.), (0, 0.), (0, 0.), (0, 0.)], ..*v }; }
    }
    s.joints.truncate(1); s
}
/// Takes the old looks off a model and puts the new ones on. `keep` says which old materials stay.
pub fn wear(b: &mut Brres, model: &str, s: &Scene, most: u32, keep: &dyn Fn(&str) -> bool) -> Res<()> {
    let mut m = Mdl::read(b, Some(model))?;
    let old: Vec<String> = m.mats.iter().filter_map(|x| x.layers.first().map(|l| l.0.clone())).collect();
    let gone: Vec<usize> = (0..m.objs.len()).filter(|o| !m.draws.iter().any(|d| d.obj == *o && keep(&m.mats[d.mat].block.name))).collect();
    m.remove_objs(&gone);
    let mut s = s.clone();
    for x in &mut s.mats { x.paint.lit = true; x.paint.fog = true; }
    let names: Vec<Option<u16>> = s.joints.iter().map(|j| m.bones.iter().position(|b| b.block.name == j.name).map(|i| i as u16)).collect();
    let alone = m.bones.len() == 1;
    // a lone bone may not sit at zero
    if alone { let w = m.world()[0]; for v in s.parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) { v.bones = [(0, 1.), (0, 0.), (0, 0.), (0, 0.)]; } _ = w; }
    s.fill(&mut m, b, most, &|i| if alone { Some(0) } else { names.get(i).copied().flatten() })?;
    m.spare.clear(); m.tidy();
    let made = m.write();
    b.put(MODELS, model, Some(&made))?;
    // pictures nobody wears any more only cost memory; numbered ones belong to blinking eyes
    let models: Vec<String> = b.list(MODELS).map(|f| f.name.clone()).collect();
    let mut used = vec![]; for n in &models { if let Ok(m) = Mdl::read(b, Some(n)) { used.extend(m.mats.into_iter().flat_map(|x| x.layers).map(|l| l.0)); } else { return Ok(()); } }
    for o in old { if !used.contains(&o) && !o.contains('.') && b.list(PICTURES).any(|f| f.name == o) { b.put(PICTURES, &o, None)?; } }
    Ok(())
}
