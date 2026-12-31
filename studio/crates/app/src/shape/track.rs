//! Changes to a track as a whole: mirrored, bigger or smaller, driven backwards, dressed anew, and freed of what nobody needs.
use mkw_formats::{kmp::heading, lap, objects};
use mkw_models::{anim::{Curve, new_picture_with}, motion};
use serde::{Deserialize, Serialize};

use super::*;
use crate::Tag;

/// Several changes that are undone together.
pub fn as_one<T>(c: &mut Course, name: String, f: impl FnOnce(&mut Course) -> Res<T>) -> Res<T> { let n = c.undo.len(); step(c, name, |c| { let r = f(c); c.undo.truncate(n + 1); r }) }
/// The models that are the track itself. The sky keeps its size.
const MODELS_OF: [&str; 4] = ["course_model.brres", "course_d_model.brres", "map_model.brres", "vrcorn_model.brres"];
fn scale_curve(c: &mut Curve, k: f32) { match c { Curve::Fixed(v) => *v *= k, Curve::Keys(l) => for x in l { x.value *= k; x.slope *= k; } } }
/// Mirrors a model left to right, or makes it bigger, with its bones and movements.
fn remake(b: &[u8], flip: bool, size: f32) -> Res<Vec<u8>> {
    let mut b = Brres::parse(b)?; let side = if flip { -1. } else { 1. }; let names: Vec<String> = b.list(MODELS).map(|f| f.name.clone()).collect();
    for n in names {
        let mut m = Mdl::read(&b, Some(&n))?;
        for i in 0..m.bones.len() { let [s, mut r, mut t] = motion::rest(&m, i); t *= size; if flip { t.x = -t.x; r.y = -r.y; r.z = -r.z; } m.rest_of(i, [s, r, t]); }
        for i in 0..m.objs.len() { let mut g = m.geo(i)?; for t in &mut g.tris { for v in t.iter_mut() { v.pos = v.pos * size * vec3(side, 1., 1.); v.nrm.x *= side; } if flip { t.swap(1, 2); } } let name = m.objs[i].name.clone(); m.set_geo(Some(i), &name, &g)?; }
        m.tidy(); let made = m.write(); b.put(MODELS, &n, Some(&made))?;
    }
    for n in motion::list(&b) { let mut m = motion::read(&b, &n)?; for t in &mut m.tracks { if let Some(p) = &mut t.curves[2] { for (k, c) in p.iter_mut().enumerate() { scale_curve(c, size * if k == 0 { side } else { 1. }); } } if flip && let Some(p) = &mut t.curves[1] { for c in &mut p[1..] { scale_curve(c, -1.); } } } motion::put(&mut b, Some(&n), Some(&m))?; }
    Ok(b.bytes)
}
/// Mirrors the whole track left to right, or makes it bigger or smaller: what is seen, what karts touch, and the race.
pub fn whole(c: &mut Course, flip: bool, size: f32) -> Res<()> {
    if !(0.05..=20.).contains(&size) { return Err("A track can be made from 0.05 to 20 times its size.".into()); }
    if !flip && size == 1. { return Err("That wouldn't change anything.".into()); }
    step(c, if flip { "mirror the track".into() } else { format!("make the track {size} times as big") }, |c| {
        let list: Vec<(&str, Vec<u8>)> = MODELS_OF.iter().filter_map(|n| Some((*n, c.doc.files.get(n)?.to_vec()))).collect();
        let made: Vec<(&str, Vec<u8>)> = list.into_par_iter().map(|(n, b)| { let k = if n.starts_with("vrcorn") { 1. } else { size }; if !flip && k == 1. { return Ok((n, b)); } remake(&b, flip, k).map(|b| (n, b)).map_err(|e| format!("{n}: {e}")) }).collect::<Res<_>>()?;
        for (n, b) in made { Arc::make_mut(&mut c.doc.files).set(n, b); }
        let side = if flip { -1. } else { 1. };
        let mut t = ground_of(c); for (q, _) in &mut t { for p in q.iter_mut() { *p = [p[0] * size * side, p[1] * size, p[2] * size]; } if flip { q.swap(1, 2); } } set_ground(c, &t)?;
        let at = |r: &mut Vec<u8>, o: usize| if r.len() >= o + 12 { let p = get_vec(r, o); set_vec(r, o, [p[0] * size * side, p[1] * size, p[2] * size]); }; let turn = |r: &mut Vec<u8>, o: usize| if flip && r.len() >= o + 12 { let p = get_vec(r, o); set_vec(r, o, [p[0], -p[1], -p[2]]); };
        let k = &mut c.doc.kmp;
        for t in [b"KTPT", b"JGPT", b"CNPT", b"MSPT"] { for r in k.rows_mut(t) { at(r, 0); turn(r, 12); } } for t in [b"ENPT", b"ITPT"] { for r in k.rows_mut(t) { at(r, 0); let w = get_f32(r, 12); set_f32(r, 12, w * size); } }
        for r in k.rows_mut(b"POTI") { for i in 0..(r.len() - 4) / 16 { at(r, 4 + i * 16); } } for r in k.rows_mut(b"GOBJ") { if mkw_formats::cond::is_question(r) { continue; } at(r, 4); turn(r, 16); } for r in k.rows_mut(b"AREA") { at(r, 4); turn(r, 16); let s = get_vec(r, 28); set_vec(r, 28, s.map(|v| v * size)); } for r in k.rows_mut(b"CAME") { at(r, 12); turn(r, 24); at(r, 44); at(r, 56); }
        for r in k.rows_mut(b"CKPT") { let v = [0, 4, 8, 12].map(|o| get_f32(r, o) * size); let l = if flip { [-v[2], v[3], -v[0], v[1]] } else { v }; for (i, x) in l.into_iter().enumerate() { set_f32(r, i * 4, x); } }
        if flip { for r in k.rows_mut(b"STGI") { r[1] ^= 1; } }
        c.reload_models(); c.lap = c.walk_lap(); if let Some(e) = c.broken.first() { return Err(e.clone()); } Ok(())
    })
}
/// One part of a path: its points in order, and which parts lead to it and away from it.
#[derive(Clone, Debug, PartialEq)]
struct Part { points: Vec<usize>, prev: Vec<usize>, next: Vec<usize> }
fn parts(k: &Kmp, t: &Tag) -> Vec<Part> { let n = k.rows(t).len(); k.rows(t).iter().map(|r| { let l = |a: usize| r[a..a + 6].iter().filter(|x| (**x as usize) < n).map(|x| *x as usize).collect(); Part { points: (r[0] as usize..r[0] as usize + r[1] as usize).collect(), prev: l(2), next: l(8) } }).collect() }
/// Turns paths round. `line` is a part that must stay the very first, as the finish line does.
fn turned(mut g: Vec<Part>, line: bool) -> Vec<Part> {
    if g.is_empty() { return g; } for p in &mut g { p.points.reverse(); std::mem::swap(&mut p.prev, &mut p.next); }
    // what came last before the start comes first now
    let mut first = g[0].next.first().copied().unwrap_or(0);
    if line {
        let own = g[0].points.pop().unwrap(); let n = g.len();
        if g[0].points.is_empty() { g[0].points.push(own); } else { let next = std::mem::take(&mut g[0].next); g.push(Part { points: vec![own], prev: vec![0], next }); for t in g[n].next.clone() { for p in &mut g[t].prev { if *p == 0 { *p = n; } } } g[0].next = vec![n]; }
        first = if g.len() > n { n } else { 0 };
        // with only one way on, the line belongs to it
        if let [t] = g[first].next[..] && t != first && g[t].prev == [first] { let mut l = std::mem::take(&mut g[first].points); l.append(&mut g[t].points); g[t].points = l; g[t].prev = std::mem::take(&mut g[first].prev); for p in g[t].prev.clone() { for x in &mut g[p].next { if *x == first { *x = t; } } } g[first].next.clear(); first = t; }
    }
    // numbers go along the way round
    let mut order = vec![first]; let mut i = 0; while i < order.len() { for t in g[order[i]].next.clone() { if !order.contains(&t) { order.push(t); } } i += 1; } for t in 0..g.len() { if !order.contains(&t) && !g[t].points.is_empty() { order.push(t); } }
    let to = |l: &[usize]| l.iter().filter_map(|x| order.iter().position(|o| o == x)).collect::<Vec<_>>(); order.iter().map(|o| Part { points: g[*o].points.clone(), prev: to(&g[*o].prev), next: to(&g[*o].next) }).collect()
}
/// Writes paths back; answers the new number of every point.
fn put_parts(k: &mut Kmp, points: &Tag, groups: &Tag, g: &[Part]) -> HashMap<usize, usize> {
    let old = k.rows(points).to_vec(); let was = k.rows(groups).to_vec(); let mut map = HashMap::new(); let (mut l, mut h) = (vec![], vec![]);
    for (i, p) in g.iter().enumerate() { let mut r = was.get(i).cloned().unwrap_or(vec![0; 16]); r[0] = l.len() as u8; r[1] = p.points.len() as u8; r[2..14].fill(255); for (a, x) in [(2, &p.prev), (8, &p.next)] { for (j, v) in x.iter().take(6).enumerate() { r[a + j] = *v as u8; } } h.push(r); for q in &p.points { map.insert(*q, l.len()); l.push(old[*q].clone()); } }
    *k.rows_mut(points) = l; *k.rows_mut(groups) = h; map
}
/// Turns every ramp that stands by itself half way round. Answers how many, and how many are part of something larger.
fn turn_ramps(c: &mut Course, file: &str) -> Res<(usize, usize)> {
    let (mut done, mut left) = (0, 0); let mut l: Vec<(Vec3, Vec3)> = vec![]; let mut over: BTreeSet<u32> = BTreeSet::new(); let grown = |b: &(Vec3, Vec3)| (b.0 - vec3(160., 400., 160.), b.1 + vec3(160., 160., 160.));
    // boosts, and whatever is steep enough to do tricks on
    for i in 0..c.tris.len() as u32 {
        let (t, f) = (c.tris[i as usize], c.flags[i as usize]); if over.contains(&i) || !(matches!(f & 31, 6 | 7) || f & 0x2000 != 0 && matches!(f & 31, 0..=5 | 8 | 23) && (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y).y < 0.992) { continue; }
        let p = ground_piece(c, i); let (lo, hi) = p.iter().flat_map(|i| c.tris[*i as usize]).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p))); over.extend(p); if (hi - lo).with_y(0.).max_element() > 7000. { left += 1; continue; } l.push((lo, hi));
    }
    // a panel on a ramp goes with it
    let mut i = 0; while i < l.len() { let a = grown(&l[i]); match (i + 1..l.len()).find(|j| a.0.cmple(l[*j].1).all() && a.1.cmpge(l[*j].0).all() && (l[i].0.min(l[*j].0) - l[i].1.max(l[*j].1)).with_y(0.).abs().max_element() < 9000.) { Some(j) => { let b = l.remove(j); l[i] = (l[i].0.min(b.0), l[i].1.max(b.1)); i = 0; } None => i += 1 } }
    for b in l {
        let m = mesh(c, file)?; let (a, b) = grown(&b); let inside = |t: &Tri| t.iter().all(|p| p.cmpge(a).all() && p.cmple(b).all());
        let mut out = vec![false; m.pieces as usize]; for f in &m.faces { if !inside(&f.p) { out[f.piece as usize] = true; } } let faces: BTreeSet<u32> = m.faces.iter().enumerate().filter(|f| !out[f.1.piece as usize]).map(|f| f.0 as u32).collect();
        // a flat panel that is only painted on the road needs no turning when nothing of its own is seen there
        if faces.is_empty() { if b.y - a.y > 620. { left += 1; } continue; }
        let on = Chosen { faces, ground: c.tris.iter().enumerate().filter(|t| inside(t.1)).map(|t| t.0 as u32).collect(), ..Default::default() }; change(c, m, &on, &Move { turn: Vec3::Y * 180., ..Default::default() }, &With { race: false, ..Default::default() }, "turn a ramp")?; done += 1;
    }
    Ok((done, left))
}
/// Lets the race go the other way round, keeping every checkpoint, path, split and respawn. Answers what still only works in the old direction.
pub fn reverse(c: &mut Course) -> Res<Vec<String>> {
    if c.doc.kmp.rows(b"CKPT").len() < 3 || c.doc.kmp.rows(b"ENPT").is_empty() { return Err("This track has no lap to turn round.".into()); }
    as_one(c, "drive the other way round".into(), |c| {
        let k = &mut c.doc.kmp; let line = k.rows(b"CKPT")[0].clone(); let mid = vec3((get_f32(&line, 0) + get_f32(&line, 8)) / 2., 0., (get_f32(&line, 4) + get_f32(&line, 12)) / 2.);
        for (p, g) in [(b"ENPT", b"ENPH"), (b"ITPT", b"ITPH")] { let new = turned(parts(k, g), false); let map = put_parts(k, p, g, &new); if p == b"ENPT" { for r in k.rows_mut(b"AREA") { if let Some(b) = r.get_mut(45) && let Some(n) = map.get(&(*b as usize)) { *b = *n as u8; } } } }
        let new = turned(parts(k, b"CKPH"), true); put_parts(k, b"CKPT", b"CKPH", &new); let most = k.rows(b"CKPT").iter().map(|r| r[17] as i8).max().unwrap_or(0);
        for r in k.rows_mut(b"CKPT") { let (a, b) = (r[..8].to_vec(), r[8..16].to_vec()); r[..8].copy_from_slice(&b); r[8..16].copy_from_slice(&a); if r[17] as i8 > 0 { r[17] = (most + 1 - r[17] as i8) as u8; } }
        let round = |r: &mut Vec<u8>, o: usize| { let v = get_vec(r, o); set_vec(r, o, [-v[0], (v[1] + 360.).rem_euclid(360.) - 180., v[2]]); };
        for r in k.rows_mut(b"JGPT") { round(r, 12); }
        for r in k.rows_mut(b"KTPT") { let a = heading(get_vec(r, 12)).to_radians(); let f = vec3(a.sin(), 0., a.cos()); let p: Vec3 = get_vec(r, 0).into(); let s = (mid - p).with_y(0.).dot(f); if s.abs() < 12_000. { set_vec(r, 0, (p + f * s * 2.).into()); } round(r, 12); }
        c.renumber(*b"CKPT", usize::MAX >> 1, 1); let up = { let g = lap::Ground::new(ground_of(c)); c.doc.kmp.rows(b"KTPT").iter().map(|r| { let p = get_vec(r, 0); g.at(p, 3000.).map(|h| h.0) }).collect::<Vec<_>>() }; for (r, y) in c.doc.kmp.rows_mut(b"KTPT").iter_mut().zip(up) { if let Some(y) = y { set_f32(r, 4, y); } }
        c.lap = c.walk_lap(); let k = &c.doc.kmp; let mut say = vec![]; let n = k.rows(b"CNPT").len(); if n > 0 { say.push(format!("{n} cannon goals still lead the old way: move them, and the cannon ground, to the other end.")); }
        let file = MODELS_OF[..2].iter().find(|n| c.doc.files.get(n).is_some()); let (done, left) = match file { Some(f) => turn_ramps(c, f)?, None => (0, 0) }; if done > 0 { say.push(format!("{done} ramps and boosts were turned as well.")); } if left > 0 { say.push(format!("{left} ramps are part of the road and still face the old way.")); } if c.flags.iter().any(|f| f & 31 == 0x0B) { say.push("Moving ground still moves the old way.".into()); } Ok(say)
    })
}

// ---- a new look
pub const PARTS: [&str; 4] = ["Road", "Land", "Walls", "As it is"];
/// What a material is used for on the track: 0 road, 1 land, 2 walls, 3 anything else.
pub fn roles(c: &Course, m: &Mesh) -> Vec<usize> {
    let g = lap::Ground::new(ground_of(c)); let matters: Vec<_> = (0..m.mdl.mats.len()).map(|i| m.mdl.matter(i)).collect(); let mut n = vec![[0f32; 4]; m.mdl.mats.len()]; let mut seen = vec![0usize; n.len()];
    let many = { let mut l = vec![0usize; n.len()]; for f in &m.faces { if let Some(x) = m.mat[f.obj as usize] { l[x] += 1; } } l };
    for f in &m.faces { let Some(x) = m.mat[f.obj as usize] else { continue }; seen[x] += 1; if seen[x] % (many[x] / 300 + 1) != 0 { continue; } let d = -(f.p[1] - f.p[0]).cross(f.p[2] - f.p[0]); let area = d.length(); if area < 1. { continue; } let up = d.y / area; let mid = (f.p[0] + f.p[1] + f.p[2]) / 3.;
        let k = if up.abs() < 0.5 { 2 } else { match g.at(mid.to_array(), 60.).map(|h| g.tris[h.1 as usize].1 & 31) { Some(0 | 1 | 0x17 | 0x1D) => 0, Some(2..=5) => 1, Some(_) => 3, None => if up > 0. { 1 } else { 3 } } }; n[x][k] += area; }
    // glass, holes and glow are pictures of something, like leaves and lights
    let own = |n: &str| { let n = n.to_lowercase(); ["start", "goal", "finish", "line", "arrow", "yaji", "sign", "kanban", "logo", "dash", "boost", "banner", "flag", "item", "light", "lamp"].iter().any(|w| n.contains(w)) };
    n.iter().zip(&matters).enumerate().map(|(i, (n, x))| if own(&m.mdl.mats[i].block.name) || x.as_ref().is_none_or(|x| x.late || x.test[0].0 != 7 && x.test[0].1 > 0 || x.sheets.iter().any(|s| s.from == 8)) { 3 } else { let best = (0..4).max_by(|a, b| n[*a].total_cmp(&n[*b])).unwrap(); if n[best] <= 0. { 3 } else { best } }).collect()
}
/// Gives materials one of the painted pictures instead of their own, at a size that suits. Shading in the points stays.
pub fn repaint(c: &mut Course, m: Mesh, to: &[(usize, String)], tile: f32) -> Res<usize> {
    let mut m = m; let mut n = 0;
    let dense: HashMap<usize, f32> = { let mut l: HashMap<usize, (f32, f32)> = HashMap::new(); for f in &m.faces { let Some(x) = m.mat[f.obj as usize] else { continue }; let u = m.geos[f.obj as usize].tris[f.tri as usize].map(|v| Vec2::from(v.uv[0])); let e = l.entry(x).or_default(); e.0 += (u[1] - u[0]).perp_dot(u[2] - u[0]).abs(); e.1 += (f.p[1] - f.p[0]).cross(f.p[2] - f.p[0]).length(); } l.into_iter().map(|(k, v)| (k, (v.0 / v.1.max(1.)).sqrt())).collect() };
    step(c, "a new look".into(), |c| {
        for (i, art_name) in to {
            let pic = art::picture(art_name, 1).ok_or_else(|| format!("There's no picture called {art_name}."))?; let name = format!("look_{art_name}"); if !m.bres.list(PICTURES).any(|f| f.name == name) { m.bres.put(PICTURES, &name, Some(&new_picture_with(&name, &pic.fitted(256), 14, true)?))?; }
            let Some(mut x) = m.mdl.matter(*i) else { continue }; let mut s = x.sheets.first().cloned().unwrap_or_else(|| mkw_models::matter::Sheet { near: 5, far: 1, sharp: -1., ..Default::default() }); let d = dense.get(i).copied().unwrap_or(0.); let k = if d > 1e-7 { (1. / tile / d).clamp(0.002, 500.) } else { 1. };
            (s.picture, s.palette, s.wrap, s.size, s.turn, s.by, s.from) = (name, String::new(), [1, 1], [k, k], 0., [0., 0.], 0); s.near = 5; x.sheets = vec![s];
            // materials that showed their shade twice as bright go on doing so
            let twice = x.stages.iter().any(|s| s.colour_uses_shade() && s.colour.scale == 1); x.stages = mkw_models::matter::ready(if twice { "Glowing" } else { "Shaded" }).unwrap(); if x.lit[0] && !x.points[0] { x.lit[0] = false; } x.points[0] = true; m.mdl.set_matter(*i, &x)?; n += 1;
        }
        m.save(c)?; c.reload_models(); Ok(n)
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dress { pub theme: String, pub road: bool, pub land: bool, pub walls: bool, pub sky: bool, pub light: bool, /** How large one repeat of a picture is. */ pub tile: f32 }
impl Default for Dress { fn default() -> Self { Self { theme: "snow".into(), road: true, land: true, walls: true, sky: true, light: false, tile: 900. } } }
/// The track with the pictures, sky and light of another place. The way round stays as it is.
pub fn dress_up(c: &mut Course, file: &str, d: &Dress) -> Res<usize> {
    let t = maker::THEMES.iter().find(|t| t.name == d.theme).ok_or_else(|| format!("There's no place called {}. There are: {}.", d.theme, maker::THEMES.iter().map(|t| t.name).collect::<Vec<_>>().join(", ")))?;
    let looks = t.looks(); as_one(c, format!("a new look: {}", t.label.to_lowercase()), |c| {
        let m = mesh(c, file)?; let l: Vec<(usize, String)> = roles(c, &m).into_iter().enumerate().filter(|(_, r)| [d.road, d.land, d.walls, false][*r]).map(|(i, r)| (i, looks[r].to_owned())).collect(); let n = if l.is_empty() { 0 } else { repaint(c, m, &l, d.tile)? };
        if d.sky { let maker::Sky::Colours { top, bottom, stars } = t.sky_of() else { unreachable!() }; Arc::make_mut(&mut c.doc.files).set("vrcorn_model.brres", maker::dome(top, bottom, stars)?); c.reload_models(); }
        if d.light { let m = mesh(c, file)?; let s = t.sun(); let f = |c: [f32; 3]| c.map(|v| (v * 255.) as u8); more::light(c, m, &more::Bake { around: s.from.x.atan2(s.from.z).to_degrees(), above: s.from.normalize().y.asin().to_degrees(), sun: f(s.colour), shade: f(s.shade), corners: s.corners, ..Default::default() })?; } Ok(n)
    })
}

// ---- things nobody needs
/// Faces, solid ground and objects much too far away to belong to the race.
#[derive(Clone, Debug, Default)]
pub struct Strays { pub on: Chosen, pub points: Vec<Pick> }
pub fn strays(c: &Course, m: Option<&Mesh>) -> Strays {
    let ways: Vec<Vec3> = [b"KTPT", b"ENPT", b"ITPT", b"JGPT", b"CNPT"].iter().flat_map(|t| c.picks(**t)).filter_map(|p| c.pos(p)).filter(|p| p.is_finite()).collect(); if ways.is_empty() { return Default::default(); }
    let (lo, hi) = ways.iter().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p))); let mid = (lo + hi) / 2.; let far = ((hi - lo).length() * 2.).max(250_000.);
    let gone = |t: &Tri| t.iter().any(|p| !p.is_finite()) || { let (a, b) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2])); mid.clamp(a, b).distance(mid) > far };
    let faces = m.map(|m| m.faces.iter().enumerate().filter(|f| gone(&f.1.p)).map(|f| f.0 as u32).collect()).unwrap_or_default(); let ground = c.tris.iter().enumerate().filter(|t| gone(t.1)).map(|t| t.0 as u32).collect();
    Strays { on: Chosen { faces, ground, ..Default::default() }, points: c.picks(*b"GOBJ").into_iter().filter(|p| !mkw_formats::cond::is_question(&c.doc.kmp.rows(b"GOBJ")[p.row]) && c.pos(*p).is_some_and(|p| !p.is_finite() || p.distance(mid) > far)).collect() }
}
pub fn drop_strays(c: &mut Course, file: &str) -> Res<(usize, usize, usize)> {
    let m = mesh(c, file)?; let s = strays(c, Some(&m)); let n = (s.on.faces.len(), s.on.ground.len(), s.points.len()); if n == (0, 0, 0) { return Ok(n); }
    as_one(c, "remove strays".into(), |c| { if !s.on.is_empty() { delete(c, m, &s.on, &With::default())?; } if !s.points.is_empty() { c.remove(&s.points); } Ok(()) })?; Ok(n)
}
/// Files inside the track that the game never asks for, with their size. The second list are models of objects that aren't on the track.
pub fn leftovers(c: &Course) -> (Vec<(String, usize)>, Vec<(String, usize)>) {
    let on: BTreeSet<u16> = c.doc.kmp.rows(b"GOBJ").iter().filter(|r| !mkw_formats::cond::is_question(r)).map(|r| get_u16(r, 0) & 0x3FF).collect(); let used: BTreeSet<String> = objects::ALL.iter().filter(|o| on.contains(o.0)).flat_map(|o| o.1.files.iter().map(|f| f.to_lowercase())).collect(); let any: BTreeSet<String> = objects::ALL.iter().flat_map(|o| o.1.files.iter().map(|f| f.to_lowercase())).collect();
    let (mut sure, mut maybe) = (vec![], vec![]);
    for e in &c.doc.files.entries { let Some(d) = &e.data else { continue }; let n = e.path.trim_start_matches("./").to_lowercase(); let leaf = n.rsplit('/').next().unwrap_or(&n); let end = leaf.rsplit_once('.').map_or("", |x| x.1);
        if matches!(end, "txt" | "md" | "bak" | "old" | "orig" | "tmp" | "png" | "jpg" | "jpeg" | "bmp" | "tga" | "blend" | "blend1" | "obj" | "mtl" | "dae" | "json" | "xml" | "ini" | "html" | "url" | "lnk" | "db" | "zip" | "rar" | "7z" | "szs" | "wbz" | "py" | "bat" | "psd" | "xcf" | "wav" | "mp3" | "ds_store") || leaf.starts_with("copy of") || leaf.contains(" - copy") || leaf.contains(" - копия") { sure.push((e.path.clone(), d.len())); }
        else if end == "brres" && any.contains(&n) && !used.contains(&n) { maybe.push((e.path.clone(), d.len())); } }
    (sure, maybe)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(points: &[usize], prev: &[usize], next: &[usize]) -> Part { Part { points: points.to_vec(), prev: prev.to_vec(), next: next.to_vec() } }
    #[test]
    fn a_lap_turned_round_keeps_its_line_and_its_split() {
        assert_eq!(turned(vec![p(&[0, 1, 2, 3], &[0], &[0])], true), [p(&[0, 3, 2, 1], &[0], &[0])]); assert_eq!(turned(vec![p(&[0, 1, 2], &[0], &[0])], false), [p(&[2, 1, 0], &[0], &[0])]);
        // 0 splits into 1 and 2, which meet in 3
        let l = vec![p(&[0, 1], &[3], &[1, 2]), p(&[2, 3], &[0], &[3]), p(&[4, 5], &[0], &[3]), p(&[6, 7], &[1, 2], &[0])];
        assert_eq!(turned(l.clone(), true), [p(&[0, 7, 6], &[3], &[1, 2]), p(&[3, 2], &[0], &[3]), p(&[5, 4], &[0], &[3]), p(&[1], &[1, 2], &[0])]);
        assert_eq!(turned(l, false)[0], p(&[7, 6], &[3], &[1, 2]));
    }
    #[test]
    fn mirroring_twice_changes_nothing() { let mut c = Curve::Keys(vec![mkw_models::anim::Key { at: 0., value: 2., slope: 1. }]); let was = c.clone(); scale_curve(&mut c, -1.); assert_ne!(c, was); scale_curve(&mut c, -1.); assert_eq!(c, was); }
}
