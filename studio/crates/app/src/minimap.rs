//! The small map in the corner of a race: painted like a picture, and turned into the shapes the game wants.
use egui::{Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use glam::{Vec2, Vec3, Vec3Swizzles};
use mkw_models::{brres::Brres, mdl::{Mdl, Paint}, scene::{Mat, Point, Scene}};

use crate::App;
use crate::theme::{icon as ic, *};
use crate::view::fade;

type Res<T> = Result<T, String>;
pub const FILE: &str = "map_model.brres";
const MOST: usize = 900;
/// The map as a picture. 0 is empty; other cells hold the number of their colour, and higher ones lie on top.
#[derive(Clone, PartialEq)]
pub struct Map { pub lo: Vec2, pub cell: f32, pub w: usize, pub h: usize, pub cells: Vec<u8>, pub pal: Vec<[u8; 3]>, /** What the corner of the screen shows: left, top, right, bottom on the ground. */ pub frame: [f32; 4], pub y: f32 }
fn flat(v: [f32; 3]) -> Vec2 { Vec2::new(v[0], v[2]) }
impl Map {
    fn empty(lo: Vec2, hi: Vec2, frame: [f32; 4], y: f32) -> Self { let m = (hi - lo).max_element().max(1000.) * 0.12; let (lo, hi) = (lo - m, hi + m); let cell = (hi - lo).max_element() / MOST as f32; let n = |v: f32| (v / cell).ceil().max(1.) as usize; let (w, h) = (n(hi.x - lo.x), n(hi.y - lo.y)); Self { lo, cell, w, h, cells: vec![0; w * h], pal: vec![[255; 3]], frame, y } }
    /// The number of a colour, close ones being the same.
    pub fn colour(&mut self, c: [u8; 3], near: i32) -> u8 { if let Some(i) = self.pal.iter().position(|p| (0..3).all(|k| (p[k] as i32 - c[k] as i32).abs() <= near)) { return i as u8 + 1; } if self.pal.len() >= 250 { return self.pal.len() as u8; } self.pal.push(c); self.pal.len() as u8 }
    pub fn at(&self, p: Vec2) -> Option<usize> { let q = (p - self.lo) / self.cell; (q.x >= 0. && q.y >= 0. && (q.x as usize) < self.w && (q.y as usize) < self.h).then(|| q.y as usize * self.w + q.x as usize) }
    pub fn middle(&self, i: usize) -> Vec2 { self.lo + Vec2::new((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5) * self.cell }
    /// Every cell of a box on the ground that `f` agrees to.
    fn each(&mut self, a: Vec2, b: Vec2, mut f: impl FnMut(Vec2, &mut u8)) {
        let q = |v: f32, n: usize| (v / self.cell).clamp(0., n as f32) as usize; let (x0, y0) = (q(a.x - self.lo.x, self.w), q(a.y - self.lo.y, self.h)); let (x1, y1) = ((q(b.x - self.lo.x, self.w) + 1).min(self.w), (q(b.y - self.lo.y, self.h) + 1).min(self.h));
        for y in y0..y1 { for x in x0..x1 { let p = self.lo + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * self.cell; f(p, &mut self.cells[y * self.w + x]); } }
    }
    /// A round brush drawn from one place to another. `only`: cells of any other colour stay.
    pub fn stroke(&mut self, a: Vec2, b: Vec2, r: f32, c: u8, only: Option<u8>) { let d = b - a; let l = d.length_squared(); let r = r.max(self.cell * 0.71); self.each(a.min(b) - r, a.max(b) + r, |p, v| { let k = if l > 0. { ((p - a).dot(d) / l).clamp(0., 1.) } else { 0. }; if p.distance_squared(a + d * k) <= r * r && only.is_none_or(|o| o == *v) { *v = c; } }); }
    pub fn slab(&mut self, a: Vec2, b: Vec2, c: u8) { let (a, b) = (a.min(b), a.max(b)); self.each(a, b, |p, v| if p.cmpge(a).all() && p.cmple(b).all() { *v = c; }); }
    fn tri(&mut self, t: [Vec2; 3], c: u8) { let e = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a); self.each(t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]), |p, v| { let s = [e(t[0], t[1], p), e(t[1], t[2], p), e(t[2], t[0], p)]; if s.iter().all(|x| *x >= 0.) || s.iter().all(|x| *x <= 0.) { *v = c; } }); }
    /// The whole patch of one colour that a place belongs to.
    pub fn fill(&mut self, at: Vec2, c: u8) { let Some(i) = self.at(at) else { return }; let was = self.cells[i]; if was == c || was == 0 { return; } let mut l = vec![i]; self.cells[i] = c; while let Some(i) = l.pop() { let (x, y) = (i % self.w, i / self.w); for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < self.w, i + 1), (y > 0, i.wrapping_sub(self.w)), (y + 1 < self.h, i + self.w)] { if ok && self.cells[j] == was { self.cells[j] = c; l.push(j); } } } }
    /// Colours the road between two places of the lap, in the direction of driving. Roads that cross it stay as they are.
    pub fn stretch(&mut self, lap: &[Vec3], from: usize, to: usize, c: u8) {
        let n = lap.len(); if n < 3 { return; } let l: Vec<Vec2> = lap.iter().map(|p| p.xz()).collect(); let long = (to + n - from) % n;
        for i in 0..self.cells.len() { if self.cells[i] == 0 { continue; } let p = self.middle(i); let k = (0..n).min_by(|a, b| l[*a].distance_squared(p).total_cmp(&l[*b].distance_squared(p))).unwrap(); let at = (k + n - from) % n; if at > long { continue; }
            // straight across the road at both ends
            let past = |k: usize| (p - l[k]).dot(l[(k + 1) % n] - l[(k + n - 1) % n]); if at == 0 && past(from) < 0. || at == long && past(to) > 0. { continue; } self.cells[i] = c; }
    }
    /// Makes everything a cell wider, or thinner.
    pub fn grow(&mut self, by: i32) { for _ in 0..by.unsigned_abs() { let was = self.cells.clone(); for y in 0..self.h { for x in 0..self.w { let i = y * self.w + x; let mut round = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(|(a, b): (i32, i32)| { let (x, y) = (x as i32 + a, y as i32 + b); if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { 0 } else { was[y as usize * self.w + x as usize] } }); if by > 0 { if was[i] == 0 && let Some(v) = round.find(|v| *v > 0) { self.cells[i] = v; } } else if was[i] > 0 && round.any(|v| v == 0) { self.cells[i] = 0; } } } } }
    /// The ground that everything drawn covers.
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> { let l: Vec<usize> = (0..self.cells.len()).filter(|i| self.cells[*i] > 0).collect(); if l.is_empty() { return None; } Some(l.into_iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), i| (a.min(self.middle(i)), b.max(self.middle(i))))) }
    /// A square frame around everything, as the game's own maps mostly have.
    pub fn fit(&mut self) { if let Some((a, b)) = self.bounds() { let (m, h) = ((a + b) / 2., (b - a).max_element() / 2. * 1.12 + 2000.); self.frame = [m.x - h, m.y - h, m.x + h, m.y + h]; } }
    pub fn read(b: &Brres, ground: &[Vec3]) -> Res<Self> {
        let s = Scene::from_brres(b, None)?; let m = Mdl::read(b, None)?; let w = m.world(); let bone = |n: &str| m.bones.iter().position(|b| b.block.name == n).map(|i| w[i].w_axis.truncate()); let (ld, ru) = (bone("posLD"), bone("posRU")); let mut t: Vec<([Vec3; 3], [u8; 3])> = s.parts.iter().flat_map(|p| &p.tris).map(|t| (t.map(|p| p.pos), [t[0].col[0], t[0].col[1], t[0].col[2]])).collect();
        let (mut lo, mut hi) = t.iter().flat_map(|t| t.0).chain(ground.iter().copied()).fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p.xz()), b.max(p.xz()))); let frame = match (ld, ru) { (Some(l), Some(r)) => [l.x.min(r.x), l.z.min(r.z), l.x.max(r.x), l.z.max(r.z)], _ if lo.x < hi.x => [lo.x, lo.y, hi.x, hi.y], _ => [-10_000., -10_000., 10_000., 10_000.] };
        (lo, hi) = (lo.min(Vec2::new(frame[0], frame[1])), hi.max(Vec2::new(frame[2], frame[3]))); let y = if t.is_empty() { 0. } else { t.iter().map(|t| t.0[0].y).sum::<f32>() / t.len() as f32 }; let mut o = Self::empty(lo, hi, frame, y); o.pal.clear();
        // what covers most is at the bottom
        let mut size: Vec<([u8; 3], f32)> = vec![]; for (p, c) in &t { let a = (p[1].xz() - p[0].xz()).perp_dot(p[2].xz() - p[0].xz()).abs(); match size.iter_mut().find(|x| (0..3).all(|k| (x.0[k] as i32 - c[k] as i32).abs() <= 9)) { Some(x) => x.1 += a, None => size.push((*c, a)) } } size.sort_by(|a, b| b.1.total_cmp(&a.1)); o.pal = size.into_iter().take(250).map(|x| x.0).collect(); if o.pal.is_empty() { o.pal.push([255; 3]); }
        t.sort_by(|a, b| a.0[0].y.total_cmp(&b.0[0].y)); for (p, c) in t { let c = o.colour(c, 9); o.tri(p.map(|p| p.xz()), c); } Ok(o)
    }
    /// Draws the ground itself: every surface `wanted` agrees to, seen from above.
    pub fn from_ground(&mut self, tris: &[([[f32; 3]; 3], u16)], wanted: &dyn Fn(u16) -> bool, c: u8) { for (t, f) in tris { let [a, b, d] = t.map(Vec3::from); if wanted(f & 31) && (b - a).cross(d - a).normalize_or(Vec3::ZERO).y > 0.3 { self.tri(t.map(flat), c); } } }
    /// As the game wants it. Also says how many triangles it became.
    pub fn write(&self) -> Res<(Vec<u8>, usize)> {
        let mut s = Scene::default(); let m = s.mat(Mat { paint: Paint { both: true, fog: false, ..Default::default() }, ..Mat::plain("map_m", [1.; 4]) }); let i = s.part("map", m);
        for (k, c) in self.pal.iter().enumerate() { let k = k + 1; if !self.cells.contains(&(k as u8)) { continue; } let mask: Vec<bool> = self.cells.iter().map(|v| *v as usize >= k).collect(); let y = self.y + 40. * k as f32; let col = [c[0], c[1], c[2], 255];
            for t in shapes(&mask, self.w, self.h) { s.parts[i].tris.push(t.map(|p| { let p = self.lo + p * self.cell; Point { pos: Vec3::new(p.x, y, p.y), col, ..Default::default() } })); } }
        let n = s.parts[i].tris.len(); if n == 0 { return Err("There's nothing on the map.".into()); } if n > 12_000 { return Err("The map has too many small bits for the game. Draw it plainer.".into()); }
        let mut b = Brres::empty(); let mut d = Mdl::new("map"); let f = self.frame; d.add_bone("posLD", Some(0), Vec3::new(f[0], 0., f[3]), Vec3::ZERO); d.add_bone("posRU", Some(0), Vec3::new(f[2], 0., f[1]), Vec3::ZERO); s.fill(&mut d, &mut b, 64, &|_| None)?; b.put(mkw_models::mdl::MODELS, "map", Some(&d.write()))?; Ok((b.bytes, n))
    }
    pub fn image(&self) -> egui::ColorImage { let mut o = Vec::with_capacity(self.cells.len()); for v in &self.cells { o.push(if *v == 0 { Color32::TRANSPARENT } else { let c = self.pal[*v as usize - 1]; Color32::from_rgb(c[0], c[1], c[2]) }); } egui::ColorImage::new([self.w, self.h], o) }
}
/// The outlines of everything that's set, smoothed: outer ones turn one way, holes the other.
fn outlines(m: &[bool], w: usize, h: usize) -> Vec<Vec<Vec2>> {
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && m[y as usize * w + x as usize];
    // edges with what is set on their right hand side, each named by where it starts and its direction
    let mut left: std::collections::BTreeSet<(i32, i32, u8)> = Default::default(); for y in 0..h as i32 { for x in 0..w as i32 { if !on(x, y) { continue; } if !on(x, y - 1) { left.insert((x, y, 0)); } if !on(x + 1, y) { left.insert((x + 1, y, 1)); } if !on(x, y + 1) { left.insert((x + 1, y + 1, 2)); } if !on(x - 1, y) { left.insert((x, y + 1, 3)); } } }
    let step = |d: u8| [(1, 0), (0, 1), (-1, 0), (0, -1)][d as usize]; let mut o = vec![];
    while let Some(e) = left.first().copied() { let mut l = vec![]; let mut c = e; loop { left.remove(&c); let s = step(c.2); l.push(Vec2::new(c.0 as f32 + s.0 as f32 / 2., c.1 as f32 + s.1 as f32 / 2.)); let (x, y) = (c.0 + s.0, c.1 + s.1); let Some(d) = [(c.2 + 1) % 4, c.2, (c.2 + 3) % 4].into_iter().find(|d| left.contains(&(x, y, *d))) else { break }; c = (x, y, d); } if l.len() >= 4 { let l = plain(&l, 0.55); if l.len() >= 3 { o.push(l); } } } o
}
/// Leaves out the points that a line can do without.
fn plain(l: &[Vec2], most: f32) -> Vec<Vec2> {
    fn part(l: &[Vec2], most: f32, o: &mut Vec<Vec2>) { let (a, b) = (l[0], l[l.len() - 1]); let d = b - a; let far = |p: Vec2| if d.length_squared() > 0. { (p - a).perp_dot(d).abs() / d.length() } else { p.distance(a) }; let k = (1..l.len() - 1).max_by(|i, j| far(l[*i]).total_cmp(&far(l[*j]))); match k { Some(k) if far(l[k]) > most => { part(&l[..=k], most, o); part(&l[k..], most, o); } _ => o.push(a) } }
    let far = (0..l.len()).max_by(|i, j| l[*i].distance_squared(l[0]).total_cmp(&l[*j].distance_squared(l[0]))).unwrap(); let mut o = vec![]; if far == 0 { return o; } part(&l[..=far], most, &mut o); let back: Vec<Vec2> = l[far..].iter().copied().chain([l[0]]).collect(); part(&back, most, &mut o); o
}
fn area(l: &[Vec2]) -> f32 { (0..l.len()).map(|i| l[i].perp_dot(l[(i + 1) % l.len()])).sum::<f32>() / 2. }
fn inside(l: &[Vec2], p: Vec2) -> bool { let mut o = false; let mut j = l.len() - 1; for i in 0..l.len() { let (a, b) = (l[i], l[j]); if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { o = !o; } j = i; } o }
/// Triangles for everything that's set.
fn shapes(m: &[bool], w: usize, h: usize) -> Vec<[Vec2; 3]> {
    let l = outlines(m, w, h); let (mut outer, holes): (Vec<_>, Vec<_>) = l.into_iter().map(|l| (area(&l), l)).filter(|x| x.0.abs() > 1.5).partition(|x| x.0 > 0.); outer.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut own: Vec<Vec<Vec<Vec2>>> = vec![vec![]; outer.len()];
    for (_, p) in holes { if let Some(i) = outer.iter().position(|o| inside(&o.1, p[0])) { own[i].push(p); } }
    use rayon::prelude::*; outer.into_par_iter().zip(own).flat_map_iter(|((_, o), h)| ears(o, h)).collect()
}
/// One outline with holes in it, cut into triangles.
fn ears(mut o: Vec<Vec2>, mut holes: Vec<Vec<Vec2>>) -> Vec<[Vec2; 3]> {
    let right = |h: &Vec<Vec2>| (0..h.len()).max_by(|a, b| h[*a].x.total_cmp(&h[*b].x)).unwrap(); holes.sort_by(|a, b| b[right(b)].x.total_cmp(&a[right(a)].x));
    let cross = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a); let within = |a: Vec2, b: Vec2, c: Vec2, p: Vec2| cross(a, b, p) >= 0. && cross(b, c, p) >= 0. && cross(c, a, p) >= 0.;
    for h in holes { let k = right(&h); let p = h[k]; let n = o.len();
        // a bridge from the hole's rightmost point to a corner it can see
        let mut hit: Option<(f32, usize)> = None; for i in 0..n { let (a, b) = (o[i], o[(i + 1) % n]); if (a.y <= p.y && b.y >= p.y || b.y <= p.y && a.y >= p.y) && a.y != b.y { let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x); if x >= p.x && hit.is_none_or(|h| x < h.0) { hit = Some((x, if a.x > b.x { i } else { (i + 1) % n })); } } }
        let Some((x, mut to)) = hit else { continue }; let q = Vec2::new(x, p.y); let (a, b) = if o[to].y > p.y { (q, o[to]) } else { (o[to], q) }; let mut best = f32::MAX; let far = to; for i in 0..n { let c = o[i]; if i != far && c.x >= p.x && within(p, a, b, c) { let t = (c.y - p.y).abs() / (c.x - p.x).max(1e-6); let (l, r) = (o[(i + n - 1) % n], o[(i + 1) % n]); let sees = if cross(l, c, r) > 0. { cross(l, c, p) >= 0. && cross(c, r, p) >= 0. } else { cross(l, c, p) >= 0. || cross(c, r, p) >= 0. }; if t < best && sees { best = t; to = i; } } }
        let bridge: Vec<Vec2> = [o[to]].into_iter().chain(h[k..].iter().copied()).chain(h[..=k].iter().copied()).collect(); o.splice(to..to, bridge); }
    let mut out = vec![]; let mut l: Vec<usize> = (0..o.len()).collect(); let mut i = 0; let mut tried = 0;
    while l.len() > 3 { let n = l.len(); let (a, b, c) = (o[l[(i + n - 1) % n]], o[l[i % n]], o[l[(i + 1) % n]]); let k = cross(a, b, c); let ear = k > 1e-7 && !l.iter().any(|j| { let p = o[*j]; p != a && p != b && p != c && within(a, b, c, p) }); if ear || k.abs() <= 1e-7 || tried > n { if k.abs() > 1e-7 { out.push([a, b, c]); } l.remove(i % n); tried = 0; i = i.saturating_sub(1); if !l.is_empty() { i %= l.len(); } } else { tried += 1; i = (i + 1) % n; } }
    if l.len() == 3 { out.push([o[l[0]], o[l[1]], o[l[2]]]); } out
}
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Tool { #[default] Paint, Erase, Recolour, Fill, Line, Slab, Stretch, Frame }
const TOOLS: [(Tool, &str, &str, &str); 8] = [(Tool::Paint, ic::PAINT_BRUSH, "Paint", "Adds to the map in the chosen colour"), (Tool::Erase, ic::ERASER, "Erase", "Takes away (or the right mouse button with any tool)"), (Tool::Recolour, ic::PALETTE, "Recolour", "Changes only the colour the stroke began on"), (Tool::Fill, ic::PAINT_BUCKET, "Fill", "Recolours a whole patch"), (Tool::Line, ic::LINE_SEGMENT, "Line", "A straight line, as wide as the brush"), (Tool::Slab, ic::RECTANGLE, "Box", "A box"), (Tool::Stretch, ic::PATH, "Stretch", "Drag along the road: everything between is coloured, from the start of the drag to its end in the direction of driving"), (Tool::Frame, ic::FRAME_CORNERS, "Frame", "What the corner of the screen shows. Drag its edges")];
#[derive(Default)]
pub struct Sketch { pub map: Option<Map>, pub open: bool, undo: Vec<Map>, redo: Vec<Map>, pub tool: Tool, pub colour: [u8; 3], pub size: f32, pic: Option<egui::TextureHandle>, stale: bool, ground: Option<egui::TextureHandle>, zoom: f32, off: Vec2, pull: Option<(Vec2, Vec2, u8, u8)>, edge: usize, pub saved: bool }
impl Sketch {
    pub fn forget(&mut self) { let (c, s) = (self.colour, self.size); *self = Self { colour: c, size: s, ..Default::default() }; }
    pub fn mark(&mut self) { if let Some(m) = &self.map { self.undo.push(m.clone()); if self.undo.len() > 60 { self.undo.remove(0); } self.redo.clear(); } self.stale = true; self.saved = false; }
    pub fn step(&mut self, back: bool) { let (a, b) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) }; if let Some(m) = a.pop() && let Some(now) = self.map.replace(m) { b.push(now); self.stale = true; self.saved = false; } }
}
/// The open track's map, or an empty one the size of its ground.
pub fn of(c: &crate::course::Course) -> Map {
    let g: Vec<Vec3> = crate::shape::ground_of(c).iter().flat_map(|t| t.0).map(Vec3::from).collect(); let b = c.doc.files.get(FILE).and_then(|b| Brres::parse(b).ok()); if let Some(m) = b.and_then(|b| Map::read(&b, &g).ok()) { return m; }
    let (lo, hi) = g.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p.xz()), b.max(p.xz()))); let (lo, hi) = if lo.x < hi.x { (lo, hi) } else { (Vec2::splat(-10_000.), Vec2::splat(10_000.)) }; Map::empty(lo, hi, [lo.x, lo.y, hi.x, hi.y], 1000.)
}
/// Whether a kind of ground is road to drive on.
pub fn road(k: u16) -> bool { matches!(k, 0 | 1 | 5..=8 | 21..=23 | 29) }
/// Puts a map into the track, as one step to undo.
pub fn keep(c: &mut crate::course::Course, m: &Map) -> Res<usize> { let (b, n) = m.write()?; c.mark("change the small map"); std::sync::Arc::make_mut(&mut c.doc.files).set(FILE, b); let p = crate::course::load_model(&c.doc.files, FILE)?; c.models.insert(FILE.into(), p); Ok(n) }
impl App {
    pub fn open_map(&mut self) { let Some(c) = &self.course else { return }; let m = of(c); let s = &mut self.sketch; s.forget(); s.map = Some(m); s.open = true; s.stale = true; s.saved = true; if s.size <= 0. { s.size = 1400.; s.colour = [255, 200, 40]; } }
    pub fn sketch_view(&mut self, ui: &mut Ui) {
        let q = p(); let ctx = ui.ctx().clone(); let Some(c) = &self.course else { return }; let s = &mut self.sketch; if s.map.is_none() { s.map = Some(of(c)); s.stale = true; } let mut out = 0;
        if !ctx.text_edit_focused() { let hit = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k)); if hit(egui::Key::Z) { s.step(true); } if hit(egui::Key::Y) { s.step(false); } }
        ui.horizontal(|ui| {
            if ui.button(format!("{}  Back to the track", ic::ARROW_LEFT)).clicked() { out = 1; } ui.add_space(8.); for (t, i, n, tip) in TOOLS { if tool(ui, i, s.tool == t, &format!("{n}. {tip}")).clicked() { s.tool = t; } } ui.add_space(8.); if tool(ui, ic::ARROW_U_UP_LEFT, false, "Undo (Ctrl+Z)").clicked() { s.step(true); } if tool(ui, ic::ARROW_U_UP_RIGHT, false, "Redo (Ctrl+Y)").clicked() { s.step(false); }
            ui.add_space(8.); if ui.add_enabled(!s.saved, egui::Button::new(RichText::new(format!("{}  Put into the track", ic::CHECK)).font(bold(15.)))).clicked() { out = 2; }
        });
        if s.ground.is_none() && let Some(m) = &s.map { let mut g = Map { cells: vec![0; m.w * m.h], ..m.clone() }; let t = crate::shape::ground_of(c); g.from_ground(&t, &|k| k != 16 && k < 18 || matches!(k, 19 | 21..=23 | 29), 1); g.from_ground(&t, &road, 2); g.pal = vec![[120; 3], [165; 3]]; s.ground = Some(ctx.load_texture("map ground", g.image(), egui::TextureOptions::LINEAR)); }
        if std::mem::take(&mut s.stale) && let Some(m) = &s.map { let i = m.image(); match &mut s.pic { Some(t) if t.resolution() == [m.w, m.h] => t.set(i, egui::TextureOptions::LINEAR), _ => s.pic = Some(ctx.load_texture("small map", i, egui::TextureOptions::LINEAR)) } }
        let Some(m) = &mut s.map else { return }; let r = ui.available_rect_before_wrap(); let resp = ui.interact(r, ui.scope_id().with("small map"), Sense::click_and_drag()); let pt = ui.painter_at(r); pt.rect_filled(r, 0., q.back); let all = Vec2::new(m.w as f32, m.h as f32) * m.cell; let base = ((r.width() - 30.) / all.x).min((r.height() - 30.) / all.y); if s.zoom <= 0. { s.zoom = 1.; }
        if let Some(h) = resp.hover_pos() { let w = ctx.input(|i| i.smooth_scroll_delta().y); if w != 0. { let k = base * s.zoom; let g = (Vec2::new(h.x - r.center().x, h.y - r.center().y) - s.off) / k; s.zoom = (s.zoom * (w * 0.004).exp()).clamp(0.6, 14.); s.off = Vec2::new(h.x - r.center().x, h.y - r.center().y) - g * base * s.zoom; } } if ctx.input(|i| i.pointer.middle_down()) && resp.hovered() { let d = ctx.input(|i| i.pointer.delta()); s.off += Vec2::new(d.x, d.y); }
        let k = base * s.zoom; let mid = m.lo + all / 2.; let off = s.off; let to = |p: Vec2| -> Pos2 { let d = (p - mid) * k + off; r.center() + vec2(d.x, d.y) }; let from = |p: Pos2| (Vec2::new(p.x - r.center().x, p.y - r.center().y) - off) / k + mid;
        let whole = Rect::from_min_max(to(m.lo), to(m.lo + all)); let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)); if let Some(t) = &s.ground { pt.image(t.id(), whole, uv, Color32::from_white_alpha(70)); } if let Some(t) = &s.pic { pt.image(t.id(), whole, uv, Color32::from_white_alpha(215)); }
        if !c.lap.is_empty() { pt.add(egui::Shape::closed_line(c.lap.iter().map(|p| to(p.xz())).collect(), Stroke::new(1., fade(q.accent, 0.5)))); let (a, b) = (c.lap[0].xz(), c.lap[c.lap.len().min(8) - 1].xz()); pt.arrow(to(a), (to(b) - to(a)).normalized() * 34., Stroke::new(3., q.accent)); }
        let f = m.frame; let fr = Rect::from_min_max(to(Vec2::new(f[0], f[1])), to(Vec2::new(f[2], f[3]))); pt.rect_stroke(fr, 0., Stroke::new(if s.tool == Tool::Frame { 2.5 } else { 1.2 }, q.accent), StrokeKind::Middle); pt.text(fr.left_top() + vec2(6., 4.), Align2::LEFT_TOP, "Shown in the race", body(12.), q.accent);
        // painting
        let now = ctx.input(|i| i.pointer.latest_pos()); let (down, rub) = ctx.input(|i| (i.pointer.primary_down() || i.pointer.secondary_down(), i.pointer.secondary_down())); let rad = s.size / 2.;
        if let Some(h) = resp.hover_pos() { let c = Color32::from_rgb(s.colour[0], s.colour[1], s.colour[2]); if matches!(s.tool, Tool::Paint | Tool::Erase | Tool::Recolour | Tool::Line) { pt.circle_stroke(h, (rad * k).max(1.), Stroke::new(1.5, if s.tool == Tool::Erase || rub { q.bad } else { c })); ctx.set_cursor_icon(egui::CursorIcon::Crosshair); } }
        if s.pull.is_none() && down && resp.is_pointer_button_down_on() && !ctx.input(|i| i.pointer.middle_down()) && let Some(h) = now { let p = from(h); let before = m.clone(); let c = if rub || s.tool == Tool::Erase { 0 } else { m.colour(s.colour, 0) }; let on = m.at(p).map_or(0, |i| m.cells[i]); let d = [(p.x - f[0]).abs(), (p.y - f[1]).abs(), (p.x - f[2]).abs(), (p.y - f[3]).abs()]; s.edge = (0..4).min_by(|a, b| d[*a].total_cmp(&d[*b])).unwrap(); s.undo.push(before); s.redo.clear(); s.saved = false; s.pull = Some((p, p, c, on)); if s.tool == Tool::Fill { m.fill(p, c); s.stale = true; } }
        if let (Some((a, last, c, on)), Some(h)) = (s.pull, now) { let p = from(h); let straight = matches!(s.tool, Tool::Line | Tool::Slab | Tool::Stretch); let rub = c == 0;
            match s.tool { Tool::Paint | Tool::Erase => { m.stroke(last, p, rad, c, None); s.stale = true; } Tool::Recolour if on > 0 && on != c => { m.stroke(last, p, rad, c, Some(on)); s.stale = true; } Tool::Frame => { m.frame[s.edge] = [p.x, p.y, p.x, p.y][s.edge]; } Tool::Line => { pt.line_segment([to(a), h], Stroke::new(s.size * k, fade(if rub { q.bad } else { Color32::from_rgb(s.colour[0], s.colour[1], s.colour[2]) }, 0.6))); } Tool::Slab => { pt.rect_filled(Rect::from_two_pos(to(a), h), 0., fade(if rub { q.bad } else { Color32::from_rgb(s.colour[0], s.colour[1], s.colour[2]) }, 0.6)); }
                Tool::Stretch if self.course.as_ref().is_some_and(|c| c.lap.len() > 2) => { let l = &self.course.as_ref().unwrap().lap; let near = |p: Vec2| (0..l.len()).min_by(|a, b| l[*a].xz().distance_squared(p).total_cmp(&l[*b].xz().distance_squared(p))).unwrap(); let (i, j) = (near(a), near(p)); let n = l.len(); let line: Vec<Pos2> = (0..=(j + n - i) % n).map(|d| to(l[(i + d) % n].xz())).collect(); pt.line(line, Stroke::new(5., Color32::from_rgb(s.colour[0], s.colour[1], s.colour[2]))); if !down { m.stretch(l, i, j, c); s.stale = true; } } _ => {} }
            if !straight { s.pull = Some((a, p, c, on)); } if !down { match s.tool { Tool::Line => { m.stroke(a, p, rad, c, None); s.stale = true; } Tool::Slab => { m.slab(a, p, c); s.stale = true; } Tool::Frame => { let f = m.frame; m.frame = [f[0].min(f[2]), f[1].min(f[3]), f[0].max(f[2]), f[1].max(f[3])]; } _ => {} } s.pull = None; if s.undo.last() == s.map.as_ref() { s.undo.pop(); } }
        }
        // as small as it is in a race
        if let (Some(m), Some(t)) = (&s.map, &s.pic) { let f = m.frame; let size = Vec2::new(f[2] - f[0], f[3] - f[1]).max(Vec2::ONE); let b = size * (150. / size.max_element()); let r = Rect::from_min_size(r.right_bottom() - vec2(b.x + 16., b.y + 16.), vec2(b.x, b.y)); pt.rect_filled(r.expand(8.), 8., Color32::from_rgb(70, 120, 160)); let rel = |x: f32, z: f32| pos2((x - m.lo.x) / all.x, (z - m.lo.y) / all.y); ui.painter_at(r).image(t.id(), r, Rect::from_min_max(rel(f[0], f[1]), rel(f[2], f[3])), Color32::from_white_alpha(230)); }
        match out { 1 => { if self.sketch.saved { self.sketch.open = false; } else { self.keep_map(&ctx); self.sketch.open = false; } } 2 => self.keep_map(&ctx), _ => {} }
    }
    pub fn keep_map(&mut self, ctx: &egui::Context) { let (Some(m), Some(c)) = (self.sketch.map.clone(), self.course.as_mut()) else { return }; match keep(c, &m) { Ok(n) => { self.sketch.saved = true; self.upload(); self.say(ctx, format!("The small map is in the track: {n} triangles")); } Err(e) => self.say(ctx, e) } }
    pub fn map_side(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let q = p(); title(ui, "The small map"); note(ui, "The grey ground underneath is the track itself. Paint the way over it, then put it into the track."); let s = &mut self.sketch; let mut act = 0;
        head(ui, "Brush"); row(ui, "Colour", |ui| _ = ui.color_edit_button_srgb(&mut s.colour)); slide(ui, "Width", &mut s.size, 100.0..=8000.0, "#");
        if let Some(m) = &s.map { let used: std::collections::BTreeSet<u8> = m.cells.iter().copied().filter(|v| *v > 0).collect(); ui.horizontal_wrapped(|ui| for v in &used { let c = m.pal[*v as usize - 1]; let (r, resp) = ui.allocate_exact_size(vec2(26., 26.), Sense::click()); ui.painter().rect_filled(r, 6., Color32::from_rgb(c[0], c[1], c[2])); if c == s.colour { ui.painter().rect_stroke(r, 6., Stroke::new(2., q.accent), StrokeKind::Inside); } if resp.on_hover_text("On the map. Click to paint with it").clicked() { s.colour = c; } }); }
        head(ui, "Draw it for me"); for (n, i, t, tip) in [(1, ic::ROAD_HORIZON, "The road", "Every surface that is road, seen from above"), (2, ic::MOUNTAINS, "All the ground", "Grass, sand and everything else one can drive on too"), (3, ic::PATH, "A line along the lap", "As wide as the brush"), (4, ic::FLAG_CHECKERED, "The start line", "A dark bar where the lap begins")] { if wide(ui, &format!("{i}  {t}")).on_hover_text(tip).clicked() { act = n; } }
        head(ui, "Whole map"); ui.horizontal(|ui| { if ui.button("Wider").on_hover_text("Thin roads are easier to see").clicked() { act = 5; } if ui.button("Thinner").clicked() { act = 6; } if ui.button("Clear").clicked() { act = 7; } }); if wide(ui, &format!("{}  Fit the frame", ic::FRAME_CORNERS)).on_hover_text("Shows everything on the map, no more").clicked() { act = 8; }
        head(ui, "File"); if wide(ui, &format!("{}  Take one from a file", ic::DOWNLOAD_SIMPLE)).clicked() { act = 9; } if wide(ui, &format!("{}  Save as a file", ic::EXPORT)).clicked() { act = 10; } note(ui, "Races draw it nearly white, whatever its colours are; battle arenas show them. Dark parts stay darker everywhere.");
        let Some(c) = &self.course else { return }; if act == 0 { return; } if act < 9 { s.mark(); } let col = s.colour; let size = s.size; let Some(m) = &mut s.map else { return };
        match act { 1 | 2 => { let v = m.colour(col, 0); let t = crate::shape::ground_of(c); if act == 2 { m.from_ground(&t, &|k| k < 9 || matches!(k, 19 | 21..=23 | 29), v); } else { m.from_ground(&t, &road, v); } } 3 => { let v = m.colour(col, 0); for i in 0..c.lap.len() { m.stroke(c.lap[i].xz(), c.lap[(i + 1) % c.lap.len()].xz(), size / 2., v, None); } }
            4 => { let v = m.colour([102; 3], 0); if let Some(r) = c.doc.kmp.rows(b"CKPT").first() { let f = |k: usize| mkw_formats::kmp::get_f32(r, k); m.stroke(Vec2::new(f(0), f(4)), Vec2::new(f(8), f(12)), size * 0.25, v, None); // only on the road
                if let Some(was) = s.undo.last() { for (n, w) in m.cells.iter_mut().zip(&was.cells) { if *w == 0 { *n = 0; } } } } }
            5 => m.grow(2), 6 => m.grow(-2), 7 => m.cells.fill(0), 8 => m.fit(), 9 => if let Some(f) = rfd::FileDialog::new().add_filter("Model", &["brres"]).pick_file() { let g: Vec<Vec3> = crate::shape::ground_of(c).iter().flat_map(|t| t.0).map(Vec3::from).collect(); match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| Brres::parse(&b)).and_then(|b| Map::read(&b, &g)) { Ok(n) => { s.mark(); s.map = Some(n); s.ground = None; } Err(e) => self.say(ctx, e) } },
            _ => if let Some(f) = rfd::FileDialog::new().set_file_name(FILE).save_file() { let r = m.write().and_then(|b| crate::vfs::write_safely(&f, &b.0)); self.say(ctx, match r { Ok(()) => "Saved".into(), Err(e) => e }); } }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn map() -> Map { Map { lo: Vec2::ZERO, cell: 10., w: 200, h: 200, cells: vec![0; 40_000], pal: vec![[255; 3]], frame: [0., 0., 2000., 2000.], y: 100. } }
    fn covers(m: &Map, back: &Map) -> f32 { let n = m.cells.iter().enumerate().filter(|(i, v)| { let b = back.at(m.middle(*i)).map_or(0, |i| back.cells[i]); let (a, b) = (if **v > 0 { Some(m.pal[**v as usize - 1]) } else { None }, if b > 0 { Some(back.pal[b as usize - 1]) } else { None }); a == b }).count(); n as f32 / m.cells.len() as f32 }
    #[test]
    fn a_ring_with_colours_comes_back() {
        let mut m = map(); for i in 0..60 { let a = |i: usize| { let t = i as f32 / 60. * std::f32::consts::TAU; Vec2::new(1000. + 700. * t.cos(), 1000. + 600. * t.sin()) }; m.stroke(a(i), a(i + 1), 90., 1, None); } let red = m.colour([200, 30, 30], 0); m.stroke(Vec2::new(1700., 900.), Vec2::new(1700., 1100.), 60., red, Some(1)); m.slab(Vec2::new(900., 900.), Vec2::new(1100., 1100.), red);
        let (b, n) = m.write().unwrap(); assert!(n < 900, "{n}"); let r = Map::read(&Brres::parse(&b).unwrap(), &[]).unwrap(); assert_eq!(r.frame, m.frame); let c = covers(&m, &r); assert!(c > 0.985, "{c}"); assert_eq!(r.cells[r.at(Vec2::new(1000., 700.)).unwrap()], 0, "the hole stays a hole");
    }
    #[test]
    fn the_games_maps_come_back() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files/Race/Course"); let mut n = 0; for t in ["castle_course", "koopa_course", "old_battle3_gba", "treehouse_course", "rainbow_course", "old_peach_gc"] { let Ok(b) = std::fs::read(d.join(format!("{t}.szs"))) else { continue }; let a = mkw_formats::archive::Archive::parse(&b).unwrap(); let m = Map::read(&Brres::parse(a.get(FILE).unwrap()).unwrap(), &[]).unwrap(); let (b, k) = m.write().unwrap(); let r = Map::read(&Brres::parse(&b).unwrap(), &[]).unwrap(); let c = covers(&m, &r); eprintln!("{t}: {k} triangles, {:.2}% the same", c * 100.); assert!(c > 0.97, "{t} {c}"); for i in 0..4 { assert!((m.frame[i] - r.frame[i]).abs() < 1.); } n += 1; } eprintln!("{n} maps");
    }
    #[test]
    fn a_stretch_leaves_the_other_road_alone() {
        // a figure of eight: the lap crosses itself in the middle
        let lap: Vec<Vec3> = (0..200).map(|i| { let t = i as f32 / 200. * std::f32::consts::TAU; Vec3::new(1000. + 700. * t.sin(), 0., 1000. + 700. * (2. * t).sin() / 2.) }).collect(); let mut m = map(); for i in 0..200 { m.stroke(lap[i].xz(), lap[(i + 1) % 200].xz(), 50., 1, None); } let c = m.colour([9, 9, 200], 0); m.stretch(&lap, 80, 120, c);
        let at = |i: usize| m.cells[m.at(lap[i].xz()).unwrap()]; assert_eq!([at(85), at(115), at(70), at(130), at(10), at(190)], [c, c, 1, 1, 1, 1]);
        let mut m = map(); m.stroke(Vec2::new(300., 1000.), Vec2::new(1700., 1000.), 50., 1, None); let n = m.cells.iter().filter(|v| **v > 0).count(); m.grow(2); assert!(m.cells.iter().filter(|v| **v > 0).count() > n + 400); m.grow(-2); let k = m.cells.iter().filter(|v| **v > 0).count(); assert!(k.abs_diff(n) < 40, "{k} {n}"); m.fill(Vec2::new(500., 1000.), 0); assert!(m.bounds().is_none()); m.cells.fill(0); assert!(m.write().is_err());
    }
}
