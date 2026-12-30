//! Shaping land with a brush, colouring it, and drawing what karts touch by hand. Land, ground and race points change together.
use std::collections::BTreeSet;

use egui::{Color32, RichText, Ui, vec2 as px};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use mkw_formats::kcl;
use mkw_models::{import, scene::{Mat, Point, Scene}};
use serde::{Deserialize, Serialize};

use crate::{App, maker};
use crate::course::Course;
use crate::shape::{self, Chosen, Mesh};
use crate::theme::{icon as ic, *};
use crate::view::{Over, fade, surface_color};

type Res<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Tool { #[default] Raise, Lower, Smooth, Flat, Rough, Colour }
pub const TOOLS: [(Tool, &str, &str); 6] = [(Tool::Raise, "Raise", "Lifts the land under the stroke"), (Tool::Lower, "Lower", "Digs into the land"), (Tool::Smooth, "Smooth", "Takes out bumps and hard edges"), (Tool::Flat, "Flatten", "Brings everything to the height where the stroke began"), (Tool::Rough, "Roughen", "Bumps, for wild land"), (Tool::Colour, "Colour", "Paints light, shade or any colour onto the land. Only what you see changes")];
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Brush { pub tool: Tool, pub size: f32, /** Units up or down. */ pub high: f32, /** For smoothing, flattening and colours, 0 to 1. */ pub strong: f32, pub colour: [u8; 3], pub race: bool }
impl Default for Brush { fn default() -> Self { Self { tool: Tool::Raise, size: 2500., high: 500., strong: 0.6, colour: [90, 90, 110], race: true } } }
fn soft(x: f32) -> f32 { let x = 1. - x.clamp(0., 1.); x * x * (3. - 2. * x) }
fn on_line(p: Vec2, a: Vec2, b: Vec2) -> f32 { let d = b - a; ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.) }
fn noise(p: Vec2) -> f32 { let h = |x: i32, y: i32| { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 13; (h & 0xFFFF) as f32 / 32767.5 - 1. }; let i = p.floor(); let f = p - i; let f = f * f * (3. - 2. * f); let (x, y) = (i.x as i32, i.y as i32); let l = |a: f32, b: f32, t: f32| a + (b - a) * t; l(l(h(x, y), h(x + 1, y), f.x), l(h(x, y + 1), h(x + 1, y + 1), f.x), f.y) }
/// What a stroke does to every place.
pub struct Stroke { way: Vec<Vec3>, b: Brush, /** Softened heights around the way, for smoothing. */ even: Option<(Vec2, f32, usize, Vec<f32>)> }
impl Stroke {
    pub fn new(c: &Course, path: &[Vec3], b: Brush) -> Option<Self> {
        let first = *path.first()?; let mut way = vec![first]; for p in path { if p.distance(*way.last().unwrap()) > b.size / 4. { way.push(*p); } } if let Some(l) = path.last() && l.distance(*way.last().unwrap()) > 1. { way.push(*l); }
        let mut s = Self { way, b, even: None }; if b.tool == Tool::Smooth {
            let (lo, hi) = s.way.iter().fold((Vec2::MAX, Vec2::MIN), |a, p| (a.0.min(p.xz()), a.1.max(p.xz()))); let r = b.size; let step = ((hi - lo + r * 3.).max_element() / 220.).max(r / 9.); let lo = lo - r * 1.5; let n = ((hi + r * 1.5 - lo) / step).ceil().max_element() as usize + 2;
            let land = crate::road::land(c); let from = |x: Vec2| { let k = s.near(vec3(x.x, 0., x.y)); s.way_at(k.0, k.1).y }; let mut h: Vec<f32> = (0..n * n).map(|i| { let x = lo + vec2((i % n) as f32, (i / n) as f32) * step; let y = from(x); land(vec3(x.x, y + r.max(600.), x.y)).filter(|h| (h - y).abs() < r.max(1500.) * 2.).unwrap_or(f32::NAN) }).collect();
            // places without land take the height next to them
            for _ in 0..n { let old = h.clone(); let mut left = false; for i in 0..n * n { if old[i].is_nan() { let (x, y) = (i % n, i / n); let l: Vec<f32> = [(x > 0).then(|| i - 1), (x + 1 < n).then(|| i + 1), (y > 0).then(|| i - n), (y + 1 < n).then(|| i + n)].into_iter().flatten().map(|j| old[j]).filter(|v| !v.is_nan()).collect(); if l.is_empty() { left = true; } else { h[i] = l.iter().sum::<f32>() / l.len() as f32; } } } if !left { break; } }
            if h.iter().any(|v| v.is_nan()) { return None; }
            for _ in 0..((r * 0.45 / step).powi(2) * 3.).ceil().clamp(6., 160.) as usize { let old = h.clone(); for i in 0..n * n { let (x, y) = (i % n, i / n); let g = |a: usize, b: usize| old[a.min(n - 1) + b.min(n - 1) * n]; h[i] = (old[i] * 2. + g(x.saturating_sub(1), y) + g(x + 1, y) + g(x, y.saturating_sub(1)) + g(x, y + 1)) / 6.; } }
            s.even = Some((lo, step, n, h));
        }
        Some(s)
    }
    fn way_at(&self, i: usize, t: f32) -> Vec3 { let a = self.way[i]; a.lerp(*self.way.get(i + 1).unwrap_or(&a), t) }
    fn near(&self, p: Vec3) -> (usize, f32, f32) { let q = p.xz(); if self.way.len() == 1 { return (0, 0., q.distance(self.way[0].xz())); } self.way.windows(2).enumerate().map(|(i, w)| { let (a, b) = (w[0].xz(), w[1].xz()); let t = on_line(q, a, b); (i, t, q.distance(a.lerp(b, t))) }).min_by(|a, b| a.2.total_cmp(&b.2)).unwrap() }
    /// How much a place takes part, 0 to 1. Bridges far above and tunnels far below stay as they are.
    pub fn weight(&self, p: Vec3) -> f32 { let (i, t, d) = self.near(p); let r = self.b.size; let up = ((p.y - self.way_at(i, t).y).abs() - r.max(800.)).max(0.); soft((d * d + up * up).sqrt() / r) }
    /// How far a place goes up.
    pub fn lift(&self, p: Vec3) -> f32 {
        let w = self.weight(p); if w <= 0. { return 0.; } let b = &self.b; match b.tool { Tool::Raise => b.high * w, Tool::Lower => -b.high * w, Tool::Flat => (self.way[0].y - p.y) * (w * 2.).min(1.) * b.strong, Tool::Rough => b.high * w * (noise(p.xz() / (b.size * 0.22)) * 0.7 + noise(p.xz() / (b.size * 0.09)) * 0.3), Tool::Colour => 0.,
            Tool::Smooth => { let (lo, step, n, h) = self.even.as_ref().unwrap(); let x = ((p.xz() - *lo) / *step).clamp(Vec2::ZERO, Vec2::splat(*n as f32 - 1.001)); let (i, f) = (x.floor(), x.fract()); let (i, j) = (i.x as usize, i.y as usize); let g = |a: usize, b: usize| h[i + a + (j + b) * n]; let even = (g(0, 0) * (1. - f.x) + g(1, 0) * f.x) * (1. - f.y) + (g(0, 1) * (1. - f.x) + g(1, 1) * f.x) * f.y; let d = even - p.y; if d.abs() > b.size.max(800.) { 0. } else { d * w * b.strong } } }
    }
    /// True if a line comes under the brush.
    pub fn touches(&self, a: Vec3, b: Vec3) -> bool {
        let r = self.b.size; let (lo, hi) = (a.min(b), a.max(b)); let (a, b) = (a.xz(), b.xz()); let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a); let tall = r.max(800.) + r;
        let one = |p: Vec3, q: Vec3| { if lo.y > p.y.max(q.y) + tall || hi.y < p.y.min(q.y) - tall { return false; } let (p, q) = (p.xz(), q.xz()); if a.min(b).cmpgt(p.max(q) + r).any() || a.max(b).cmplt(p.min(q) - r).any() { return false; } let d = |x: Vec2, u: Vec2, v: Vec2| x.distance(u.lerp(v, on_line(x, u, v))); d(a, p, q) < r || d(b, p, q) < r || d(p, a, b) < r || d(q, a, b) < r || (side(a, b, p) * side(a, b, q) < 0. && side(p, q, a) * side(p, q, b) < 0.) };
        if self.way.len() == 1 { one(self.way[0], self.way[0]) } else { self.way.windows(2).any(|w| one(w[0], w[1])) }
    }
}
/// Carries out a stroke on the model, the ground and what stands on it.
pub fn sculpt(c: &mut Course, m: Mesh, path: &[Vec3], b: Brush) -> Res<Mesh> {
    let s = Stroke::new(c, path, b).ok_or("There's no land under this stroke.")?; let what = TOOLS.iter().find(|t| t.0 == b.tool).unwrap().1.to_lowercase(); let file = m.file.clone(); let long = (b.size / 5.).max(150.);
    shape::step(c, format!("{what} the land"), |c| {
        let mut m = m; let near = |a: Vec3, b: Vec3| s.touches(a, b); let mut any = false;
        any |= m.bend(&near, long, &|p| (s.lift(p), if b.tool == Tool::Colour { s.weight(p) * b.strong } else { 0. }), b.colour)?; if any { m.save(c)?; }
        if b.tool != Tool::Colour {
            let mut t = vec![]; let mut moved = false; for (q, f) in shape::ground_of(c) { let q = q.map(Vec3::from); if near(q[0], q[1]) || near(q[1], q[2]) || near(q[2], q[0]) { let mut l = vec![]; shape::finer(q, &|v| *v, &|a, b| (*a + *b) / 2., &near, long, &mut l); for mut q in l { for p in &mut q { let d = s.lift(*p); moved |= d != 0.; p.y += d; } t.push((q.map(|p| p.to_array()), f)); } } else { t.push((q.map(|p| p.to_array()), f)); } }
            if moved { shape::set_ground(c, &t)?; } if !any && !moved { return Err("There's no land under this stroke.".into()); }
            if b.race { for t in [*b"GOBJ", *b"KTPT", *b"JGPT", *b"ENPT", *b"ITPT", *b"CNPT", *b"MSPT", *b"POTI"] { for p in c.picks(t) { if let Some(at) = c.pos(p) { let d = s.lift(at); if d != 0. { c.shift(p, Vec3::Y * d); } } } } }
        } else if !any { return Err("There's nothing here that takes a colour.".into()); }
        shape::mesh(c, &file)
    })
}
/// Solid ground drawn point by point.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet { pub points: Vec<Vec3>, pub surface: u16, /** Above 0 the points are the foot of a wall this high. */ pub wall: f32, /** 0 the side to the left of the line (a floor: from above), 1 the other, 2 both. */ pub side: u8 }
impl Default for Sheet { fn default() -> Self { Self { points: vec![], surface: 0, wall: 0., side: 0 } } }
impl Sheet {
    pub fn faces(&self) -> Res<Vec<[Vec3; 3]>> {
        let p = &self.points; let mut out: Vec<[Vec3; 3]> = vec![];
        if self.wall > 0. { if p.len() < 2 { return Err("A wall needs two points or more.".into()); } let up = Vec3::Y * self.wall; for w in p.windows(2) { let (a, b) = (w[0], w[1]); out.push([a, b + up, b]); out.push([a, a + up, b + up]); } }
        else {
            if p.len() < 3 { return Err("A floor needs three points or more.".into()); } let n = (0..p.len()).map(|i| p[i].cross(p[(i + 1) % p.len()])).sum::<Vec3>(); if n.length() < 1. { return Err("These points lie on one line.".into()); } let n = n.normalize(); let (u, v) = n.any_orthonormal_pair(); let flat: Vec<Vec2> = p.iter().map(|p| vec2(p.dot(u), p.dot(v))).collect(); let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a); let area: f32 = (0..p.len()).map(|i| flat[i].perp_dot(flat[(i + 1) % p.len()])).sum();
            let mut l: Vec<usize> = if area > 0. { (0..p.len()).collect() } else { (0..p.len()).rev().collect() };
            while l.len() > 2 { let k = l.len(); let ear = (0..k).find(|i| { let (a, b, c) = (l[(i + k - 1) % k], l[*i], l[(i + 1) % k]); turn(flat[a], flat[b], flat[c]) > 1e-3 && !l.iter().any(|q| ![a, b, c].contains(q) && turn(flat[a], flat[b], flat[*q]) >= 0. && turn(flat[b], flat[c], flat[*q]) >= 0. && turn(flat[c], flat[a], flat[*q]) >= 0.) }).ok_or("The outline crosses itself.")?; out.push([l[(ear + k - 1) % k], l[ear], l[(ear + 1) % k]].map(|i| p[i])); l.remove(ear); }
            // floors look up
            let y: f32 = out.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).y).sum(); if y < 0. { for t in &mut out { t.swap(1, 2); } }
        }
        let back: Vec<_> = out.iter().map(|t| [t[0], t[2], t[1]]).collect(); Ok(match self.side { 0 => out, 1 => back, _ => { out.extend(back); out } })
    }
}
/// Puts drawn ground into the track. Answers which triangles are new.
pub fn put_sheet(c: &mut Course, s: &Sheet) -> Res<BTreeSet<u32>> { let f = s.faces()?; shape::step(c, format!("draw {}", kcl::SURFACES[(s.surface & 31) as usize].0.to_lowercase()), |c| { let mut t = shape::ground_of(c); let n = t.len(); t.extend(f.iter().map(|q| (q.map(|p| p.to_array()), s.surface))); Ok(shape::set_ground(c, &t)?[n..].iter().flatten().map(|i| *i as u32).collect()) }) }
/// Turns triangles so their other side is solid; `both` keeps the old side too.
pub fn turn_over(c: &mut Course, on: &BTreeSet<u32>, both: bool) -> Res<BTreeSet<u32>> { if on.is_empty() { return Err("No solid ground is chosen.".into()); } shape::step(c, "turn the solid side".into(), |c| { let mut t = shape::ground_of(c); let mut new: BTreeSet<usize> = on.iter().map(|i| *i as usize).collect(); for i in on { let mut q = t[*i as usize]; q.0.swap(1, 2); if both { new.insert(t.len()); t.push(q); } else { t[*i as usize] = q; } } Ok(shape::set_ground(c, &t)?.iter().enumerate().filter(|x| new.contains(&x.0)).filter_map(|x| x.1.map(|i| i as u32)).collect()) }) }
/// What karts touch as a 3D scene: a material for every surface, with its number in the name.
pub fn ground_scene(c: &Course) -> Scene {
    let mut s = Scene::default(); for (t, f) in c.tris.iter().zip(&c.flags) { let k = surface_color(*f).to_array().map(|x| x as f32 / 255.); let m = s.mat(Mat::plain(&format!("{} 0x{f:04X}", kcl::SURFACES[(f & 31) as usize].0), [k[0], k[1], k[2], 1.])); let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero(); if n == Vec3::ZERO { continue; } let i = s.part(&s.mats[m].name.clone(), m); s.parts[i].tris.push(t.map(|p| Point { pos: p, nrm: n, ..Default::default() })); } s
}
/// The surface a material stands for: its number if the name has one, else what the name suggests.
pub fn surface_of(name: &str) -> i32 { let low = name.to_lowercase(); if let Some(i) = low.rfind("0x") { let h: String = low[i + 2..].chars().take_while(|c| c.is_ascii_hexdigit()).take(4).collect(); if let Ok(v) = u16::from_str_radix(&h, 16) { return v as i32; } } maker::guess(name) }
/// Takes a scene as what karts touch, instead of the present ground or besides it.
pub fn ground_from(c: &mut Course, s: &Scene, instead: bool) -> Res<usize> {
    let o = maker::Order { surfaces: s.mats.iter().map(|m| (m.name.clone(), surface_of(&m.name))).collect(), ..Default::default() }; let new = maker::solid(s, &o).0; let n = new.len(); if n == 0 { return Err("Nothing in this model is solid.".into()); } shape::step(c, "take in solid ground".into(), |c| { let mut t = if instead { vec![] } else { shape::ground_of(c) }; t.extend(new); shape::set_ground(c, &t)?; Ok(n) })
}
/// Makes the ground anew from what is seen, by the names of its materials.
pub fn ground_from_model(c: &mut Course, file: &str) -> Res<usize> { let b = mkw_models::brres::Brres::parse(c.doc.files.get(file).ok_or("This model isn't in the track.")?)?; let s = Scene::from_brres(&b, None)?; ground_from(c, &s, true) }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Hand { #[default] Pick, Road, Sculpt, Sheet }
#[derive(Default)]
pub struct Craft { pub hand: Hand, pub brush: Brush, pub path: Vec<Vec3>, pub sheet: Sheet, pub at: Option<Vec3> }
impl App {
    pub fn craft_hand(&mut self, h: Hand) { self.craft.hand = h; self.road.on = h == Hand::Road; self.craft.path.clear(); if h != Hand::Pick { self.shape.on = Chosen::default(); } }
    pub fn craft_stroke(&mut self, ctx: &egui::Context) { let path = std::mem::take(&mut self.craft.path); if path.is_empty() { return; } self.keep_shape(); let Some(m) = self.take_mesh() else { return }; let b = self.craft.brush; let r = sculpt(self.course.as_mut().unwrap(), m, &path, b).map(|m| (m, Chosen::default())); self.shape_done(ctx, r); }
    pub fn craft_keys(&mut self, ctx: &egui::Context) {
        let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k)); match self.craft.hand { Hand::Road => { self.road_keys(ctx); if !self.road.on { self.craft.hand = Hand::Pick; } } Hand::Sculpt => { for (k, by) in [(egui::Key::OpenBracket, 0.8), (egui::Key::CloseBracket, 1.25)] { if hit(k) { self.craft.brush.size = (self.craft.brush.size * by).clamp(200., 20_000.); } } if hit(egui::Key::Escape) { self.craft_hand(Hand::Pick); } } Hand::Sheet => { if hit(egui::Key::Enter) { self.craft_sheet(ctx); } if hit(egui::Key::Backspace) || hit(egui::Key::Delete) { self.craft.sheet.points.pop(); } if hit(egui::Key::Escape) { if self.craft.sheet.points.is_empty() { self.craft_hand(Hand::Pick); } else { self.craft.sheet.points.clear(); } } } Hand::Pick => {} }
    }
    pub fn craft_sheet(&mut self, ctx: &egui::Context) { let s = self.craft.sheet.clone(); match put_sheet(self.course.as_mut().unwrap(), &s) { Ok(on) => { self.craft.sheet.points.clear(); self.upload(); self.say(ctx, format!("{} solid faces drawn", on.len())); } Err(e) => self.say(ctx, e) } }
    pub fn craft_over(&self, o: &mut Over) {
        let q = p(); match self.craft.hand { Hand::Road => self.road_over(o), Hand::Pick => {}
            Hand::Sculpt => { let b = &self.craft.brush; let ring = |o: &mut Over, at: Vec3, c| { let l: Vec<Vec3> = (0..=40).map(|i| { let (s, k) = (i as f32 / 40. * std::f32::consts::TAU).sin_cos(); at + vec3(k, 0., s) * b.size + Vec3::Y * 30. }).collect(); o.path(&l, 2., c); }; if let Some(a) = self.craft.at { ring(o, a, q.accent); o.line(a, a + Vec3::Y * match b.tool { Tool::Raise | Tool::Rough => b.high, Tool::Lower => -b.high, _ => 0. }, 3., Color32::WHITE); }
                if let (Some(c), false) = (&self.course, self.craft.path.is_empty()) && let Some(s) = Stroke::new(c, &self.craft.path, if b.tool == Tool::Smooth { Brush { tool: Tool::Colour, ..*b } } else { *b }) { let mut left = 5000; for (t, f) in c.tris.iter().zip(&c.flags) { if !crate::view::solid_ground(*f) || !s.touches(t[0], t[1]) && !s.touches(t[1], t[2]) { continue; } let q2 = t.map(|p| p + Vec3::Y * (s.lift(p) + 15.)); o.tri(q2, fade(if b.tool == Tool::Colour { Color32::from_rgb(b.colour[0], b.colour[1], b.colour[2]) } else { q.accent }, 0.3)); for (x, y) in [(0, 1), (1, 2), (2, 0)] { o.line(q2[x], q2[y], 1., fade(q.accent, 0.7)); } left -= 1; if left == 0 { break; } } } }
            Hand::Sheet => { let s = &self.craft.sheet; let c = surface_color(s.surface); if let Ok(f) = s.faces() { for t in f { o.tri(t.map(|p| p + Vec3::Y * 8.), fade(c, 0.45)); } } let mut l = s.points.clone(); l.extend(self.craft.at); for w in l.windows(2) { o.line(w[0], w[1], 2.5, c); if s.wall > 0. { let up = Vec3::Y * s.wall; o.line(w[0] + up, w[1] + up, 1.5, c); o.line(w[0], w[0] + up, 1.5, c); if s.side < 2 { let m = (w[0] + w[1]) / 2. + up / 2.; let d = (w[1] - w[0]).cross(Vec3::Y).normalize_or(Vec3::X) * if s.side == 0 { -1. } else { 1. }; o.line(m, m + d * 300., 2., Color32::WHITE); } } } for x in &s.points { o.cube(Mat4::from_translation(*x) * Mat4::from_scale(Vec3::splat(60.)), 2., Color32::WHITE); } } }
    }
    /// The row of tools on top of the Shape page.
    pub fn craft_hands(&mut self, ui: &mut Ui) { let mut to = None; ui.horizontal_wrapped(|ui| for (h, i, n, t) in [(Hand::Pick, ic::CURSOR, "Pick", "Choose, move and stretch pieces"), (Hand::Road, ic::ROAD_HORIZON, "Road", "Draw a new road point by point"), (Hand::Sculpt, ic::PAINT_BRUSH, "Sculpt", "Raise, dig, smooth, flatten and colour land with a brush"), (Hand::Sheet, ic::POLYGON, "Solid ground", "Draw what karts touch, face by face")] { if ui.selectable_label(self.craft.hand == h, format!("{i}  {n}")).on_hover_text(t).clicked() { to = Some(h); } }); if let Some(h) = to { self.craft_hand(h); } }
    pub fn craft_facts(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone(); match self.craft.hand { Hand::Pick => {} Hand::Road => { self.road_facts(ui); if !self.road.on { self.craft.hand = Hand::Pick; } }
            Hand::Sculpt => { let b = &mut self.craft.brush; title(ui, "Sculpt"); note(ui, "Drag over the land. What you see, what karts drive on and what stands there change together."); ui.add_space(6.); ui.horizontal_wrapped(|ui| for (t, n, h) in TOOLS { if ui.selectable_label(b.tool == t, n).on_hover_text(h).clicked() { b.tool = t; } }); ui.add_space(6.); slide(ui, "Size", &mut b.size, 200.0..=20_000.0, "").on_hover_text("[ and ] make it smaller and bigger"); if matches!(b.tool, Tool::Raise | Tool::Lower | Tool::Rough) { slide(ui, "Height", &mut b.high, 20.0..=6000.0, ""); } else { let mut k = b.strong * 100.; slide(ui, "Strength", &mut k, 5.0..=100.0, "%"); b.strong = k / 100.; } if b.tool == Tool::Colour { row(ui, "Colour", |ui| _ = ui.color_edit_button_srgb(&mut b.colour)); } else { switch(ui, "Objects and race points go along", &mut b.race); } }
            Hand::Sheet => { let n = self.craft.sheet.points.len(); title(ui, "Solid ground"); note(ui, "Click the corners in any view; a click near a corner that's there takes that one, so nothing gapes. Nobody sees this ground: it's only what karts touch."); let s = &mut self.craft.sheet; let mut go = false; let mut both = s.side == 2; let mut wall = s.wall > 0.; ui.add_space(6.); row(ui, "Surface", |ui| _ = egui::ComboBox::from_id_salt("sheet").width(150.).height(420.).selected_text(kcl::SURFACES[(s.surface & 31) as usize].0).show_ui(ui, |ui| for (i, k) in kcl::SURFACES.iter().enumerate() { ui.selectable_value(&mut s.surface, i as u16, k.0).on_hover_text(k.1); })); let mut v = (s.surface >> 5 & 7) as f32; slide(ui, "Variant", &mut v, 0.0..=7.0, ""); s.surface = s.surface & 31 | (v.round() as u16) << 5;
                switch(ui, "A wall along the line", &mut wall); if wall != (s.wall > 0.) { s.wall = if wall { 1000. } else { 0. }; if wall && s.surface == 0 { s.surface = 12; } } if wall { slide(ui, "Height", &mut s.wall, 50.0..=6000.0, ""); } switch(ui, "Solid from both sides", &mut both); if !both && s.side == 2 { s.side = 0; } if both { s.side = 2; } else if ui.button("Other side").on_hover_text("Walls stop karts only from the side the white line points to").clicked() { s.side ^= 1; }
                ui.add_space(8.); if ui.add_enabled(n >= if wall { 2 } else { 3 }, egui::Button::new(RichText::new(format!("{}  Make it solid", ic::CHECK)).font(bold(15.)).color(Color32::BLACK)).fill(p().accent).min_size(px(150., 34.))).on_hover_text("Enter").clicked() { go = true; } value(ui, "Corners", n.to_string()); if go { self.craft_sheet(&ctx); } self.ground_files(ui); } }
    }
    /// Solid ground to and from 3D programs.
    pub fn ground_files(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone(); head(ui, "Solid ground as a whole");
        if wide(ui, &format!("{}  Save it as a 3D model", ic::EXPORT)).on_hover_text("A .glb with a material for every surface, for Blender").clicked() { let c = self.course.as_ref().unwrap(); let n = format!("{} ground.glb", c.name); let mut s = ground_scene(c); s.transform(Mat4::from_scale(Vec3::splat(0.01))); let r = import::write_glb(&s); self.write_glb(&ctx, r, &n); }
        for (n, t, instead) in [("Put in from a 3D model", "Takes the place of all solid ground. Materials named as surfaces get them", true), ("Add from a 3D model", "Goes in besides the present ground", false)] { if wide(ui, &format!("{}  {n}", ic::CUBE)).on_hover_text(t).clicked() && let Some(f) = rfd::FileDialog::new().add_filter("3D models", &["glb", "gltf", "obj", "brres"]).pick_file() { let r = maker::open_model(&f).and_then(|mut s| { s.transform(Mat4::from_scale(Vec3::splat(crate::reshape::suits(&s)))); ground_from(self.course.as_mut().unwrap(), &s, instead) }); self.forget_shape(); self.upload(); self.say(&ctx, r.map_or_else(|e| e, |n| format!("{n} solid faces are in"))); } }
        if wide(ui, &format!("{}  Make it anew from what you see", ic::MAGIC_WAND)).on_hover_text("Every face of the track becomes solid; what it feels like is guessed from the names of its materials. For models that have no ground yet").clicked() { let r = ground_from_model(self.course.as_mut().unwrap(), "course_model.brres"); self.forget_shape(); self.upload(); self.say(&ctx, r.map_or_else(|e| e, |n| format!("{n} solid faces. Check them with the Surfaces view"))); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Option<Course> { let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course/farm_course.szs"); if !p.exists() { eprintln!("skipped: no game files here"); return None; } Some(Course::open(&p).unwrap()) }
    #[test]
    fn a_drawn_floor_looks_up_and_a_wall_to_its_side() {
        let q = |x: f32, z: f32| vec3(x, 10., z); let mut s = Sheet { points: vec![q(0., 0.), q(1000., 0.), q(1000., 1000.), q(500., 300.), q(0., 1000.)], ..Default::default() }; for turned in [false, true] { if turned { s.points.reverse(); } let f = s.faces().unwrap(); assert_eq!(f.len(), 3); let area: f32 = f.iter().map(|t| { let n = (t[1] - t[0]).cross(t[2] - t[0]); assert!(n.y > 0.); n.y / 2. }).sum(); assert!((area - 650_000.).abs() < 10., "{area}"); }
        let w = Sheet { points: vec![q(0., 0.), q(1000., 0.)], wall: 500., side: 0, ..Default::default() }; let f = w.faces().unwrap(); assert_eq!(f.len(), 2); let n = (f[0][1] - f[0][0]).cross(f[0][2] - f[0][0]); assert!(n.normalize().distance((q(1000., 0.) - q(0., 0.)).cross(Vec3::Y).normalize() * -1.) < 0.01, "{n}"); assert_eq!(Sheet { side: 2, ..w }.faces().unwrap().len(), 4); assert_eq!(surface_of("Boost panel 0x2006"), 0x2006);
    }
    #[test]
    fn a_stroke_lifts_model_and_ground_alike() {
        let Some(mut c) = track() else { return }; let at = c.pos(c.picks(*b"KTPT")[0]).unwrap(); let y = |c: &Course, p: Vec3| crate::road::land(c)(p + Vec3::Y * 3000.).unwrap(); let y0 = y(&c, at); let far = at + vec3(0., 0., 4500.); let far0 = y(&c, far); let b = Brush { size: 2000., high: 700., ..Default::default() }; let m = shape::mesh(&c, "course_model.brres").unwrap(); let n = c.tris.len(); let m = sculpt(&mut c, m, &[at.with_y(y0)], b).unwrap();
        let y1 = y(&c, at); assert!((y1 - y0 - 700.).abs() < 60., "ground went up by {}", y1 - y0); assert!(c.tris.len() > n); let top = m.hit(at + Vec3::Y * 3000., Vec3::NEG_Y, 1e9).unwrap().0; assert!((at.y + 3000. - top - y1).abs() < 90., "the model is {} off", at.y + 3000. - top - y1); assert!((c.pos(c.picks(*b"KTPT")[0]).unwrap().y - at.y - 700.).abs() < 20.); assert!((y(&c, far) - far0).abs() < 1.);
        let m = sculpt(&mut c, m, &[at.with_y(y1)], Brush { tool: Tool::Smooth, strong: 1., size: 2500., ..b }).unwrap(); let y2 = y(&c, at); assert!(y2 < y1 - 80., "smoothing went from {y1} to {y2}, land {:?}", (-8..9).map(|i| crate::road::land(&c)(at + vec3(0., 5000., i as f32 * 300.)).map(f32::round)).collect::<Vec<_>>()); let m = sculpt(&mut c, m, &[at.with_y(y0)], Brush { tool: Tool::Flat, strong: 1., size: 3000., ..b }).unwrap(); assert!((y(&c, at) - y0).abs() < 40.); sculpt(&mut c, m, &[at], Brush { tool: Tool::Colour, colour: [255, 0, 0], ..b }).unwrap(); for _ in 0..4 { c.step(true); } assert!((y(&c, at) - y0).abs() < 1.);
    }
    #[test]
    fn solid_ground_survives_a_3d_program() {
        let Some(mut c) = track() else { return }; let (n, kinds) = (c.tris.len(), c.flags.iter().copied().collect::<BTreeSet<_>>()); let mut s = ground_scene(&c); s.transform(Mat4::from_scale(Vec3::splat(0.01))); let f = std::env::temp_dir().join(format!("mkw-ground-{}.glb", std::process::id())); std::fs::write(&f, import::write_glb(&s).unwrap()).unwrap(); let mut s = maker::open_model(&f).unwrap(); _ = std::fs::remove_file(&f); s.transform(Mat4::from_scale(Vec3::splat(100.))); ground_from(&mut c, &s, true).unwrap(); assert!(c.tris.len() as f32 > n as f32 * 0.98 && c.tris.len() as f32 <= n as f32 * 1.02, "{} of {n}", c.tris.len()); let now: BTreeSet<_> = c.flags.iter().copied().collect(); assert!(now.is_superset(&kinds) || kinds.difference(&now).count() <= 1, "{:?}", kinds.difference(&now).collect::<Vec<_>>());
        let k = c.tris.iter().position(|t| (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().y > 0.9).unwrap() as u32; let was = c.tris.len(); let on = turn_over(&mut c, &[k].into(), true).unwrap(); assert_eq!((on.len(), c.tris.len()), (2, was + 1));
    }
}
