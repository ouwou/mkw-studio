//! Movements of bones: read, changed, written, and exchanged with Blender and other 3D programs.
use std::collections::HashMap;

use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::anim::{Curve, Key, Made, Motion, MoveTrack, begin, done, keys, motion};
use crate::brres::{B, Bone, Brres, Res, pose};
use crate::import::Takes;
use crate::mdl::Mdl;

pub const MOVES: &str = "AnmChr(NW4R)";
pub fn list(b: &Brres) -> Vec<String> { b.list(MOVES).map(|f| f.name.clone()).collect() }
pub fn read(b: &Brres, name: &str) -> Res<Motion> { let f = b.list(MOVES).find(|f| f.name == name).ok_or_else(|| format!("There's no movement called {name}. There are: {}.", list(b).join(", ")))?; motion(B(&b.bytes), f.at, name) }
/// Puts a movement into a file, in place of the one called `old` if there is one. None takes it away.
pub fn put(b: &mut Brres, old: Option<&str>, m: Option<&Motion>) -> Res<()> {
    let version = b.list(MOVES).next().and_then(|f| B(&b.bytes).u32(f.at + 8).ok()).filter(|v| (4..=5).contains(v)).unwrap_or(5);
    if let Some(o) = old && m.is_none_or(|m| m.name != o) { if m.is_some_and(|m| b.list(MOVES).any(|f| f.name == m.name)) { return Err(format!("There's a movement called \"{}\" already.", m.unwrap().name)); } b.put(MOVES, o, None)?; }
    if let Some(m) = m { b.put(MOVES, &m.name, Some(&m.write(version)))?; } Ok(())
}
const PARTS: [(u32, u32, u32, u32, u32); 3] = [(22, 4, 13, 25, 7), (23, 5, 16, 27, 8), (24, 6, 19, 30, 9)];
impl Motion {
    pub fn write(&self, version: u32) -> Made {
        let mut o = begin(b"CHR0", version as usize); let five = version >= 5;
        o.u32(if five { 0x2C } else { 0x28 }); if five { o.u32(0); } o.name(0, &self.name); o.u32(0);
        o.u16(self.frames as usize); o.u16(self.tracks.len()); o.u32(self.repeats as usize); o.u32(self.rule as usize);
        let names: Vec<String> = self.tracks.iter().map(|t| t.bone.clone()).collect(); let spots = o.dict(&names); let mut later = vec![];
        for (t, spot) in self.tracks.iter().zip(spots) {
            o.land(spot); let e = o.here(); o.name(e, &t.bone);
            let all = |g: usize, v: f32| t.curves[g].as_ref().is_some_and(|c| c.iter().all(|c| *c == Curve::Fixed(v)));
            let (one, still, stay) = (all(0, 1.), all(1, 0.), all(2, 0.)); let gone = [one, still, stay];
            let mut c = 1 | t.rule | if one && still && stay { 2 } else { 0 } | if still && stay { 4 } else { 0 } | if one { 8 } else { 0 }; let mut out: Vec<&Curve> = vec![];
            for (g, (has, same, fixed, form, model)) in PARTS.into_iter().enumerate() {
                let Some(v) = &t.curves[g] else { c |= 1 << model; continue }; let even = v[0] == v[1] && v[1] == v[2]; if even { c |= 1 << same; }
                for (k, x) in v.iter().enumerate() { if matches!(x, Curve::Fixed(_)) { c |= 1 << (fixed + k as u32); } }
                if gone[g] { continue; } c |= 1 << has; if v.iter().any(|x| matches!(x, Curve::Keys(_))) { c |= 3 << form; } out.extend(&v[..if even { 1 } else { 3 }]);
            }
            o.u32(c as usize); for x in out { match x { Curve::Fixed(v) => o.f32(*v), Curve::Keys(k) => { later.push((o.here(), e, k)); o.u32(0); } } }
        }
        for (at, e, k) in later { let h = o.here(); o.put(at, h - e); keys(&mut o, k); } done(o)
    }
    /// Runs slower or faster: everything keeps its shape.
    pub fn stretch(&mut self, frames: u16) { let k = frames as f32 / self.frames.max(1) as f32; for c in self.tracks.iter_mut().flat_map(|t| t.curves.iter_mut().flatten().flatten()) { c.stretch(k); } self.frames = frames; }
    /// Keeps only what lies between two moments, both included.
    pub fn cut(&mut self, from: u16, to: u16) { let to = to.min(self.frames).max(from + 1); for c in self.tracks.iter_mut().flat_map(|t| t.curves.iter_mut().flatten().flatten()) { if let Curve::Keys(_) = c { let v: Vec<f32> = (from..=to).map(|f| c.at(f as f32)).collect(); *c = fit(&v, 0.002); } } self.frames = to - from; }
    /// Backwards.
    pub fn turn_round(&mut self) { let n = self.frames as f32; for c in self.tracks.iter_mut().flat_map(|t| t.curves.iter_mut().flatten().flatten()) { if let Curve::Keys(k) = c { for x in k.iter_mut() { x.at = n - x.at; x.slope = -x.slope; } k.reverse(); } } }
    /// Gives one bone a value at one moment: scale, turn or place. The curve goes smoothly through it.
    pub fn set(&mut self, bone: &Bone, part: usize, axis: usize, at: f32, value: f32) {
        let i = match self.tracks.iter().position(|t| t.bone == bone.name) { Some(i) => i, None => { self.tracks.push(MoveTrack { bone: bone.name.clone(), curves: [None, None, None], rule: 0 }); self.tracks.len() - 1 } };
        let rest = [bone.scale, bone.rot, bone.trans][part]; let c = &mut self.tracks[i].curves[part].get_or_insert_with(|| rest.to_array().map(Curve::Fixed))[axis];
        let mut l: Vec<(f32, f32)> = match c { Curve::Fixed(v) => vec![(0., *v), (self.frames as f32, *v)], Curve::Keys(k) => k.iter().map(|k| (k.at, k.value)).collect() };
        l.retain(|x| (x.0 - at).abs() > 0.5); let i = l.partition_point(|x| x.0 < at); l.insert(i, (at, value)); let before = c.clone(); let mut new = Curve::through(&l);
        // points further away keep the way they had
        if let (Curve::Keys(n), Curve::Keys(o)) = (&mut new, &before) { for (k, x) in n.iter_mut().enumerate() { if k.abs_diff(i) > 1 && let Some(y) = o.iter().find(|y| y.at == x.at) { x.slope = y.slope; } } } *c = new;
    }
    /// Takes the point at a moment away.
    pub fn unset(&mut self, bone: &str, part: usize, axis: usize, at: f32) { if let Some(c) = self.tracks.iter_mut().find(|t| t.bone == bone).and_then(|t| t.curves[part].as_mut()) { let now = c[axis].at(at); if let Curve::Keys(k) = &mut c[axis] { k.retain(|x| (x.at - at).abs() > 0.5); if k.len() < 2 { c[axis] = Curve::Fixed(k.first().map_or(now, |k| k.value)); } } } }
    /// The way of the bones that both models have, on the other one: turns are kept, places follow the other's size.
    pub fn onto(&self, from: &[Bone], to: &[Bone]) -> Motion {
        let mut m = self.clone(); m.tracks.retain(|t| to.iter().any(|b| b.name == t.bone));
        for t in &mut m.tracks { let (Some(a), Some(b)) = (from.iter().find(|x| x.name == t.bone), to.iter().find(|x| x.name == t.bone)) else { continue }; let k = if a.trans.length() > 1e-3 { b.trans.length() / a.trans.length() } else { 1. }; if let Some(c) = &mut t.curves[2] { for (i, c) in c.iter_mut().enumerate() { let (p, q) = (a.trans[i], b.trans[i]); let f = |v: f32| q + (v - p) * k; match c { Curve::Fixed(v) => *v = f(*v), Curve::Keys(l) => for x in l { x.value = f(x.value); x.slope *= k; } } } } }
        m
    }
    /// If its end leads back into its beginning.
    pub fn round(&self, bones: &[Bone]) -> bool { let (a, b) = (self.pose(bones, 0.), self.pose(bones, self.frames as f32)); a.iter().zip(&b).all(|(a, b)| { let d = (a.rot - b.rot).map(|v| (v + 180.).rem_euclid(360.) - 180.); d.abs().max_element() < 1. && (a.trans - b.trans).length() < 0.5 && (a.scale - b.scale).length() < 0.01 }) }
}
/// A curve with few points that stays within `far` of a value for every frame.
pub fn fit(v: &[f32], far: f32) -> Curve {
    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |a, x| (a.0.min(*x), a.1.max(*x))); if v.is_empty() { return Curve::Fixed(0.); } if hi - lo <= far { return Curve::Fixed(v[0]); }
    let n = v.len() - 1; let slope = |i: usize| if i == 0 { v[1] - v[0] } else if i == n { v[n] - v[n - 1] } else { (v[i + 1] - v[i - 1]) / 2. }; let key = |i: usize| Key { at: i as f32, value: v[i], slope: slope(i) };
    let mut out = vec![key(0)]; let mut todo = vec![(0, n)]; while let Some((a, b)) = todo.pop() { let c = Curve::Keys(vec![key(a), key(b)]); let worst = (a + 1..b).map(|i| (i, (c.at(i as f32) - v[i]).abs())).max_by(|x, y| x.1.total_cmp(&y.1)); match worst { Some((i, d)) if d > far => { todo.push((i, b)); todo.push((a, i)); } _ => out.push(key(b)) } }
    Curve::Keys(out)
}
/// How movements from another program are taken in.
#[derive(Clone, Default)]
pub struct Bring { /** Game units for one unit of the file; found out by itself if left out. */ pub size: Option<f32>, /** Only turns, for a body with other proportions; found out if left out. */ pub turns: Option<bool>, /** Bones with other names: theirs, the game's. */ pub names: HashMap<String, String> }
fn bare(n: &str) -> String { let n = n.rsplit(':').next().unwrap_or(n); let n = n.split_once('.').map_or(n, |x| if x.1.bytes().all(|c| c.is_ascii_digit()) { x.0 } else { n }); n.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }
/// What was found while taking movements in.
pub struct Brought { pub moves: Vec<Motion>, pub bones: usize, pub size: f32, pub turns: bool, pub unknown: Vec<String> }
/// Every animation of a glTF file, for these bones.
pub fn bring(t: &Takes, bones: &[Bone], how: &Bring) -> Res<Brought> {
    if t.clips.is_empty() { return Err("There are no animations in this file.".into()); } let rest = pose(bones);
    // which node of the file moves which bone
    let find = |name: &str| how.names.get(name).and_then(|n| bones.iter().position(|b| b.name == *n)).or_else(|| bones.iter().position(|b| b.name == name)).or_else(|| bones.iter().position(|b| bare(&b.name) == bare(name)));
    let mut pair: Vec<Option<usize>> = vec![None; bones.len()]; for (i, n) in t.nodes.iter().enumerate() { if let Some(b) = find(&n.name) && (pair[b].is_none() || t.nodes[i].bind.is_some() && t.nodes[pair[b].unwrap()].bind.is_none()) { pair[b] = Some(i); } }
    let moved: Vec<usize> = t.clips.iter().flat_map(|c| c.ways.iter().map(|w| w.node)).collect(); let unknown: Vec<String> = { let mut l: Vec<String> = moved.iter().filter(|n| !pair.contains(&Some(**n))).map(|n| t.nodes[*n].name.clone()).collect(); l.sort(); l.dedup(); l };
    let known = pair.iter().flatten().count(); if known == 0 { return Err(format!("None of the moving parts has the name of a bone. The model's bones are: {}. The file has: {}.", bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", "), unknown.join(", "))); }
    let still = t.world(None, 0.); let bind: Vec<Mat4> = t.nodes.iter().enumerate().map(|(i, n)| n.bind.unwrap_or(still[i])).collect();
    let both: Vec<(Vec3, Vec3)> = pair.iter().enumerate().filter_map(|(b, n)| Some((bind[(*n)?].w_axis.truncate(), rest[b].w_axis.truncate()))).collect(); let n = both.len() as f32; let (ma, mb) = (both.iter().map(|p| p.0).sum::<Vec3>() / n, both.iter().map(|p| p.1).sum::<Vec3>() / n);
    let (sa, sb) = (both.iter().map(|p| p.0.distance(ma)).sum::<f32>(), both.iter().map(|p| p.1.distance(mb)).sum::<f32>()); let k = how.size.unwrap_or(if both.len() < 2 || sa < 1e-5 || sb < 1e-3 { 100. } else { let k = sb / sa; if (k / 100. - 1.).abs() < 0.03 { 100. } else if (k - 1.).abs() < 0.03 { 1. } else { k } });
    let odd = both.iter().map(|p| ((p.0 - ma) * k).distance(p.1 - mb)).sum::<f32>() / sb.max(1e-3); let turns = how.turns.unwrap_or(both.len() > 2 && odd > 0.08); let s = Mat4::from_scale(Vec3::splat(k)); let back = s.inverse();
    let fix: Vec<Option<Mat4>> = pair.iter().enumerate().map(|(b, n)| n.map(|n| bind[n].inverse() * back * rest[b])).collect(); let mut out = vec![];
    for (ci, clip) in t.clips.iter().enumerate() {
        let frames = (clip.length * 60.).round().clamp(1., 36000.) as usize; let mut v: Vec<[Vec<f32>; 9]> = vec![Default::default(); bones.len()];
        for f in 0..=frames {
            let w = t.world(Some(ci), (f as f32 / 60.).min(clip.length)); let mut now: Vec<Mat4> = vec![];
            for (b, bone) in bones.iter().enumerate() {
                let up = bone.parent.filter(|p| *p < b).map(|p| now[p]).unwrap_or(Mat4::IDENTITY); let r = bone.rot * (std::f32::consts::PI / 180.); let own = Mat4::from_scale_rotation_translation(bone.scale, Quat::from_euler(EulerRot::ZYX, r.z, r.y, r.x), bone.trans);
                let Some((n, x)) = pair[b].zip(fix[b]) else { now.push(up * own); continue }; let mut l = up.inverse() * (s * w[n] * x); let (sc, q, tr) = l.to_scale_rotation_translation();
                if turns { let place = if bone.parent.is_none() || pair[bone.parent.unwrap()].is_none() { tr } else { bone.trans }; l = Mat4::from_scale_rotation_translation(bone.scale, q, place); }
                let (sc, tr) = if turns { (bone.scale, l.w_axis.truncate()) } else { (sc, tr) }; let (z, y, x) = q.normalize().to_euler(EulerRot::ZYX); let mut e = Vec3::new(x, y, z) * (180. / std::f32::consts::PI);
                // the same turn can be said in several ways; the nearest to the one before is meant
                let last = |g: usize| Vec3::from(std::array::from_fn(|i| v[b][g + i].last().copied().unwrap_or(bone.rot[i]))); let was = last(3); let near = |e: Vec3| Vec3::from(std::array::from_fn(|i| e[i] + ((was[i] - e[i]) / 360.).round() * 360.)); let (p, q) = (near(e), near(Vec3::new(e.x + 180., 180. - e.y, e.z + 180.))); e = if q.distance_squared(was) < p.distance_squared(was) - 1e-3 { q } else { p };
                for (g, x) in [sc, e, tr].into_iter().enumerate() { for i in 0..3 { v[b][g * 3 + i].push(x[i]); } } now.push(up * l);
            }
        }
        let tracks = bones.iter().zip(&v).filter(|(_, v)| !v[0].is_empty()).map(|(b, v)| { let part = |g: usize, far: f32, rest: Vec3| -> Option<[Curve; 3]> { let c: [Curve; 3] = std::array::from_fn(|i| match fit(&v[g * 3 + i], far) { Curve::Fixed(x) if (x - rest[i]).abs() < far => Curve::Fixed(rest[i]), c => c }); Some(c) }; MoveTrack { bone: b.name.clone(), curves: [part(0, 0.001, b.scale), part(1, 0.05, b.rot), part(2, 0.01, b.trans)], rule: 0 } }).collect();
        let mut name: String = clip.name.chars().map(|c| if c.is_ascii_alphanumeric() || "_-.".contains(c) { c } else { '_' }).take(48).collect(); if name.is_empty() { name = format!("move{}", ci + 1); } let base = name.clone(); let mut i = 2; while out.iter().any(|m: &Motion| m.name == name) { name = format!("{base}_{i}"); i += 1; }
        let mut m = Motion { name, frames: frames as u16, repeats: false, rule: 0, tracks }; m.repeats = m.round(bones); out.push(m);
    }
    Ok(Brought { moves: out, bones: known, size: k, turns, unknown })
}
/// Changes how a bone sits while nothing moves. `stay` keeps the body where it is; without it the body goes along.
pub fn set_rest(m: &mut Mdl, i: usize, v: [Vec3; 3], stay: bool) -> Res<()> {
    let old = m.world(); let mix = m.mixes(); if i >= m.bones.len() { return Err("There's no such bone.".into()); } if !v.iter().all(|v| v.is_finite()) || v[0].abs().min_element() < 1e-4 { return Err("A bone's size can't be zero.".into()); }
    m.rest_of(i, v); let new = m.world(); let (nodes, objs) = (m.nodes.clone(), m.objs.len());
    let to: Vec<Option<Mat4>> = (0..nodes.len()).map(|n| if nodes[n] >= 0 { let b = nodes[n] as usize; stay.then(|| new[b].inverse() * old[b]) } else if stay { None } else { mix.get(&(n as u16)).map(|l| l.iter().fold(Mat4::ZERO, |a, (g, w)| { let b = nodes.get(*g as usize).copied().unwrap_or(0).max(0) as usize; a + new[b] * old[b].inverse() * *w })) }.filter(|m| !m.abs_diff_eq(Mat4::IDENTITY, 1e-5))).collect();
    for o in 0..objs { let mut g = m.geo(o)?; let mut any = false; for c in g.tris.iter_mut().flatten() { if let Some(Some(t)) = to.get(c.node as usize) { c.pos = t.transform_point3(c.pos); c.nrm = t.inverse().transpose().transform_vector3(c.nrm).normalize_or(c.nrm); any = true; } } if any { let n = m.objs[o].name.clone(); m.set_geo(Some(o), &n, &g)?; } } Ok(())
}
pub fn rest(m: &Mdl, i: usize) -> [Vec3; 3] { let d = B(&m.bones[i].block.data); [0x20, 0x2C, 0x38].map(|a| d.v3(a).unwrap_or_default()) }
#[cfg(test)]
mod tests {
    use super::*;
    use mkw_formats::archive::Archive;
    fn game() -> Option<std::path::PathBuf> { let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files"); p.is_dir().then_some(p) }
    fn files(n: &str) -> Vec<(String, Brres)> { let Some(g) = game() else { return vec![] }; let a = Archive::parse(&std::fs::read(g.join(n)).unwrap()).unwrap(); a.entries.iter().filter_map(|e| Some((e.path.clone(), Brres::parse(e.data.as_ref().filter(|d| d.starts_with(b"bres"))?).ok()?))).collect() }
    fn bones(b: &Brres) -> Vec<Bone> { crate::brres::Model::load(b, None, &|_| None).unwrap().bones }
    fn apart(a: &[Bone], b: &[Bone]) -> f32 { pose(a).iter().zip(pose(b)).map(|(a, b)| a.to_cols_array().iter().zip(b.to_cols_array()).map(|(a, b)| (a - b).abs()).fold(0., f32::max)).fold(0., f32::max) }
    #[test]
    fn movements_are_written_as_the_game_has_them() {
        let (mut n, mut odd) = (0, std::collections::BTreeMap::<String, u32>::new());
        for f in ["Race/Kart/mdf_kart-mr.szs", "Race/Kart/lb_bike-kp.szs", "Race/Common.szs", "Race/Course/farm_course.szs", "Race/Course/senior_course.szs"] { for (path, b) in files(f) { for name in list(&b) {
            let at = b.list(MOVES).find(|x| x.name == name).unwrap().at; let d = B(&b.bytes); let version = d.u32(at + 8).unwrap(); let m = read(&b, &name).unwrap(); let mut c = Brres::parse(&b.bytes).unwrap(); put(&mut c, Some(&name), Some(&m)).unwrap(); let again = read(&c, &name).unwrap(); assert_eq!(m.frames, again.frames); assert_eq!((m.repeats, m.rule), (again.repeats, again.rule)); assert_eq!(m.tracks, again.tracks, "{f} {path} {name}");
            let e = B(&c.bytes); let at2 = c.list(MOVES).find(|x| x.name == name).unwrap().at; assert_eq!(e.u32(at2 + 8).unwrap(), version);
            for ((bone, x), (_, y)) in d.dict(at + d.u32(at + 0x10).unwrap() as usize).unwrap().into_iter().zip(e.dict(at2 + e.u32(at2 + 0x10).unwrap() as usize).unwrap()) { let (p, q) = (d.u32(x + 4).unwrap() & 0x01FF_FFFF, e.u32(y + 4).unwrap() & 0x01FF_FFFF); if p != q { *odd.entry(format!("game {p:07X} ours {q:07X} differ {:07X} v{version}", p ^ q)).or_default() += 1; } _ = bone; } n += 1;
        } } }
        println!("{n} movements, {odd:#?}"); assert!(odd.values().sum::<u32>() == 0, "flags differ: {odd:#?}");
    }
    #[test]
    fn movements_go_out_as_gltf_and_come_back() {
        for f in ["Race/Kart/mdf_kart-mr.szs", "Race/Kart/lb_bike-kp.szs"] { for (path, b) in files(f).into_iter().filter(|x| x.0.contains("driver")) {
            let own = bones(&b); let l: Vec<Motion> = list(&b).iter().map(|n| read(&b, n).unwrap()).collect(); let mut s = crate::scene::Scene::from_brres(&b, Some("model")).unwrap(); s.resize(0.01); let glb = crate::import::write_moving(&s, &l, 0.01).unwrap(); let t = crate::import::takes(&glb, std::path::Path::new(".")).unwrap(); let got = bring(&t, &own, &Bring::default()).unwrap(); assert!(!got.turns && got.size == 100. && got.bones == own.len(), "{} {} {}", got.size, got.turns, got.bones);
            for m in &got.moves { let o = l.iter().find(|x| x.name == m.name).unwrap(); assert_eq!(o.frames, m.frames); for f in 0..=m.frames { let d = apart(&o.pose(&own, f as f32), &m.pose(&own, f as f32)); assert!(d < 0.35, "{path} {} at {f}: {d}", m.name); } } let (a, z): (usize, usize) = (l.iter().map(|m| m.write(5)).map(|m| m.size()).sum(), got.moves.iter().map(|m| m.write(5)).map(|m| m.size()).sum()); println!("{path}: {} movements, {a} bytes before, {z} after", got.moves.len());
        } }
    }
    #[test]
    fn a_bone_moves_with_or_without_its_body() {
        for (_, b) in files("Race/Kart/mdf_kart-mr.szs").into_iter().filter(|x| x.0.contains("driver")) { for stay in [true, false] {
            let mut m = Mdl::read(&b, Some("model")).unwrap(); let i = m.bones.iter().position(|b| b.parent.is_some_and(|p| m.bones[p].parent.is_some())).unwrap(); let was = crate::scene::Scene::from_brres(&b, Some("model")).unwrap(); let mut v = rest(&m, i); v[2] += Vec3::new(3., 20., 0.); v[1].z += 30.; set_rest(&mut m, i, v, stay).unwrap(); assert!((rest(&m, i)[2] - v[2]).length() < 1e-4);
            let made = m.write(); let mut c = Brres::parse(&b.bytes).unwrap(); c.put(crate::mdl::MODELS, "model", Some(&made)).unwrap(); let now = crate::scene::Scene::from_brres(&c, Some("model")).unwrap(); let all = |s: &crate::scene::Scene| s.parts.iter().flat_map(|p| p.tris.iter().flatten().map(|v| v.pos)).collect::<Vec<_>>(); let (a, z) = (all(&was), all(&now)); assert_eq!(a.len(), z.len()); let far = z.iter().map(|v| a.iter().map(|w| w.distance_squared(*v)).fold(f32::MAX, f32::min)).fold(0., f32::max).sqrt(); if stay { assert!(far < 0.2, "the body moved {far}"); } else { assert!(far > 5., "the body stayed: {far}"); }
        } }
    }
}
