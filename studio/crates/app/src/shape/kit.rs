//! Ready-made gadgets: what's seen, what karts feel and the race data that belong together, put in with one step.
use std::collections::HashMap;
use std::path::PathBuf;

use glam::{Mat4, Vec3, vec2, vec3};
use mkw_formats::{kmp::{set_f32, set_u16, set_vec}, objects};
use mkw_models::{art, mdl::Paint, scene::{Mat, Scene}};
use serde::{Deserialize, Serialize};

use super::{Chosen, Mesh, Res, add, bounds, mesh, more::{self, Words, chance}, track::as_one};
use crate::course::Course;
use crate::maker;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind { #[default] Boost, Jump, Spring, Current, Cannon, Traffic, Quiz, Rails, Gate }
pub const KITS: [(Kind, &str, &str); 9] = [
    (Kind::Boost, "Boost panels", "A strip on the road that pushes karts forward"), (Kind::Jump, "Jump", "A ramp that throws karts, with a trick in the air"), (Kind::Spring, "Jump pad", "Throws karts straight up to a set height, onto a roof or a higher road"),
    (Kind::Current, "Conveyor", "A belt that carries karts along, also against them or sideways"), (Kind::Cannon, "Cannon", "A gate that shoots karts to a place far away. They land fast, so let the road run straight on from there"), (Kind::Traffic, "Traffic", "Cars and trucks that drive along the road, with the race or against it"),
    (Kind::Quiz, "Quiz gate", "A question over the road and a way through for each answer. A wrong one ends in a fall"), (Kind::Rails, "Rails along the road", "Walls or rails at both sides of the lap or a part of it, so nobody falls off"), (Kind::Gate, "Banner", "An arch over the road with words on it"),
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit {
    pub kind: Kind, /** Middle of its foot on the ground. */ pub at: Vec3, /** Which way karts drive there: degrees from +Z towards +X. */ pub way: f32, /** Width across the road, height, and length along it. */ pub size: Vec3,
    /** Where a cannon shoots to. */ pub to: Vec3, /** Conveyor: how fast. Traffic: units a frame. */ pub speed: f32, /** Conveyor: which way it runs against the driving direction, in degrees. */ pub turn: f32,
    pub count: usize, /** Traffic drives towards the racers. */ pub against: bool, /** Traffic, rails: from the middle of the road. */ pub beside: f32, /** Part of the lap, 0 to 1. */ pub from: f32, pub until: f32,
    pub text: String, pub answers: Vec<String>, /** Which answer is right, from 0. */ pub right: usize, /** The surface's variant: a jump's or cannon's kind. */ pub variant: u16, pub trick: bool, pub look: String, pub edge: crate::road::Edge, pub colour: [u8; 3],
}
impl Default for Kit { fn default() -> Self { Self::new(Kind::Boost) } }
impl Kit {
    /// A gadget with the measures that suit most roads.
    pub fn new(kind: Kind) -> Self {
        let (size, look, speed, count) = match kind { Kind::Boost => (vec3(1200., 0., 1200.), "boost", 0., 1), Kind::Jump => (vec3(1800., 420., 1500.), "boost", 0., 1), Kind::Spring => (vec3(1200., 0., 1200.), "checker", 0., 1), Kind::Current => (vec3(1500., 0., 6000.), "metal", 25., 1), Kind::Cannon => (vec3(3000., 2400., 500.), "metal", 0., 1), Kind::Traffic => (Vec3::ONE, "", 40., 12), Kind::Quiz => (vec3(4800., 2200., 3000.), "brick", 0., 2), Kind::Rails => (vec3(0., 350., 0.), "concrete", 0., 1), Kind::Gate => (vec3(4400., 2600., 300.), "metal", 0., 1) };
        Self { kind, at: Vec3::ZERO, way: 0., size, to: Vec3::ZERO, speed, turn: 0., count, against: false, beside: if kind == Kind::Traffic { 500. } else { 1400. }, from: 0., until: 1., text: match kind { Kind::Quiz => "2 + 2 = ?", Kind::Gate => "GO!", _ => "" }.into(), answers: vec!["4".into(), "5".into()], right: 0, variant: 0, trick: true, look: look.into(), edge: crate::road::Edge::Rail, colour: [250, 200, 60] }
    }
}
/// What putting it in came to.
#[derive(Default)]
pub struct Made { pub low: Option<Vec3>, pub high: Option<Vec3>, pub notes: Vec<String>, /** Rows of objects that are new. */ pub objects: Vec<usize> }

/// The way the road goes at a place: the closest part of the lap.
pub fn heading(c: &Course, at: Vec3) -> Option<f32> { let n = c.lap.len(); if n < 3 { return None; } let i = (0..n).min_by(|a, b| c.lap[*a].distance_squared(at).total_cmp(&c.lap[*b].distance_squared(at)))?; let d = c.lap[(i + 1) % n] - c.lap[(i + n - 1) % n]; Some(d.x.atan2(d.z).to_degrees()) }
/// A place on the lap, 0 to 1, and which way it goes there.
pub fn on_lap(c: &Course, t: f32) -> Option<(Vec3, f32)> { let l: Vec<f32> = c.lap.windows(2).map(|w| w[0].distance(w[1])).collect(); let mut left = l.iter().sum::<f32>() * t.clamp(0., 1.); for (i, d) in l.iter().enumerate() { if left <= *d { let p = c.lap[i].lerp(c.lap[i + 1], left / d.max(1.)); return Some((p, heading(c, p)?)); } left -= d; } None }

fn bring(c: &mut Course, id: u16, parts: &HashMap<String, PathBuf>, notes: &mut Vec<String>) {
    let mut new = false; for f in objects::get(id).map(|o| o.files.clone()).unwrap_or_default() { if c.doc.files.get(&f).is_some() || crate::course::in_common(&f) { continue; }
        match parts.get(&f).and_then(|p| std::fs::read(p).ok()).and_then(|b| mkw_formats::archive::Archive::parse(&b).ok()).and_then(|a| a.get(&f).map(<[u8]>::to_vec)) { Some(d) => { std::sync::Arc::make_mut(&mut c.doc.files).set(&f, d); new = true; } None => notes.push(format!("This track still needs {f}, which none of your game's tracks has.")) } }
    if new { c.reload_models(); }
}
/// The points of a part of the lap, moved to its right. The whole lap comes back to its start.
fn lane(c: &Course, from: f32, until: f32, beside: f32, gap: f32) -> Res<Vec<Vec3>> {
    let n = c.lap.len(); if n < 3 { return Err("This track has no lap yet to go along.".into()); } let (a, b) = ((from.clamp(0., 1.) * n as f32) as usize, (until.clamp(0., 1.) * n as f32) as usize); if a >= b { return Err("The end has to come after the beginning.".into()); }
    let mut o: Vec<Vec3> = vec![]; for i in a..b { let d = (c.lap[(i + 1) % n] - c.lap[(i + n - 1) % n]).with_y(0.).normalize_or(Vec3::Z); let p = c.lap[i % n] + vec3(-d.z, 0., d.x) * beside; if o.last().is_none_or(|q| q.distance(p) >= gap) { o.push(p); } }
    if o.len() < 2 { return Err("This part of the lap is too short.".into()); } Ok(o)
}

/// Builds the gadget. Everything it needs is one step to undo.
pub fn build(c: &mut Course, file: &str, k: &Kit, parts: &HashMap<String, PathBuf>) -> Res<(Option<(Mesh, Chosen)>, Made)> {
    let name = KITS.iter().find(|x| x.0 == k.kind).unwrap().1.to_lowercase();
    as_one(c, format!("add {name}"), |c| {
        // karts drive towards -Z in the gadget's own space
        let at = Mat4::from_translation(k.at) * Mat4::from_rotation_y((k.way + 180.).to_radians()); let z = k.size.max(Vec3::ONE); let h = z / 2.; let mut made = Made::default(); let mut s = Scene::default(); let mut o = maker::Order::default();
        let mut mat = |s: &mut Scene, name: &str, pic: &str, feel: i32| -> Res<usize> { let p = s.pic(pic, art::picture(pic, 1).ok_or_else(|| format!("There's no picture called {pic}. Use one of: {}", art::KINDS.join(", ")))?); o.surfaces.insert(name.into(), feel); Ok(s.mat(Mat { pic: Some(p), paint: Paint::default(), ..Mat::plain(name, [1.; 4]) })) };
        // a flat piece a little above the road, with its picture running forward
        let flat = |s: &mut Scene, m: usize, x: [f32; 2], zz: [f32; 2], up: f32, tile: f32| { let l = zz[0] - zz[1]; let n = (l / 1200.).ceil().max(1.) as usize; for i in 0..n { let (a, b) = (zz[0] - l * i as f32 / n as f32, zz[0] - l * (i + 1) as f32 / n as f32); let v = |z: f32| (z - zz[0]) / tile; let w = (x[1] - x[0]) / tile; s.quad("piece", m, [vec3(x[0], up, a), vec3(x[1], up, a), vec3(x[1], up, b), vec3(x[0], up, b)], [vec2(0., v(a)), vec2(w, v(a)), vec2(w, v(b)), vec2(0., v(b))], [255; 4]); } };
        let trick = (k.trick as i32) << 13; let v = (k.variant as i32 & 7) << 5;
        match k.kind {
            Kind::Boost => { let m = mat(&mut s, "kit_boost", &k.look, 6 | v | trick)?; flat(&mut s, m, [-h.x, h.x], [h.z, -h.z], 8., 600.); }
            Kind::Spring => { let m = mat(&mut s, "kit_spring", &k.look, 8 | v | trick)?; flat(&mut s, m, [-h.x, h.x], [h.z, -h.z], 12., 600.); }
            Kind::Jump => {
                let (m, side) = (mat(&mut s, "kit_jump", &k.look, 7 | v | trick)?, mat(&mut s, "kit_side", "metal", maker::WALL as i32)?); let n = 6; let y = |i: usize| { let t = i as f32 / n as f32; z.y * t * t * (2. - t) }; let zz = |i: usize| h.z - z.z * i as f32 / n as f32;
                for i in 0..n { let (a, b, p, q) = (zz(i), zz(i + 1), y(i), y(i + 1)); s.quad("piece", m, [vec3(-h.x, p, a), vec3(h.x, p, a), vec3(h.x, q, b), vec3(-h.x, q, b)], [vec2(0., a), vec2(z.x, a), vec2(z.x, b), vec2(0., b)].map(|u| u / 600.), [255; 4]);
                    s.quad("side", side, [vec3(h.x, 0., a), vec3(h.x, 0., b), vec3(h.x, q, b), vec3(h.x, p, a)], [vec2(a, 0.), vec2(b, 0.), vec2(b, -q), vec2(a, -p)].map(|u| u / 900.), [210, 210, 210, 255]); s.quad("side", side, [vec3(-h.x, 0., b), vec3(-h.x, 0., a), vec3(-h.x, p, a), vec3(-h.x, q, b)], [vec2(b, 0.), vec2(a, 0.), vec2(a, -p), vec2(b, -q)].map(|u| u / 900.), [210, 210, 210, 255]); }
                s.quad("side", side, [vec3(h.x, 0., -h.z), vec3(-h.x, 0., -h.z), vec3(-h.x, z.y, -h.z), vec3(h.x, z.y, -h.z)], [vec2(0., 0.), vec2(z.x, 0.), vec2(z.x, -z.y), vec2(0., -z.y)].map(|u| u / 900.), [190, 190, 190, 255]);
            }
            Kind::Current => {
                let m = mat(&mut s, "kit_belt", &k.look, 11)?; let arrow = mat(&mut s, "kit_arrow", "boost", maker::NOTHING)?; flat(&mut s, m, [-h.x, h.x], [h.z, -h.z], 8., 700.);
                // arrows show which way it runs
                let a = (-k.turn).to_radians(); let dir = Mat4::from_rotation_y(a); let n = (z.z / 1500.).round().max(1.) as usize; let w = (z.x * 0.3).min(350.);
                for i in 0..n { let mid = vec3(0., 14., h.z - z.z * (i as f32 + 0.5) / n as f32); let q = [vec3(-w, 0., w), vec3(w, 0., w), vec3(w, 0., -w), vec3(-w, 0., -w)].map(|p| mid + dir.transform_vector3(p)); s.quad("arrows", arrow, q, [vec2(0., 1.), vec2(1., 1.), vec2(1., 0.), vec2(0., 0.)], [255; 4]); }
                // the game follows a current only along three points or more, and each says how strong it is
                let ahead = at.transform_vector3(dir.transform_vector3(Vec3::NEG_Z)); let half = (z.z.max(z.x) / 2.).max(100.); let r = c.doc.kmp.rows(b"POTI").len(); c.doc.kmp.rows_mut(b"POTI").push(maker::route(&(0..5).map(|i| k.at + ahead * half * (i as f32 / 2. - 1.) * 1.2).collect::<Vec<_>>(), k.speed.clamp(0., 32767.) as u16, false));
                let mut row = vec![0u8; 48]; row[1] = 3; row[2] = 255; set_vec(&mut row, 4, (k.at - Vec3::Y * 200.).into()); set_vec(&mut row, 16, [0., k.way, 0.]); set_vec(&mut row, 28, [z.x / 10_000. * 1.1, 0.15, z.z / 10_000. * 1.05]); set_u16(&mut row, 40, 100); set_u16(&mut row, 42, k.speed.clamp(0., 32767.) as u16); row[44] = r as u8; row[45] = 255;
                if r > 254 { return Err("Areas can only use the first 255 routes, and this track has more.".into()); } c.doc.kmp.rows_mut(b"AREA").push(row);
            }
            Kind::Cannon => {
                if k.to.distance(k.at) < 500. { return Err("Say where the cannon shoots to.".into()); } let n = c.doc.kmp.rows(b"CNPT").len(); if n > 7 { return Err("The ground can only name 8 cannons, and this track has them all.".into()); }
                let mut r = vec![0u8; 28]; set_vec(&mut r, 0, k.to.into()); let d = k.to - k.at; set_vec(&mut r, 12, [0., d.x.atan2(d.z).to_degrees(), 0.]); // karts fly the way the target looks
                set_u16(&mut r, 24, n as u16); set_u16(&mut r, 26, k.variant); c.doc.kmp.rows_mut(b"CNPT").push(r);
                let (m, light) = (mat(&mut s, "kit_frame", &k.look, maker::WALL as i32)?, mat(&mut s, "kit_glow", "rainbow", maker::NOTHING)?); let t = 260f32; for d in [-1f32, 1.] { s.cube("frame", m, Mat4::from_translation(vec3(d * (h.x + t / 2.), h.y, 0.)), vec3(t, z.y, z.z), 900.); } s.cube("frame", m, Mat4::from_translation(vec3(0., z.y + t / 2., 0.)), vec3(z.x + t * 2., t, z.z), 900.);
                flat(&mut s, light, [-h.x, h.x], [h.z, -h.z], 8., 900.); let fire = s.mat(Mat::plain("collision_kit_fire", [1.; 4])); o.surfaces.insert("collision_kit_fire".into(), 17 | (n as i32) << 5); // never seen: only its ground stays
                let y = [40., z.y]; s.quad("collision_fire", fire, [vec3(-h.x, y[0], 0.), vec3(h.x, y[0], 0.), vec3(h.x, y[1], 0.), vec3(-h.x, y[1], 0.)], [glam::Vec2::ZERO; 4], [255; 4]);
                let back = maker::solid(&s, &o).0.iter().filter(|x| x.1 & 31 == 17).count(); if back == 0 { return Err("The cannon has no trigger.".into()); }
            }
            Kind::Quiz => {
                let n = k.answers.len(); if n < 2 { return Err("A question needs two answers or more.".into()); } if k.right >= n { return Err("The right answer has to be one of the answers.".into()); }
                let (m, pit, fall) = (mat(&mut s, "kit_wall", &k.look, maker::WALL as i32)?, mat(&mut s, "kit_pit", "lava", 16)?, s.mat(Mat::plain("collision_kit_fall", [1.; 4]))); o.surfaces.insert("collision_kit_fall".into(), 16); let post = 260f32.min(z.x / n as f32 * 0.3); let lane = z.x / n as f32;
                for i in 0..=n { s.cube("wall", m, Mat4::from_translation(vec3(-h.x + lane * i as f32, h.y, 0.)), vec3(post, z.y, z.z), 900.); } let top = z.y * 0.42; s.cube("wall", m, Mat4::from_translation(vec3(0., z.y - top / 2., h.z - 150.)), vec3(z.x + post, top, 300.), 900.);
                for i in (0..n).filter(|i| *i != k.right) { let (a, b) = (-h.x + lane * i as f32 + post / 2., -h.x + lane * (i + 1) as f32 - post / 2.); flat(&mut s, pit, [a, b], [0., -h.z], 10., 900.); s.quad("collision_fall", fall, [vec3(a, 20., -h.z * 0.3), vec3(b, 20., -h.z * 0.3), vec3(b, z.y, -h.z * 0.3), vec3(a, z.y, -h.z * 0.3)], [glam::Vec2::ZERO; 4], [255; 4]); }
                let write = |s: &mut Scene, o: &mut maker::Order, t: &str, wide: f32, high: f32, p: Vec3| -> Res<()> { if t.trim().is_empty() { return Ok(()); } let (mut w, q) = more::words(&Words { text: t.into(), high, deep: 60., colour: k.colour, ..Default::default() })?; let (a, b) = w.bounds(); let f = (wide / (b.x - a.x).max(1.)).min(1.); w.transform(Mat4::from_translation(p) * Mat4::from_scale(vec3(f, f, 1.))); s.add(w); o.surfaces.extend(q.surfaces); Ok(()) };
                write(&mut s, &mut o, &k.text, z.x * 0.94, 420., vec3(0., z.y + 80., h.z))?; for (i, t) in k.answers.iter().enumerate() { write(&mut s, &mut o, t, lane * 0.8, 500., vec3(-h.x + lane * (i as f32 + 0.5), z.y - top / 2. - 250., h.z + 40.))?; }
                made.notes.push("Computer drivers follow their path: lead it through the right answer.".into());
            }
            Kind::Gate => {
                let m = mat(&mut s, "kit_gate", &k.look, maker::WALL as i32)?; let t = z.z.max(120.); for d in [-1., 1.] { s.column("gate", m, Mat4::from_translation(vec3(d * h.x, 0., 0.)), t / 2., t / 2., z.y, 10, 900.); } let board = (z.y * 0.3).max(500.); s.cube("gate", m, Mat4::from_translation(vec3(0., z.y, 0.)), vec3(z.x + t, board, t * 0.6), 900.);
                if !k.text.trim().is_empty() { for turn in [0f32, 180.] { let (mut w, q) = more::words(&Words { text: k.text.clone(), high: board * 0.55, deep: 40., colour: k.colour, ..Default::default() })?; let (a, b) = w.bounds(); let f = (z.x * 0.92 / (b.x - a.x).max(1.)).min(1.); w.transform(Mat4::from_rotation_y(turn.to_radians()) * Mat4::from_translation(vec3(0., z.y - board * 0.27, t * 0.3 + 20.)) * Mat4::from_scale(vec3(f, f, 1.))); s.add(w); o.surfaces.extend(q.surfaces); } }
            }
            Kind::Rails => {
                let mut long = 0.; let whole = k.from <= 0. && k.until >= 1.; let mut wall = |s: &mut Scene, side: f32| -> Res<()> {
                    let mut l = lane(c, k.from, k.until, k.beside * side, 400.)?; if whole { let p = l[0]; if l.last().is_some_and(|q| q.distance(p) < 200.) { l.pop(); } l.push(p); }
                    let high = crate::road::land(c); for p in &mut l { if let Some(y) = high(*p + Vec3::Y * 600.) { p.y = y; } } let seen = k.edge != crate::road::Edge::Unseen; let rail = k.edge == crate::road::Edge::Rail; let (m, hit) = (mat(s, "kit_rail", &k.look, if rail { maker::NOTHING } else { maker::WALL as i32 })?, s.mat(Mat::plain("collision_kit_unseen", [1.; 4]))); 
                    let mut gone = 0.; for w in l.windows(2) { let (a, b) = (w[0], w[1]); let d = a.distance(b); if d < 1. || d > 4000. { continue; } let up = Vec3::Y * k.size.y.max(60.); let out = vec3(b.z - a.z, 0., a.x - b.x).normalize_or(Vec3::X) * 45.;
                        if seen && !rail { for (p, q, e) in [(a - out, b - out, 235u8), (b + out, a + out, 200)] { s.quad("rail", m, [p, q, q + up, p + up], [vec2(gone, 0.), vec2(gone + d, 0.), vec2(gone + d, -up.y), vec2(gone, -up.y)].map(|u| u / 900.), [e, e, e, 255]); } s.quad("rail", m, [a - out + up, b - out + up, b + out + up, a + out + up], [vec2(0., gone), vec2(0., gone + d), vec2(90., gone + d), vec2(90., gone)].map(|u| u / 900.), [255; 4]); }
                        if rail { let f = Mat4::from_cols((out / 45.).extend(0.), Vec3::Y.extend(0.), ((b - a) / d).extend(0.), ((a + b) / 2.).extend(1.)); for y in [0.45, 0.95] { s.cube("rail", m, f * Mat4::from_translation(Vec3::Y * up.y * y), vec3(50., 50., d + 40.), 600.); } s.cube("rail", m, Mat4::from_translation(a + up / 2.), vec3(70., up.y, 70.), 600.); }
                        if rail || !seen { let up = up * if seen { 1. } else { 4. }; for (p, q) in [(a, b), (b, a)] { s.quad("collision_rail", hit, [p, q, q + up, p + up], [glam::Vec2::ZERO; 4], [255; 4]); } } gone += d; }
                    long += gone; Ok(())
                }; wall(&mut s, 1.)?; wall(&mut s, -1.)?; o.surfaces.insert("collision_kit_unseen".into(), if k.edge == crate::road::Edge::Unseen { 13 } else { maker::WALL as i32 }); made.notes.push(format!("{} units of rail", long.round()));
            }
            Kind::Traffic => {
                if k.count == 0 { return Err("How many cars?".into()); } let whole = k.from <= 0. && k.until >= 1.; let mut l = lane(c, k.from, k.until, if k.against { -k.beside } else { k.beside }, 900.)?; if k.against { l.reverse(); } if l.len() > 255 { let n = l.len(); l = (0..255).map(|i| l[i * n / 255]).collect(); }
                let high = crate::road::land(c); let l: Vec<Vec3> = l.into_iter().map(|p| high(p + Vec3::Y * 600.).map_or(p, |y| p.with_y(y))).collect(); drop(high); let r = c.doc.kmp.rows(b"POTI").len(); let mut way = maker::route(&l, k.speed.clamp(1., 1000.) as u16, true); if !whole { way[3] = 1; } c.doc.kmp.rows_mut(b"POTI").push(way); let trucks = k.look != "cars"; let cars = k.look != "trucks";
                for id in [209u16, 208].into_iter().filter(|i| if *i == 209 { cars } else { trucks }) { bring(c, id, parts, &mut made.notes); }
                for i in 0..k.count { let id = if trucks && (!cars || chance(i, 9, 3) < 0.3) { 208 } else { 209 }; let p = i * l.len() / k.count; let d = l[(p + 1) % l.len()] - l[p]; let mut g = vec![0u8; 60]; set_u16(&mut g, 0, id); set_vec(&mut g, 4, l[p].into()); set_f32(&mut g, 20, d.x.atan2(d.z).to_degrees()); set_vec(&mut g, 28, [1.; 3]); set_u16(&mut g, 40, r as u16); set_u16(&mut g, 42, p as u16); set_u16(&mut g, 44, k.speed as u16); set_u16(&mut g, 46, k.speed as u16); set_u16(&mut g, 48, (chance(i, 2, 5) * 2.99) as u16); set_u16(&mut g, 58, 0x3F); let rows = c.doc.kmp.rows_mut(b"GOBJ"); rows.push(g); made.objects.push(rows.len() - 1); }
                return Ok((None, made));
            }
        }
        // what lies on the road follows its slope
        let mut at = at; if k.kind == Kind::Rails { at = Mat4::IDENTITY; }
        if matches!(k.kind, Kind::Boost | Kind::Spring | Kind::Current | Kind::Jump) { s.transform(at); at = Mat4::IDENTITY; if k.kind != Kind::Jump { s.finer(400., 4000); } let high = crate::road::land(c); for p in s.parts.iter_mut().flat_map(|p| p.tris.iter_mut().flatten()) { if let Some(y) = high(p.pos.with_y(k.at.y + 500.)) && (y - k.at.y).abs() < 1500. { p.pos.y += y - k.at.y; } } }
        let m = mesh(c, file)?; let (m, on) = add(c, m, s, at, &o, &name)?; if let Some((a, b)) = bounds(&m, c, &on) { (made.low, made.high) = (Some(a), Some(b)); } Ok((Some((m, on)), made))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_gadget_can_be_put_in_and_taken_back() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course/farm_course.szs"); if !p.exists() { eprintln!("skipped: no game files here"); return; }
        for (kind, name, _) in KITS {
            if kind == Kind::Traffic { continue; } let mut c = Course::open(&p).unwrap(); let was = c.bytes(); let faces = c.tris.len(); let mut k = Kit::new(kind); k.at = c.lap[c.lap.len() / 3]; k.way = heading(&c, k.at).unwrap(); k.to = c.lap[c.lap.len() / 2];
            build(&mut c, "course_model.brres", &k, &HashMap::new()).unwrap_or_else(|e| panic!("{name}: {e}")); assert!(c.tris.len() > faces || kind == Kind::Gate, "{name} can't be felt"); assert!(!c.problems().iter().any(|p| p.bad), "{name} breaks the track");
            while c.step(true).is_some() {} assert_eq!(c.bytes(), was, "{name} leaves something behind");
        }
    }
}
