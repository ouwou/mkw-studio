//! Drawing a road into a track that's already there: points on the ground, a smooth way between them, and what holds it up.
use egui::{Color32, RichText, Ui, vec2 as px};
use glam::{Vec2, Vec3, vec2, vec3};
use mkw_formats::kcl;
use mkw_models::{art, mdl::Paint, scene::{Mat, Point, Scene}};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::maker;
use crate::theme::{icon as ic, *};
use crate::view::{Over, fade};

type Res<T> = Result<T, String>;
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Stop { pub at: Vec3, /** 0 takes the road's own width. */ pub width: f32, /** Degrees the road leans here, to the right if above 0. */ pub tilt: f32, /** The road ends here in a ramp and goes on at the next point. */ pub jump: bool }
impl Default for Stop { fn default() -> Self { Self { at: Vec3::ZERO, width: 0., tilt: 0., jump: false } } }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Edge { Open, Kerb, Wall, Rail, Unseen }
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Under { Slab, Pillars, Slopes }
pub const EDGES: [(Edge, &str, &str); 5] = [(Edge::Open, "Open", "Karts can drive off"), (Edge::Kerb, "Kerbs", "Red and white stripes, nothing holds karts back"), (Edge::Wall, "Walls", "Solid walls at both sides"), (Edge::Rail, "Rails", "Posts with a bar, solid"), (Edge::Unseen, "Unseen walls", "Karts can't fall off, nobody sees why")];
pub const UNDERS: [(Under, &str, &str); 3] = [(Under::Slab, "Slab", "Floats, as thick as you like"), (Under::Pillars, "Pillars", "A bridge that stands on the ground below"), (Under::Slopes, "Slopes", "Earth fills the space down to the ground")];
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Road { pub stops: Vec<Stop>, pub width: f32, pub look: String, pub surface: i32, pub trick: bool, pub edge: Edge, pub high: f32, pub under: Under, pub thick: f32, /** From one pillar to the next. */ pub spacing: f32, /** The last point leads to the first. */ pub closed: bool, /** Straight lines between the points. */ pub straight: bool, /** How far the end of a road before a jump turns up. */ pub kick: f32, /** Leans into its bends by itself, this many degrees at most. */ pub bank: f32 }
impl Default for Road { fn default() -> Self { Self { stops: vec![], width: 2400., look: "asphalt".into(), surface: 0, trick: false, edge: Edge::Kerb, high: 350., under: Under::Slab, thick: 250., spacing: 4000., closed: false, straight: false, kick: 350., bank: 0. } } }
/// The road at one place along the way.
#[derive(Clone, Copy, Debug)]
pub struct Slice { pub at: Vec3, pub dir: Vec3, pub right: Vec3, pub up: Vec3, pub half: f32, pub gone: f32 }
fn ease(t: f32) -> f32 { t * t * (3. - 2. * t) }
impl Road {
    /// The stretches of road, each without a hole in it.
    pub fn slices(&self) -> Vec<Vec<Slice>> {
        let n = self.stops.len(); if n < 2 { return vec![]; } let s = |i: i32| -> Vec3 { if self.closed { self.stops[i.rem_euclid(n as i32) as usize].at } else { let i = i.clamp(-1, n as i32); if i < 0 { self.stops[0].at * 2. - self.stops[1].at } else if i as usize >= n { self.stops[n - 1].at * 2. - self.stops[n - 2].at } else { self.stops[i as usize].at } } };
        // the way itself; a hole has none
        let mut runs: Vec<Vec<(Vec3, f32, f32)>> = vec![vec![]]; let last = if self.closed { n } else { n - 1 }; let wide = |i: usize| { let w = self.stops[i % n].width; if w > 0. { w } else { self.width } };
        for i in 0..last { let k = i as i32; let (a, b) = (s(k), s(k + 1)); if self.stops[i].jump { runs.last_mut().unwrap().push((a, wide(i), self.stops[i].tilt)); runs.push(vec![]); continue; }
            // a bend doesn't look over a hole
            let before = if k > 0 && self.stops[i - 1].jump { a * 2. - b } else { s(k - 1) }; let after = if self.stops[(i + 1) % n].jump { b * 2. - a } else { s(k + 2) };
            let (d0, d1, d2) = (before.distance(a).sqrt().max(1.), a.distance(b).sqrt().max(1.), b.distance(after).sqrt().max(1.)); let m1 = ((a - before) / d0 - (b - before) / (d0 + d1) + (b - a) / d1) * d1; let m2 = ((b - a) / d1 - (after - a) / (d1 + d2) + (after - b) / d2) * d1;
            let parts = (a.distance(b) / 350.).ceil().clamp(2., 200.) as usize; for j in 0..parts { let t = j as f32 / parts as f32; let (t2, t3) = (t * t, t * t * t); let p = if self.straight { a.lerp(b, t) } else { a * (2. * t3 - 3. * t2 + 1.) + m1 * (t3 - 2. * t2 + t) + b * (3. * t2 - 2. * t3) + m2 * (t3 - t2) }; let e = ease(t); runs.last_mut().unwrap().push((p, wide(i) + (wide(i + 1) - wide(i)) * e, self.stops[i].tilt + (self.stops[(i + 1) % n].tilt - self.stops[i].tilt) * e)); }
        }
        let end = last % n; runs.last_mut().unwrap().push((s(last as i32), wide(end), self.stops[end].tilt)); let round = self.closed && !self.stops.iter().any(|s| s.jump); if self.closed && !round && runs.len() > 1 && !self.stops[n - 1].jump { let first = runs.remove(0); let l = runs.last_mut().unwrap(); l.pop(); l.extend(first); }
        // the end before a hole turns up
        if self.kick > 0. { let holes = runs.len(); for (i, r) in runs.iter_mut().enumerate() { if i + 1 == holes && !(self.closed && !round) || r.len() < 3 { continue; } let e = r.last().unwrap().0; let mut far = 0.; let mut was = e; for p in r.iter_mut().rev() { far += p.0.distance(was); was = p.0; if far > 1800. { break; } let t = 1. - far / 1800.; p.0.y += self.kick * t * t; } } }
        runs.into_iter().filter(|r| r.len() > 1).map(|r| { let m = r.len(); let mut gone = 0.; let flat = |v: Vec3| vec2(v.x, v.z).normalize_or(Vec2::Y);
            let lean: Vec<f32> = (0..m).map(|i| { if self.bank <= 0. { return 0.; } let g = |k: i32| if round { r[(i as i32 + k).rem_euclid(m as i32 - 1) as usize].0 } else { r[(i as i32 + k).clamp(0, m as i32 - 1) as usize].0 }; let (a, b, c) = (g(-3), g(0), g(3)); let l = a.distance(c).max(1.); -(flat(b - a).perp_dot(flat(c - b)).asin() / l * 9000.).clamp(-1., 1.) * -self.bank }).collect();
            (0..m).map(|i| { let g = |k: usize| r[k].0; let d = if round && (i == 0 || i == m - 1) { g(1) - g(m - 2) } else { g((i + 1).min(m - 1)) - g(i.saturating_sub(1)) }.normalize_or(Vec3::Z); if i > 0 { gone += g(i).distance(g(i - 1)); }
                let soft = (i.saturating_sub(3)..(i + 4).min(m)).map(|k| lean[k]).sum::<f32>() / ((i + 4).min(m) - i.saturating_sub(3)) as f32; let right = vec3(-d.z, 0., d.x).normalize_or(Vec3::X); let q = glam::Quat::from_axis_angle(d, (r[i].2 + soft).to_radians()); let right = q * right; Slice { at: r[i].0, dir: d, right, up: right.cross(d).normalize_or(Vec3::Y), half: r[i].1 / 2., gone } }).collect() }).collect()
    }
    /// The road as a 3D scene. `ground` answers how high the land is below a place.
    pub fn build(&self, ground: &dyn Fn(Vec3) -> Option<f32>) -> Res<(Scene, maker::Order)> {
        let runs = self.slices(); if runs.is_empty() { return Err("A road needs two points or more.".into()); } let look = art::KINDS.iter().find(|k| **k == self.look).ok_or_else(|| format!("There's no picture called {}. Use one of: {}", self.look, art::KINDS.join(", ")))?;
        let mut s = Scene::default(); let mut o = maker::Order::default(); let wall = maker::WALL as i32;
        let mut mat = |s: &mut Scene, name: &str, pic: &str, both: bool, feel: i32| -> usize { let p = s.pic(pic, art::picture(pic, 1).unwrap()); o.surfaces.insert(name.into(), feel); s.mat(Mat { pic: Some(p), paint: Paint { both, ..Default::default() }, ..Mat::plain(name, [1.; 4]) }) };
        let top = mat(&mut s, &format!("newroad_{look}"), look, false, if self.surface < 0 { self.surface } else { self.surface | (self.trick as i32) << 13 }); let side = mat(&mut s, "newroad_side", "concrete", false, wall); let kerb = (self.edge == Edge::Kerb).then(|| mat(&mut s, "newroad_kerb", "kerb", false, 0)); let fence = matches!(self.edge, Edge::Wall | Edge::Rail).then(|| mat(&mut s, if self.edge == Edge::Wall { "newroad_wall" } else { "newroad_rail" }, if self.edge == Edge::Wall { "concrete" } else { "metal" }, false, if self.edge == Edge::Wall { wall } else { maker::NOTHING }));
        let earth = (self.under == Under::Slopes).then(|| mat(&mut s, "newroad_earth", "grass", false, 3)); let stand = (self.under == Under::Pillars).then(|| mat(&mut s, "newroad_pillar", "concrete", false, wall));
        // a strip between two lines that run along the road
        let strip = |s: &mut Scene, part: &str, m: usize, a: &[Vec3], b: &[Vec3], along: &[f32], tile: f32, shade: u8| { let i = s.part(part, m); for k in 0..a.len() - 1 { let q = [b[k], a[k], a[k + 1], b[k + 1]]; let w = [a[k].distance(b[k]), a[k + 1].distance(b[k + 1])]; let uv = [vec2(w[0], along[k]), vec2(0., along[k]), vec2(0., along[k + 1]), vec2(w[1], along[k + 1])].map(|v| v / tile); let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or((q[2] - q[1]).cross(q[3] - q[1]).normalize_or(Vec3::Y)); let c: [Point; 4] = std::array::from_fn(|j| Point { pos: q[j], nrm: n, uv: uv[j], col: [shade, shade, shade, 255], ..Default::default() }); for t in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] { if (t[1].pos - t[0].pos).cross(t[2].pos - t[0].pos).length_squared() > 1. { s.parts[i].tris.push(t); } } } };
        for r in &runs {
            let along: Vec<f32> = r.iter().map(|p| p.gone).collect(); let edge = |x: f32, y: f32| -> Vec<Vec3> { r.iter().map(|p| p.at + p.right * (p.half * x.signum() * if x == 0. { 0. } else { 1. } + (x.abs() - 1.) * x.signum() * if x == 0. { 0. } else { 1. }) + p.up * y).collect() };
            // 1 is the edge of the road; every unit more is one further out
            let (l, m, rr) = (edge(-1., 0.), r.iter().map(|p| p.at).collect::<Vec<_>>(), edge(1., 0.)); strip(&mut s, "newroad", top, &rr, &m, &along, 900., 255); strip(&mut s, "newroad", top, &m, &l, &along, 900., 255);
            let mut out = 1.; if let Some(k) = kerb { let (a, b) = (edge(-221., 25.), edge(221., 25.)); strip(&mut s, "newroad_kerb", k, &l, &a, &along, 440., 255); strip(&mut s, "newroad_kerb", k, &b, &rr, &along, 440., 255); out = 221.; }
            if let Some(f) = fence { if self.edge == Edge::Wall { for d in [-1., 1.] { let (a, b, c, e) = (edge(d, 0.), edge(d, self.high), edge(d * 141., self.high), edge(d * 141., -20.)); let mut put = |x: &[Vec3], y: &[Vec3], sh| if d < 0. { strip(&mut s, "newroad_wall", f, x, y, &along, 900., sh) } else { strip(&mut s, "newroad_wall", f, y, x, &along, 900., sh) }; put(&a, &b, 235); put(&b, &c, 255); put(&c, &e, 200); } out = 141.; }
                else { for d in [-1., 1.] { let (a, b, c, e) = (edge(d, self.high - 60.), edge(d, self.high), edge(d * 61., self.high), edge(d * 61., self.high - 60.)); let mut put = |x: &[Vec3], y: &[Vec3], sh| if d < 0. { strip(&mut s, "newroad_rail", f, x, y, &along, 600., sh) } else { strip(&mut s, "newroad_rail", f, y, x, &along, 600., sh) }; put(&a, &b, 240); put(&b, &c, 255); put(&c, &e, 210); put(&e, &a, 170); let mut next = 0.; for p in r { if p.gone < next { continue; } next = p.gone + 1000.; let at = p.at + p.right * d * (p.half + 30.); s.column("newroad_rail", f, glam::Mat4::from_translation(at), 28., 28., self.high - 60., 6, 600.); } } out = 61.; } }
            // what karts can't see through a rail, and nobody sees at an unseen wall
            if matches!(self.edge, Edge::Rail | Edge::Unseen) { let h = if self.edge == Edge::Rail { self.high } else { 3000. }; let name = "collision_newroad"; let g = mat(&mut s, name, "concrete", true, if self.edge == Edge::Rail { wall } else { 13 }); for d in [-1., 1.] { strip(&mut s, name, g, &edge(d, -20.), &edge(d, h), &along, 900., 255); } }
            let (tl, tr) = (edge(-out, if out > 200. { 25. } else { 0. }), edge(out, if out > 200. { 25. } else { 0. }));
            if let Some(e) = earth { for (a, d) in [(&tl, -1.), (&tr, 1.)] { let foot: Vec<Vec3> = r.iter().zip(a).map(|(p, a)| { let side = vec3(p.right.x, 0., p.right.z).normalize_or(Vec3::X) * d; let mut f = *a - Vec3::Y * 60.; for _ in 0..6 { let low = ground(vec3(f.x, a.y + 30., f.z)).unwrap_or(a.y - 3000.); let h = (a.y - low).clamp(0., 12_000.); f = *a + side * (h * 1.3 + 40.) - Vec3::Y * (h + 40.); } f }).collect(); if d < 0. { strip(&mut s, "newroad_earth", e, a, &foot, &along, 1200., 235); } else { strip(&mut s, "newroad_earth", e, &foot, a, &along, 1200., 235); } } }
            else { let t = self.thick.max(20.); let (bl, br) = (tl.iter().zip(r).map(|(a, p)| *a - p.up * t).collect::<Vec<_>>(), tr.iter().zip(r).map(|(a, p)| *a - p.up * t).collect::<Vec<_>>()); strip(&mut s, "newroad_side", side, &tl, &bl, &along, 900., 215); strip(&mut s, "newroad_side", side, &br, &tr, &along, 900., 215); strip(&mut s, "newroad_side", side, &bl, &br, &along, 900., 150);
                // both ends are closed
                for (k, turn) in [(0, true), (r.len() - 1, false)] { if self.closed && runs.len() == 1 && !self.stops.iter().any(|s| s.jump) { break; } let q = [tl[k], tr[k], br[k], bl[k]]; let w = q[0].distance(q[1]); let uv = [vec2(0., 0.), vec2(w, 0.), vec2(w, t), vec2(0., t)].map(|u| u / 900.); if turn { s.quad("newroad_side", side, [q[1], q[0], q[3], q[2]], uv, [200, 200, 200, 255]); } else { s.quad("newroad_side", side, q, uv, [200, 200, 200, 255]); } }
                if let Some(m) = stand { let mut next = self.spacing.max(600.) / 2.; for p in r { if p.gone < next { continue; } next = p.gone + self.spacing.max(600.); let head = p.at - p.up * (t - 5.); let Some(low) = ground(head - Vec3::Y * 50.) else { continue }; let h = head.y - low; if h > 250. { let w = (p.half * 0.22).clamp(80., 450.); s.column("newroad_pillar", m, glam::Mat4::from_translation(vec3(head.x, low - 60., head.z)), w * 1.15, w, h + 60., 10, 900.); } } } }
        }
        Ok((s, o))
    }
}
/// The road that's being drawn, and which of its points is held.
#[derive(Default)]
pub struct Draft { pub road: Road, pub on: bool, pub sel: Option<usize>, undo: Vec<Road> }
impl Draft { pub fn mark(&mut self) { if self.undo.last() != Some(&self.road) { self.undo.push(self.road.clone()); if self.undo.len() > 100 { self.undo.remove(0); } } } pub fn back(&mut self) { if let Some(r) = self.undo.pop() { self.road = r; self.sel = None; } } }
/// How high the land is below a place, looked up quickly.
pub fn land(c: &crate::course::Course) -> impl Fn(Vec3) -> Option<f32> + '_ {
    let cell = 2500.; let mut at: std::collections::HashMap<(i32, i32), Vec<u32>> = Default::default(); for (i, t) in c.tris.iter().enumerate().filter(|x| crate::view::solid_ground(c.flags[x.0])) { let (a, b) = (t[0].min(t[1]).min(t[2]) / cell, t[0].max(t[1]).max(t[2]) / cell); for x in a.x.floor() as i32..=b.x.floor() as i32 { for z in a.z.floor() as i32..=b.z.floor() as i32 { at.entry((x, z)).or_default().push(i as u32); } } }
    move |p: Vec3| at.get(&((p.x / cell).floor() as i32, (p.z / cell).floor() as i32))?.iter().filter_map(|i| crate::view::hit(p, Vec3::NEG_Y, c.tris[*i as usize])).min_by(f32::total_cmp).map(|t| p.y - t)
}
/// Builds a road into the track, as one step to undo.
pub fn lay(c: &mut crate::course::Course, m: crate::shape::Mesh, r: &Road) -> Res<(crate::shape::Mesh, crate::shape::Chosen)> { let (s, o) = { let l = land(c); r.build(&l)? }; crate::shape::add(c, m, s, glam::Mat4::IDENTITY, &o, "a road") }
impl App {
    /// A click while drawing: a point under the mouse is taken, else a new one is added. Answers whether one is held.
    pub fn road_click(&mut self, near: Option<usize>, ground: Option<Vec3>) -> bool {
        let d = &mut self.road; if let Some(i) = near { d.sel = Some(i); d.mark(); return true; } let Some(p) = ground else { return false }; d.mark(); let s = d.sel.map_or(Stop::default(), |i| Stop { jump: false, tilt: 0., ..d.road.stops[i] });
        // after the chosen point, or at the end
        let i = d.sel.map_or(d.road.stops.len(), |i| i + 1); d.road.stops.insert(i, Stop { at: p + Vec3::Y * 30., ..s }); d.sel = Some(i); true
    }
    pub fn road_over(&self, o: &mut Over) {
        let d = &self.road; if !d.on { return; } let q = p(); let up = Vec3::Y * 12.; for r in d.road.slices() { for w in r.windows(2) { let e = |s: &Slice, k: f32| s.at + s.right * s.half * k + up; o.quad(e(&w[0], -1.), e(&w[0], 1.), e(&w[1], 1.), e(&w[1], -1.), fade(q.accent, 0.32)); for k in [-1., 1.] { o.line(e(&w[0], k), e(&w[1], k), 2., q.accent); } } for s in r.iter().step_by(4) { o.line(s.at - s.right * s.half + up, s.at + s.right * s.half + up, 1., fade(q.accent, 0.6)); } }
        for (i, s) in d.road.stops.iter().enumerate() { let on = d.sel == Some(i); o.cube(glam::Mat4::from_translation(s.at + up) * glam::Mat4::from_scale(Vec3::splat(if on { 150. } else { 100. })), if on { 4. } else { 2.5 }, if on { Color32::WHITE } else if s.jump { q.bad } else { q.accent }); if on && let Some(c) = &self.course && let Some(t) = c.tris.iter().zip(&c.flags).filter(|(_, f)| crate::view::solid_ground(**f)).filter_map(|(t, _)| crate::view::hit(s.at + up, Vec3::NEG_Y, *t)).min_by(f32::total_cmp) { o.line(s.at, s.at - Vec3::Y * t, 1.5, fade(Color32::WHITE, 0.6)); } }
    }
    pub fn road_keys(&mut self, ctx: &egui::Context) { let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k)); if hit(egui::Key::Escape) { self.road.on = false; } if hit(egui::Key::Enter) { self.build_road(ctx); } if hit(egui::Key::Delete) { self.drop_stop(); } if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) { self.road.back(); } }
    fn drop_stop(&mut self) { let d = &mut self.road; if let Some(i) = d.sel.filter(|i| *i < d.road.stops.len()) { d.mark(); d.road.stops.remove(i); d.sel = i.checked_sub(1).filter(|_| !d.road.stops.is_empty()); } }
    pub fn build_road(&mut self, ctx: &egui::Context) {
        self.keep_shape(); let Some(m) = self.take_mesh() else { return self.say(ctx, "This track's model can't be changed") }; let r = lay(self.course.as_mut().unwrap(), m, &self.road.road); let ok = r.is_ok(); if let Err(e) = &r { self.say(ctx, e.clone()); self.forget_shape(); self.upload(); return; } self.shape_done(ctx, r); if ok { self.road.on = false; self.road.road.stops.clear(); self.road.sel = None; self.say(ctx, "The road is there. Ctrl+Z takes it away again"); }
    }
    pub fn road_facts(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone(); let q = p(); let n = self.road.road.stops.len(); title(ui, "A new road"); note(ui, "Click on the track to put down points, in the direction of driving. Drag a point to move it, with Alt to lift it. The next one goes after the chosen one."); let before = self.road.road.clone(); let mut act = 0;
        let d = &mut self.road; ui.horizontal(|ui| { if ui.add_enabled(n > 1, egui::Button::new(RichText::new(format!("{}  Build it", ic::ROAD_HORIZON)).font(bold(15.)).color(Color32::BLACK)).fill(q.accent).min_size(px(120., 34.))).on_hover_text("Enter").clicked() { act = 1; } if ui.button("Stop drawing").clicked() { act = 2; } if ui.button(ic::ARROW_U_UP_LEFT).on_hover_text("Undo (Ctrl+Z)").clicked() { act = 3; } });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| { let r = &mut d.road;
            if let Some(i) = d.sel.filter(|i| *i < n) { head(ui, &format!("Point {} of {n}", i + 1)); let s = &mut r.stops[i]; row(ui, "Place", |ui| { ui.spacing_mut().item_spacing.x = 4.; for (k, l) in [(2, "Z "), (1, "Y "), (0, "X ")] { ui.add_sized(px(68., 26.), egui::DragValue::new(&mut s.at[k]).speed(10.).prefix(l).max_decimals(0)); } }); let mut w = if s.width > 0. { s.width } else { r.width }; let was = w; slide(ui, "Width here", &mut w, 400.0..=10_000.0, ""); if w != was { s.width = w; } slide(ui, "Leans", &mut s.tilt, -60.0..=60.0, "°"); switch(ui, "A jump begins here", &mut s.jump); if ui.button(format!("{}  Remove", ic::TRASH)).clicked() { act = 4; } }
            head(ui, "The road"); slide(ui, "Width", &mut r.width, 400.0..=10_000.0, ""); row(ui, "Picture", |ui| _ = egui::ComboBox::from_id_salt("road look").width(140.).height(400.).selected_text(&r.look).show_ui(ui, |ui| for k in art::KINDS { ui.selectable_value(&mut r.look, k.into(), k); }));
            row(ui, "Karts feel", |ui| _ = egui::ComboBox::from_id_salt("road feel").width(140.).height(400.).selected_text(maker::surface_name(r.surface)).show_ui(ui, |ui| for x in 0..32 { ui.selectable_value(&mut r.surface, x, maker::surface_name(x)).on_hover_text(kcl::SURFACES[x as usize].1); })); switch(ui, "Tricks allowed", &mut r.trick);
            slide(ui, "Leans into bends", &mut r.bank, 0.0..=45.0, "°"); switch(ui, "Joins up at the end", &mut r.closed); switch(ui, "Straight between points", &mut r.straight); if r.stops.iter().any(|s| s.jump) { slide(ui, "Ramp before jumps", &mut r.kick, 0.0..=1500.0, ""); }
            head(ui, "At its sides"); ui.horizontal_wrapped(|ui| for (k, n, t) in EDGES { if ui.selectable_label(r.edge == k, n).on_hover_text(t).clicked() { r.edge = k; } }); if matches!(r.edge, Edge::Wall | Edge::Rail) { slide(ui, "Height", &mut r.high, 100.0..=2000.0, ""); }
            head(ui, "Below it"); ui.horizontal_wrapped(|ui| for (k, n, t) in UNDERS { if ui.selectable_label(r.under == k, n).on_hover_text(t).clicked() { r.under = k; } }); if r.under != Under::Slopes { slide(ui, "Thickness", &mut r.thick, 20.0..=2000.0, ""); } if r.under == Under::Pillars { slide(ui, "Between pillars", &mut r.spacing, 800.0..=15_000.0, ""); }
            let long: f32 = r.slices().iter().filter_map(|s| s.last()).map(|s| s.gone).sum(); let steep = r.slices().iter().flatten().map(|s| s.dir.y.abs().asin().to_degrees()).fold(0f32, f32::max); value(ui, "Length", format!("{long:.0}")); value(ui, "Steepest", format!("{steep:.0}°")); if steep > 40. { note(ui, "Karts slide back on anything steeper than about 40°."); }
        });
        if self.road.road != before && !ctx.input(|i| i.pointer.any_down()) || self.road.road != before && ctx.input(|i| i.pointer.any_pressed()) { let now = std::mem::replace(&mut self.road.road, before); self.road.mark(); self.road.road = now; }
        match act { 1 => self.build_road(&ctx), 2 => self.road.on = false, 3 => self.road.back(), 4 => self.drop_stop(), _ => {} }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: f32, y: f32, z: f32) -> Stop { Stop { at: vec3(x, y, z), ..Default::default() } }
    #[test]
    fn a_road_faces_up_and_stands_on_the_ground() {
        let r = Road { stops: vec![at(0., 1000., 0.), at(0., 1500., 6000.), at(5000., 2000., 9000.), at(11000., 1500., 9000.)], under: Under::Pillars, edge: Edge::Rail, bank: 20., ..Default::default() }; let (s, o) = r.build(&|_| Some(0.)).unwrap(); let (g, notes) = maker::solid(&s, &o); assert!(notes.is_empty(), "{notes:?}");
        let up = |t: &[[f32; 3]; 3]| { let [a, b, c] = t.map(Vec3::from); (b - a).cross(c - a).normalize().y }; let road: Vec<_> = g.iter().filter(|t| t.1 & 31 == 0).collect(); assert!(road.len() > 60 && road.iter().all(|t| up(&t.0) > 0.6)); assert!(s.parts.iter().any(|p| p.name == "newroad_pillar")); let low = s.bounds().0.y; assert!((-61. ..=-59.).contains(&low), "{low}");
        // the bend to the left leans to the left: its inner side is lower
        let l = r.slices(); assert_eq!(l.len(), 1); let mid = &l[0][l[0].len() / 2]; let turn = mid.right.y; let d = { let a = l[0][l[0].len() / 2 - 5].dir; let b = l[0][l[0].len() / 2 + 5].dir; a.cross(b).y }; assert!(turn.abs() > 0.05 && (turn > 0.) == (d > 0.), "right side {turn}, bend {d}");
    }
    #[test]
    fn a_jump_leaves_a_hole_and_a_ring_closes() {
        let mut r = Road { stops: vec![at(0., 0., 0.), at(0., 0., 5000.), at(0., 0., 9000.), at(0., 0., 14000.)], edge: Edge::Open, ..Default::default() }; r.stops[1].jump = true; let l = r.slices(); assert_eq!(l.len(), 2); assert!((l[0].last().unwrap().at.y - 350.).abs() < 1. && l[0].last().unwrap().at.z == 5000. && l[1][0].at.z == 9000. && l[1][0].at.y == 0.); let (s, o) = r.build(&|_| None).unwrap(); let (g, _) = maker::solid(&s, &o); assert!(!g.iter().filter(|t| t.1 & 31 == 0).any(|t| t.0.iter().any(|p| (5100. ..8900.).contains(&p[2]))));
        let mut r = Road { stops: (0..6).map(|i| { let a = i as f32 / 6. * std::f32::consts::TAU; at(a.cos() * 8000., 0., a.sin() * 8000.) }).collect(), closed: true, under: Under::Slopes, ..Default::default() }; let l = r.slices(); assert_eq!(l.len(), 1); assert!(l[0][0].at.distance(l[0].last().unwrap().at) < 1.); assert!((l[0].last().unwrap().gone - 50_265.).abs() < 1500.); r.stops[5].jump = true; assert_eq!(r.slices().len(), 1); r.stops[2].jump = true; assert_eq!(r.slices().len(), 2); assert!(Road::default().build(&|_| None).is_err());
    }
}
