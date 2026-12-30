//! The flight over the track before a race, as moments on a timeline.
//!
//! The game knows no timeline: it has a chain of cameras, each with a route it moves along, a point it looks from and
//! to, and how long it lasts. [`seen`] plays such a chain as the game does, [`read`] turns one into moments, and
//! [`write`] turns moments into a chain. A camera can only turn evenly, so a smooth flight becomes several cameras,
//! one right after the other; they are marked in a byte the game doesn't use, to come back as one flight.
use egui::{Align2, Color32, Key as K, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec3;
use mkw_formats::kmp::{Kmp, get_f32, get_u16, get_vec, set_f32, set_u16, set_vec};

use crate::course::{Course, Pick};
use crate::theme::{icon as ic, *};
use crate::view::fade;
use crate::App;

/// Pictures a second. Every time here is counted in them.
pub const RATE: f32 = 60.;
/// In byte 2 of a camera: it goes on with the flight of the one before.
const MORE: u8 = 0x4D;
/// In the same place: the first camera of a flight made here.
const FIRST: u8 = 0x4B;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Eye { pub at: Vec3, pub look: Vec3, /** Up and down, in degrees. */ pub fov: f32 }
/// Where the camera is at a moment, and whether it jumps there or flies.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Moment { pub t: u32, pub eye: Eye, pub cut: bool }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Intro { pub moments: Vec<Moment>, /** How long the last picture stays after the last moment. */ pub rest: u32, /** Straight lines at an even speed instead of curves. */ pub straight: bool }
/// The cameras of the opening flight, in order.
pub fn chain(k: &Kmp) -> Vec<usize> { let rows = k.rows(b"CAME"); let first = k.sections.iter().find(|s| &s.tag == b"CAME").map_or(255, |s| (s.extra >> 8) as usize); let mut l = vec![]; let mut i = first; while i < rows.len() && !l.contains(&i) { l.push(i); i = rows[i][1] as usize; } l }
fn points(r: &[u8]) -> Vec<(Vec3, f32)> { (0..r.len().saturating_sub(4) / 16).map(|j| (get_vec(r, 4 + j * 16).into(), get_u16(r, 16 + j * 16) as f32)).collect() }
/// The curve the game draws through a smooth route.
fn curve(p: &[(Vec3, f32)], i: usize, t: f32) -> Vec3 {
    let g = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize].0; let i = i as isize; let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2)); let (h1, h2) = (b + (c - a) / 6., c - (d - b) / 6.); let u = 1. - t;
    b * u * u * u + h1 * 3. * u * u * t + h2 * 3. * u * t * t + c * t * t * t
}
/// Where something is after so many pictures on a route that begins at its first point.
fn along(r: &[u8], t: f32) -> Option<Vec3> {
    let p = points(r); if p.len() < 2 { return p.first().map(|x| x.0); } let smooth = r[2] == 1 && p.len() > 2; let mut left = t;
    // each stretch is driven at the speed of the point it begins at
    for i in 0..p.len() - 1 { let long = if smooth { (0..16).map(|k| curve(&p, i, k as f32 / 16.).distance(curve(&p, i, (k + 1) as f32 / 16.))).sum() } else { p[i].0.distance(p[i + 1].0) }; if p[i].1 <= 0. { return Some(p[i].0); } let takes = long / p[i].1; if left <= takes && takes > 0. { let f = left / takes; return Some(if smooth { curve(&p, i, f) } else { p[i].0.lerp(p[i + 1].0, f) }); } left -= takes; }
    let (n, v) = (p.len() - 1, p[p.len() - 1].1); if v <= 0. { return Some(p[n].0); } let to = if r[3] == 1 { p[n - 1].0 } else { p[0].0 }; let long = p[n].0.distance(to).max(1.); Some(p[n].0.lerp(to, (left * v / long).min(1.)))
}
/// What one camera shows so many pictures after it was switched on.
fn eye(k: &Kmp, c: &[u8], t: f32) -> Eye {
    let to = |a: f32, b: f32, by: f32| a + (b - a).clamp(-by, by); let (from, end) = (Vec3::from(get_vec(c, 44)), Vec3::from(get_vec(c, 56))); let far = from.distance(end); let look = if far > 0. { from.lerp(end, (t * get_u16(c, 8) as f32 / 100. / far).min(1.)) } else { from };
    let at = if matches!(c[0], 2 | 5 | 6) { k.rows(b"POTI").get(c[3] as usize).and_then(|r| along(r, t)) } else { None }; Eye { at: at.unwrap_or(get_vec(c, 12).into()), look, fov: to(get_f32(c, 36), get_f32(c, 40), t * get_u16(c, 6) as f32 / 100.) }
}
/// How long the whole flight takes.
pub fn length(k: &Kmp) -> f32 { chain(k).iter().map(|i| get_f32(&k.rows(b"CAME")[*i], 68).max(1.)).sum() }
/// What the game shows at a time of the flight, and by which camera.
pub fn seen(k: &Kmp, t: f32) -> Option<(Eye, usize)> { let l = chain(k); let mut left = t.max(0.); for (n, i) in l.iter().enumerate() { let c = &k.rows(b"CAME")[*i]; let long = get_f32(c, 68).max(1.); if left < long || n + 1 == l.len() { return Some((eye(k, c, left.min(long)), *i)); } left -= long; } None }
impl Intro {
    pub fn length(&self) -> u32 { self.moments.last().map_or(0, |m| m.t + self.rest) }
    /// The first and last moment of the flight that a moment belongs to.
    fn flight(&self, i: usize) -> (usize, usize) { let m = &self.moments; let a = (0..=i).rev().find(|j| *j == 0 || m[*j].cut).unwrap_or(0); let b = (i + 1..m.len()).find(|j| m[*j].cut).unwrap_or(m.len()) - 1; (a, b) }
    pub fn at(&self, t: f32) -> Option<Eye> {
        let m = &self.moments; let i = m.iter().rposition(|m| m.t as f32 <= t).unwrap_or(0); let a = m.get(i)?; if i + 1 >= m.len() || m[i + 1].cut || t <= a.t as f32 { return Some(a.eye); } let b = &m[i + 1]; let long = (b.t - a.t).max(1) as f32; let f = (t - a.t as f32) / long;
        if self.straight { return Some(Eye { at: a.eye.at.lerp(b.eye.at, f), look: a.eye.look.lerp(b.eye.look, f), fov: a.eye.fov + (b.eye.fov - a.eye.fov) * f }); }
        // the speed at a moment is what it takes to get from the one before to the one after
        let (lo, hi) = self.flight(i); let speed = |j: usize, g: &dyn Fn(&Eye) -> Vec3| { let (p, n) = (j.max(lo + 1) - 1, (j + 1).min(hi)); if p == n { Vec3::ZERO } else { (g(&m[n].eye) - g(&m[p].eye)) / (m[n].t - m[p].t).max(1) as f32 } };
        let go = |g: &dyn Fn(&Eye) -> Vec3| { let (p, q, u, v) = (g(&a.eye), g(&b.eye), speed(i, g) * long, speed(i + 1, g) * long); let (f2, f3) = (f * f, f * f * f); p * (2. * f3 - 3. * f2 + 1.) + u * (f3 - 2. * f2 + f) + q * (3. * f2 - 2. * f3) + v * (f3 - f2) };
        Some(Eye { at: go(&|e| e.at), look: go(&|e| e.look), fov: go(&|e| Vec3::splat(e.fov)).x.clamp(5., 140.) })
    }
    /// Puts a moment in, or changes the one that is there. Returns its number.
    pub fn put(&mut self, t: u32, eye: Eye) -> usize { let end = self.length(); let n = match self.moments.binary_search_by_key(&t, |m| m.t) { Ok(i) => { self.moments[i].eye = eye; i } Err(i) => { self.moments.insert(i, Moment { t, eye, cut: false }); i } }; self.moments[0].cut = true; self.rest = end.saturating_sub(self.moments.last().unwrap().t); n }
    pub fn remove(&mut self, i: usize) { let end = self.length(); let was = self.moments.remove(i); if was.cut && let Some(n) = self.moments.get_mut(i) { n.cut = true; } if let Some(l) = self.moments.last() { self.rest = end.saturating_sub(l.t); } }
    /// Moves a moment in time, between its neighbours.
    pub fn retime(&mut self, i: usize, t: u32) { let end = self.length(); let lo = if i == 0 { 0 } else { self.moments[i - 1].t + 2 }; let hi = self.moments.get(i + 1).map_or(u32::MAX, |m| m.t.saturating_sub(2)); if i > 0 && lo <= hi { self.moments[i].t = t.clamp(lo, hi); if i + 1 == self.moments.len() { self.rest = end.saturating_sub(self.moments[i].t); } } }
    pub fn scale(&mut self, to: u32) { let was = self.length().max(1) as f32; let k = to.max(10) as f32 / was; for m in &mut self.moments { m.t = (m.t as f32 * k).round() as u32; } for i in 1..self.moments.len() { if self.moments[i].t < self.moments[i - 1].t + 2 { self.moments[i].t = self.moments[i - 1].t + 2; } } self.rest = (self.rest as f32 * k).round() as u32; }
}
/// A chain of cameras as moments.
pub fn read(k: &Kmp) -> Intro {
    let mut o = Intro::default(); let rows = k.rows(b"CAME"); let mut t = 0f32; let l = chain(k); o.straight = l.iter().all(|i| !matches!(rows[*i][2], MORE | FIRST));
    for (n, i) in l.iter().enumerate() {
        let c = &rows[*i]; let long = get_f32(c, 68).max(1.); let mut add = |t: f32, eye: Eye, cut: bool| { let t = t.round() as u32; if o.moments.last().is_none_or(|m| m.t < t) { o.moments.push(Moment { t, eye, cut }); } else if cut && let Some(m) = o.moments.last_mut() { *m = Moment { t: m.t, eye, cut }; } };
        if c[2] != MORE { add(t, eye(k, c, 0.), true); } let more = l.get(n + 1).is_some_and(|j| rows[*j][2] == MORE); let mine = matches!(c[2], MORE | FIRST);
        // corners of a route, where the way or the speed changes
        if !mine && matches!(c[0], 2 | 5 | 6) && let Some(r) = k.rows(b"POTI").get(c[3] as usize) { let p = points(r); let mut at = 0.; for w in p.windows(2) { if w[0].1 <= 0. { break; } at += w[0].0.distance(w[1].0) / w[0].1; if at < long - 4. { add(t + at, eye(k, c, at), false); } } }
        // the picture that comes last: one before the next camera's first
        if c[2] & 0x7F != 0 && mine && c[10] == 1 || !mine && l.get(n + 1).is_some() { add(t + long - 1., eye(k, c, long - 1.), false); } else if !more { add(t + long, eye(k, c, long), false); }
        if mine && more && c[10] == 2 { add(t + long, eye(k, c, long), false); } t += long;
    }
    // what stands still at the end is rest
    if let [.., a, b] = &o.moments[..] && !b.cut && a.eye == b.eye { o.rest = b.t - a.t; o.moments.pop(); } o
}
/// Writes the moments as cameras. Opening cameras that were there go, with the routes only they used.
pub fn write(c: &mut Course, o: &Intro) -> Result<(), String> {
    if o.moments.is_empty() { return Err("There are no moments to fly through.".into()); }
    let mut old = chain(&c.doc.kmp); old.sort(); let mut ways: Vec<usize> = old.iter().map(|i| c.doc.kmp.rows(b"CAME")[*i][3] as usize).collect(); for i in old.iter().rev() { c.remove(&[Pick { tag: *b"CAME", row: *i, pt: 0 }]); }
    ways.sort(); ways.dedup(); for w in ways.into_iter().rev() { if w >= c.doc.kmp.rows(b"POTI").len() { continue; } let k = &c.doc.kmp; let used = k.rows(b"GOBJ").iter().any(|r| get_u16(r, 40) as usize == w) || k.rows(b"CAME").iter().any(|r| r[3] as usize == w) || k.rows(b"AREA").iter().any(|r| r.get(44) == Some(&(w as u8))); if !used { c.doc.kmp.rows_mut(b"POTI").remove(w); c.renumber(*b"POTI", w, -1); } }
    // ---- where the evenly turning pieces meet
    let end = o.length().max(30); let mut cuts: Vec<(u32, u32, bool)> = vec![]; let m = &o.moments;
    for (i, a) in m.iter().enumerate() {
        let to = m.get(i + 1).map_or(end, |n| n.t); let still = i + 1 == m.len() || m[i + 1].cut; if to <= a.t { continue; }
        if still { cuts.push((a.t, to, a.cut)); continue; } if o.straight { cuts.push((a.t, to, a.cut)); continue; }
        // halves are halved again until the turning is as good as even
        let mut l = vec![(a.t, to)]; loop { let mut worst = (0.0f32, 0); for (n, (x, y)) in l.iter().enumerate() { if y - x < 16 { continue; } let (p, q) = (o.at(*x as f32).unwrap(), o.at(*y as f32).unwrap()); let e = (1..4).map(|j| { let f = j as f32 / 4.; let t = *x as f32 + (y - x) as f32 * f; let e = o.at(t).unwrap(); let far = e.at.distance(e.look).max(500.); (e.look.distance(p.look.lerp(q.look, f)) / far * 57.).max((e.fov - (p.fov + (q.fov - p.fov) * f)).abs()) }).fold(0f32, f32::max); if e > worst.0 { worst = (e, n); } } if worst.0 < 0.35 || l.len() >= 12 { break; } let (x, y) = l[worst.1]; let mid = (x + y) / 2; l[worst.1] = (x, mid); l.insert(worst.1 + 1, (mid, y)); }
        cuts.extend(l.into_iter().enumerate().map(|(n, (x, y))| (x, y, a.cut && n == 0)));
    }
    let (n0, w0) = (c.doc.kmp.rows(b"CAME").len(), c.doc.kmp.rows(b"POTI").len()); if n0 + cuts.len() > 100 || w0 + cuts.len() > 120 { return Err(format!("This flight needs {} cameras, more than the track has room for. Use fewer moments, or straight lines.", cuts.len())); }
    let speed = |v: f32| (v * 100.).round().clamp(0., 65535.) as u16; let last = cuts.len() - 1;
    for (n, (x, y, cut)) in cuts.iter().enumerate() {
        let inside = |t: f32| if t >= *y as f32 { let i = m.iter().position(|k| k.t == *y && k.cut); if i.is_some() { o.at(*y as f32 - 0.01).unwrap() } else { o.at(*y as f32).unwrap() } } else { o.at(t).unwrap() }; let (a, b, long) = (inside(*x as f32), inside(*y as f32), (y - x) as f32);
        let mut r = vec![0u8; 0x48]; r[0] = 5; r[1] = if n == last { 255 } else { (n0 + n + 1) as u8 }; r[2] = if o.straight { 0 } else if *cut { FIRST } else { MORE }; r[3] = (w0 + n) as u8; if !o.straight && m.iter().any(|k| k.t == *y && !k.cut) { r[10] = 2; }
        // the flight itself: a point every few pictures, each with a whole number of units a picture
        let steps = if o.straight || a.at.distance(b.at) < 1. { 1 } else { (long / 12.).ceil().clamp(1., 24.) as usize }; let mut p: Vec<(Vec3, u16)> = vec![]; let mut from = a.at; let mut spare = 0f32;
        for s in 0..steps { let t1 = *x as f32 + long * (s + 1) as f32 / steps as f32; let to = inside(t1); let time = long / steps as f32 + spare; let far = from.distance(to.at); let v = far / time.max(0.5); let lo = v.floor(); if far < 1. || time <= 0. { continue; }
            // v units a picture is met by going slower first and one faster then
            if lo >= 1. && v - lo > 0.02 { let slow = ((lo + 1.) * time - far).clamp(0., time); let mid = from.lerp(to.at, (lo * slow / far).clamp(0., 1.)); p.push((from, lo as u16)); if slow > 0.05 && time - slow > 0.05 { p.push((mid, lo as u16 + 1)); } else if slow <= 0.05 { p.last_mut().unwrap().1 += 1; } spare = 0.; } else { let v = v.round().max(1.); p.push((from, v as u16)); spare = time - far / v; } from = to.at; }
        p.push((from, 0)); if p.len() < 2 { p = vec![(a.at, 0), (a.at + Vec3::Y * 0.1, 0)]; }
        let mut way = vec![0u8; 4 + 16 * p.len()]; set_u16(&mut way, 0, p.len() as u16); way[3] = 1; for (j, (q, v)) in p.iter().enumerate() { set_vec(&mut way, 4 + 16 * j, (*q).into()); set_u16(&mut way, 16 + 16 * j, *v); }
        set_u16(&mut r, 4, p[0].1); set_u16(&mut r, 6, speed((b.fov - a.fov).abs() / long)); set_u16(&mut r, 8, speed(a.look.distance(b.look) / long)); set_vec(&mut r, 12, a.at.into()); set_f32(&mut r, 36, a.fov); set_f32(&mut r, 40, b.fov); set_vec(&mut r, 44, a.look.into()); set_vec(&mut r, 56, b.look.into()); set_f32(&mut r, 68, long);
        c.doc.kmp.rows_mut(b"CAME").push(r); c.doc.kmp.rows_mut(b"POTI").push(way);
    }
    if let Some(s) = c.doc.kmp.sections.iter_mut().find(|s| &s.tag == b"CAME") { s.extra = s.extra & 0xFF | (n0 as u16) << 8; } Ok(())
}
/// What the game would play differently from what one might expect.
pub fn faults(k: &Kmp) -> Vec<String> {
    let rows = k.rows(b"CAME"); let l = chain(k); let mut o = vec![]; if l.is_empty() { o.push("There is no opening flight: the game shows an empty picture before the race.".into()); } let long = length(k); if !l.is_empty() && !(120. ..=1500.).contains(&long) { o.push(format!("The flight takes {:.1} seconds. The game's own take 11 to 13.", long / RATE)); }
    for (n, i) in l.iter().enumerate() { let c = &rows[*i]; let say = |t: String| format!("Shot {}: {t}", n + 1); if !matches!(c[0], 4 | 5) { o.push(say("this kind of camera follows a kart and isn't for the opening".into())); } if get_u16(c, 8) as f32 / 100. * get_f32(c, 68) < Vec3::from(get_vec(c, 44)).distance(get_vec(c, 56).into()) * 0.5 && c[2] == 0 && get_u16(c, 8) > 0 { o.push(say("it ends before it has turned all the way".into())); } if c[0] == 5 && let Some(r) = k.rows(b"POTI").get(c[3] as usize) { let p = points(r); if r[2] == 1 && p.len() < 3 { o.push(say("a smooth route needs three points or more".into())); } } }
    o
}
#[derive(Default)]
pub struct Timeline { of: Option<(usize, usize, String)>, pub intro: Intro, /** The time that is looked at, in pictures. */ pub at: f32, pub playing: bool, pub sel: Option<usize>, /** The 3D view shows what the camera sees. */ pub follow: bool, moving: bool, /** The size of a timeline picture. */ pub cam_at: f32 }
impl App {
    fn read_intro(&mut self) { let Some(c) = &self.course else { return }; let now = (c.undo.len(), c.redo.len(), c.name.clone()); if self.flight.of.as_ref() != Some(&now) { let f = &mut self.flight; if f.of.as_ref().is_none_or(|x| x.2 != now.2) { (f.at, f.sel, f.playing, f.follow) = (0., None, false, false); } f.intro = read(&c.doc.kmp); f.of = Some(now); let n = f.intro.moments.len(); f.sel = f.sel.filter(|i| *i < n); } }
    /// Writes the timeline into the track as one step. Dragging makes one step altogether.
    fn write_intro(&mut self, ctx: &egui::Context, what: &str, begin: bool) -> bool { let c = self.course.as_mut().unwrap(); if begin { c.mark(what); } let was = c.doc.kmp.clone(); let r = write(c, &self.flight.intro); if let Err(e) = r { c.doc.kmp = was; if begin { c.undo.pop(); } self.flight.of = None; self.say(ctx, e); return false; } let c = self.course.as_ref().unwrap(); self.flight.of = Some((c.undo.len(), c.redo.len(), c.name.clone())); self.sel.clear(); true }
    /// What the open 3D view shows, as a moment.
    pub fn view_eye(&self) -> Eye { let e = if self.panes[self.active].proj == crate::view::Proj::Persp { self.active } else { self.panes.iter().position(|v| v.proj == crate::view::Proj::Persp).unwrap_or(0) }; let v = &self.panes[e]; let far = self.below(v.pos + v.forward() * 2000.).map_or(4000., |g| g.distance(v.pos)).clamp(1500., 12000.); Eye { at: v.pos, look: v.pos + v.forward() * far, fov: if v.fov == crate::view::FOV { 50. } else { v.fov.to_degrees() } } }
    fn fly_to(&mut self, e: Eye) { let k = self.eye_pane(); let v = &mut self.panes[k]; v.look(e.at, e.look); v.fov = e.fov.to_radians(); }
    pub fn keep_moment(&mut self, ctx: &egui::Context) { self.read_intro(); let e = self.view_eye(); let e = if self.flight.follow { e } else { Eye { fov: self.flight.intro.at(self.flight.at).map_or(50., |x| x.fov), ..e } }; let had = self.flight.intro.moments.iter().any(|m| m.t == self.flight.at.round() as u32); let n = self.flight.intro.put(self.flight.at.round() as u32, e); if self.write_intro(ctx, if had { "change a moment of the opening" } else { "add a moment to the opening" }, true) { self.flight.sel = Some(n); } }
    pub fn drop_moment(&mut self, ctx: &egui::Context) -> bool { let Some(i) = self.flight.sel.filter(|i| *i < self.flight.intro.moments.len()) else { return false }; if self.flight.intro.moments.len() < 2 { self.say(ctx, "The last moment stays"); return true; } self.flight.intro.remove(i); self.flight.sel = None; self.write_intro(ctx, "delete a moment of the opening", true); true }
    fn see_flight(&mut self) { if !self.flight.follow { return; } if let Some((e, _)) = self.course.as_ref().and_then(|c| seen(&c.doc.kmp, self.flight.at)) { self.fly_to(e); } }
    pub fn stop_following(&mut self) { self.flight.follow = false; self.flight.playing = false; for v in &mut self.panes { v.fov = crate::view::FOV; } }
    pub fn flight_keys(&mut self, ctx: &egui::Context) {
        let key = |k| ctx.input(|i| i.key_pressed(k)); if key(K::K) { self.keep_moment(ctx); } if key(K::Space) { self.play_flight(); } let long = self.flight.intro.length() as f32; let by = if ctx.input(|i| i.modifiers.shift) { 60. } else { 1. };
        for (k, d) in [(K::ArrowLeft, -by), (K::ArrowRight, by)] { if key(k) { self.flight.at = (self.flight.at + d).clamp(0., long); self.flight.follow = true; self.see_flight(); } }
        for (k, on) in [(K::Comma, false), (K::Period, true)] { if key(k) { let m = &self.flight.intro.moments; let t = self.flight.at.round() as u32; if let Some(i) = if on { m.iter().position(|m| m.t > t) } else { m.iter().rposition(|m| m.t < t) } { self.flight.at = m[i].t as f32; self.flight.sel = Some(i); self.flight.follow = true; self.see_flight(); } } }
    }
    pub fn play_flight(&mut self) { let f = &mut self.flight; if f.playing { f.playing = false; return; } if f.at >= f.intro.length() as f32 - 1. { f.at = 0.; } f.playing = true; f.follow = true; let e = self.eye_pane(); self.maxed = Some(e).filter(|_| self.count > 1); }
    /// The timeline under the 3D view.
    pub fn flight_strip(&mut self, ui: &mut Ui) {
        self.read_intro(); let ctx = ui.ctx().clone(); let q = p(); let end = self.flight.intro.length().max(1) as f32;
        if self.flight.playing { let d = ctx.input(|i| i.stable_dt).min(0.1); self.flight.at += d * RATE; if self.flight.at >= end { self.flight.at = end; self.flight.playing = false; } self.see_flight(); ctx.request_repaint(); }
        let mut act = None; #[derive(PartialEq)] enum Do { Play, Keep, Drop, Follow, Straight, Long(u32), New }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Opening flight").font(bold(13.))); if tool(ui, if self.flight.playing { ic::PAUSE } else { ic::PLAY }, self.flight.playing, "Plays what the game shows before the race (Space)").clicked() { act = Some(Do::Play); } ui.label(RichText::new(format!("{:.2} s", self.flight.at / RATE)).font(bold(14.)));
            let had = self.flight.intro.moments.iter().any(|m| m.t == self.flight.at.round() as u32); if ui.button(format!("{}  {}", ic::DIAMOND, if had { "Update moment" } else { "Add moment" })).on_hover_text("The camera will be exactly where the 3D view is now, at this time (K)").clicked() { act = Some(Do::Keep); }
            if ui.add_enabled(self.flight.sel.is_some(), egui::Button::new(ic::TRASH)).on_hover_text("Delete the chosen moment (Del)").clicked() { act = Some(Do::Drop); } if tool(ui, ic::VIDEO_CAMERA, self.flight.follow, "The 3D view shows what the camera sees").clicked() { act = Some(Do::Follow); }
            if tool(ui, ic::LINE_SEGMENTS, self.flight.intro.straight, "Straight lines at an even speed instead of smooth curves").clicked() { act = Some(Do::Straight); }
            let mut s = end / RATE; ui.label(dim("Length")); let r = ui.add(egui::DragValue::new(&mut s).range(1.0..=25.0).speed(0.05).max_decimals(2).suffix(" s")); if r.changed() { act = Some(Do::Long((s * RATE).round() as u32)); } if r.drag_started() || r.gained_focus() { self.flight.moving = false; }
            if self.course.as_ref().is_some_and(|c| c.lap.len() > 20) && ui.button("Make one").on_hover_text("A flight of three shots along this track's lap, to start from").clicked() { act = Some(Do::New); } let n = chain(&self.course.as_ref().unwrap().doc.kmp).len(); ui.label(dim(format!("{n} cameras in the game")));
        });
        let r = ui.available_rect_before_wrap(); let resp = ui.interact(r, ui.scope_id().with("flight"), Sense::click_and_drag()); let pt = ui.painter_at(r); pt.rect_filled(r, 8., q.back); let x = |t: f32| r.left() + 14. + (r.width() - 28.) * t / end; let time = |px: f32| ((px - r.left() - 14.) / (r.width() - 28.) * end).clamp(0., end); let mid = r.center().y + 4.;
        for s in 0..=(end / RATE) as u32 { let a = x(s as f32 * RATE); pt.line_segment([pos2(a, r.top()), pos2(a, r.top() + 7.)], Stroke::new(1., q.dim)); pt.text(pos2(a + 3., r.top()), Align2::LEFT_TOP, format!("{s}"), body(11.), q.dim); }
        let m = self.flight.intro.moments.clone(); for (i, a) in m.iter().enumerate() { let to = m.get(i + 1).map_or(end, |b| b.t as f32); let still = m.get(i + 1).is_none_or(|b| b.cut); pt.rect_filled(Rect::from_min_max(pos2(x(a.t as f32) + if a.cut { 2. } else { 0. }, mid - 7.), pos2(x(to) - if still { 2. } else { 0. }, mid + 7.)), if a.cut { 5. } else { 0. }, fade(q.accent, if still && i + 1 < m.len() || still && to - a.t as f32 > 0. { 0.14 } else { 0.36 })); }
        let spot = |i: usize| pos2(x(m[i].t as f32), mid); let near = |p: egui::Pos2| (0..m.len()).filter(|i| spot(*i).distance(p) < 13.).min_by(|a, b| spot(*a).distance(p).total_cmp(&spot(*b).distance(p)));
        for (i, a) in m.iter().enumerate() { let (c, s) = (spot(i), if self.flight.sel == Some(i) { 10. } else { 7.5 }); let col = if self.flight.sel == Some(i) { q.text } else { q.accent }; if a.cut { pt.rect_filled(Rect::from_center_size(c, vec2(s * 1.5, s * 1.5)), 3., col); } else { pt.add(egui::Shape::convex_polygon(vec![c - vec2(0., s), c + vec2(s, 0.), c + vec2(0., s), c - vec2(s, 0.)], col, Stroke::NONE)); } }
        let h = x(self.flight.at); pt.line_segment([pos2(h, r.top()), pos2(h, r.bottom())], Stroke::new(2., q.text));
        if let Some(p) = resp.hover_pos() && let Some(i) = near(p) { resp.clone().on_hover_text(format!("{:.2} s, {}. Drag to change its time", m[i].t as f32 / RATE, if m[i].cut { "the camera jumps here" } else { "the camera flies here" })); }
        if let Some(p) = resp.interact_pointer_pos() {
            if resp.drag_started() || resp.clicked() { let at = ctx.input(|i| i.pointer.press_origin()).unwrap_or(p); let n = near(at); if n.is_some() || resp.clicked() { self.flight.sel = n; } self.flight.moving = n.is_some_and(|n| n > 0) && resp.drag_started(); if self.flight.moving { self.course.as_mut().unwrap().mark("move a moment of the opening"); } }
            if self.flight.moving && let Some(i) = self.flight.sel { self.flight.intro.retime(i, time(p.x).round() as u32); self.flight.at = self.flight.intro.moments[i].t as f32; } else { self.flight.at = self.flight.sel.filter(|_| resp.clicked()).map_or(time(p.x), |i| m[i].t as f32); self.flight.playing = false; self.flight.follow = true; } self.see_flight();
        }
        if resp.drag_stopped() && std::mem::take(&mut self.flight.moving) { self.write_intro(&ctx, "", false); }
        match act { None => {} Some(Do::Play) => self.play_flight(), Some(Do::Keep) => self.keep_moment(&ctx), Some(Do::Drop) => { self.drop_moment(&ctx); } Some(Do::Follow) => { if self.flight.follow { self.stop_following(); } else { self.flight.follow = true; self.see_flight(); } } Some(Do::Straight) => { self.flight.intro.straight = !self.flight.intro.straight; self.write_intro(&ctx, "change how the opening flies", true); } Some(Do::Long(t)) => { self.flight.intro.scale(t); let begin = !std::mem::replace(&mut self.flight.moving, true); self.write_intro(&ctx, "change the length of the opening", begin); self.flight.moving = ctx.input(|i| i.pointer.any_down()); } Some(Do::New) => { self.flight.intro = made(&self.course.as_ref().unwrap().lap); self.flight.sel = None; self.flight.at = 0.; self.write_intro(&ctx, "make an opening flight", true); } }
    }
    /// The chosen moment's numbers, at the right.
    pub fn moment_facts(&mut self, ui: &mut Ui) {
        self.read_intro(); let ctx = ui.ctx().clone(); title(ui, "Opening flight"); for f in faults(&self.course.as_ref().unwrap().doc.kmp) { ui.label(RichText::new(format!("{}  {f}", ic::INFO)).color(p().dim)); }
        let Some(i) = self.flight.sel.filter(|i| *i < self.flight.intro.moments.len()) else { note(ui, "What the game shows before a race. Move the line in the timeline below, bring the 3D view to where the camera should be, and press K. The camera flies from one moment to the next."); for (k, t) in [("K", "Keep the view as a moment"), ("Space", "Play"), (", .", "Moment before, after"), ("Arrows", "One picture on, with Shift one second")] { ui.horizontal(|ui| { key(ui, k); ui.label(dim(t)); }); } return };
        let was = self.flight.intro.moments[i]; let mut m = was; head(ui, &format!("Moment {}", i + 1)); let mut s = m.t as f32 / RATE; if i > 0 { row(ui, "Time", |ui| { ui.add(egui::DragValue::new(&mut s).speed(0.02).max_decimals(2).suffix(" s")); }); switch(ui, "Jump here instead of flying", &mut m.cut); } let mut z = m.eye.fov; slide(ui, "Zoom", &mut z, 10.0..=100.0, "°"); m.eye.fov = z;
        for (n, v) in [("Camera", &mut m.eye.at), ("Looks at", &mut m.eye.look)] { ui.label(dim(n)); ui.columns(3, |c| for (k, x) in [&mut v.x, &mut v.y, &mut v.z].into_iter().enumerate() { c[k].add(egui::DragValue::new(x).speed(10.).max_decimals(0).prefix(["X  ", "Y  ", "Z  "][k])); }); }
        if wide(ui, &format!("{}  Take the 3D view   K", ic::VIDEO_CAMERA)).clicked() { self.flight.at = was.t as f32; return self.keep_moment(&ctx); } if wide(ui, &format!("{}  Go there", ic::CROSSHAIR)).clicked() { self.flight.at = was.t as f32; self.flight.follow = true; self.see_flight(); }
        let t = (s * RATE).round() as u32; if t != was.t || m != was { self.flight.intro.moments[i] = Moment { t: was.t, ..m }; self.flight.intro.retime(i, t); let down = ctx.input(|i| i.pointer.any_down()); let begin = !self.flight.moving; self.write_intro(&ctx, "change a moment of the opening", begin); self.flight.moving = down; self.flight.sel = Some(i); self.see_flight(); } else if !ctx.input(|i| i.pointer.any_down()) { self.flight.moving = false; }
    }
    /// The line the opening camera flies, and what it looks at.
    pub fn flight_over(&self, o: &mut crate::view::Over) { if self.flight.follow { return; } let f = &self.flight.intro; let c = p().accent; let end = f.length(); let mut l: Vec<Vec3> = vec![]; let mut t = 0; while t <= end { if let Some(e) = f.at(t as f32) { if f.moments.iter().any(|m| m.cut && m.t > 0 && t >= m.t && t < m.t + 6) { o.path(&l, 3., c); l.clear(); } l.push(e.at); } t += 6; } o.path(&l, 3., c); for (i, m) in f.moments.iter().enumerate() { let s = if self.flight.sel == Some(i) { 160. } else { 90. }; o.cube(glam::Mat4::from_translation(m.eye.at) * glam::Mat4::from_scale(Vec3::splat(s)), 2., c); o.line(m.eye.at, m.eye.look, 1., fade(c, 0.4)); } if let Some(e) = f.at(self.flight.at) { let w = Color32::WHITE; o.line(e.at, e.look, 2., w); let d = (e.look - e.at).normalize_or(Vec3::Z); let (r, u) = (d.cross(Vec3::Y).normalize_or(Vec3::X), Vec3::Y); let k = (e.fov.to_radians() / 2.).tan() * 900.; let p = [(-1.78, 1.), (1.78, 1.), (1.78, -1.), (-1.78, -1.)].map(|(x, y)| e.at + d * 900. + r * k * x + u * k * y); for i in 0..4 { o.line(p[i], p[(i + 1) % 4], 2., w); o.line(e.at, p[i], 1.5, w); } } }
}
/// Three shots along the lap: from above, along the side, and down onto the start.
pub fn made(l: &[Vec3]) -> Intro {
    let n = l.len(); let p = |i: usize| l[i % n]; let dir = |i: usize| (p(i + 2) - p(i)).with_y(0.).normalize_or(Vec3::Z); let side = |i: usize| dir(i).cross(Vec3::Y); let m = |t: u32, at: Vec3, look: Vec3, fov: f32, cut: bool| Moment { t, eye: Eye { at, look, fov }, cut }; let (a, b) = (n / 3, n * 2 / 3); let up = Vec3::Y;
    let mut v = vec![]; for (s, i, w) in [(0u32, a, 1.), (240, b, -1.)] { for (k, t) in [(0usize, 0u32), (6, 115), (12, 230)] { let j = i + k; v.push(m(s + t, p(j) - dir(j) * 2600. + side(j) * 2200. * w + up * (3000. - k as f32 * 80.), p(j + 6) + up * 100., 55. - k as f32 * 0.6, t == 0)); } } v.push(m(480, p(8) + up * 2200. + side(8) * 900., p(0) + up * 200., 55., true)); v.push(m(600, p(4) + up * 1100. + side(4) * 500., p(0) + up * 150., 50., false)); v.push(m(720, p(1) + dir(0) * 1300. + up * 420., p(0) + up * 180. - dir(0) * 300., 46., false)); Intro { moments: v, rest: 0, straight: false }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Option<Course> { Course::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game/files/Race/Course/castle_course.szs"))).ok() }
    #[test]
    fn a_flight_comes_back_and_flies_as_drawn() {
        let Some(mut c) = track() else { return }; let had = (c.doc.kmp.rows(b"CAME").len(), c.doc.kmp.rows(b"POTI").len()); let o = made(&c.lap); write(&mut c, &o).unwrap(); let l = chain(&c.doc.kmp); assert!(l.len() > 5 && l.len() < 60, "{}", l.len()); assert_eq!(length(&c.doc.kmp), o.length() as f32);
        let mut worst = (0f32, 0f32); for t in 0..o.length() { let (a, b) = (o.at(t as f32).unwrap(), seen(&c.doc.kmp, t as f32).unwrap().0); worst = (worst.0.max(a.at.distance(b.at)), worst.1.max((a.look - a.at).angle_between(b.look - b.at).to_degrees())); } assert!(worst.0 < 40. && worst.1 < 1.5, "{worst:?}");
        let r = read(&c.doc.kmp); assert!(!r.straight); assert_eq!(r.moments.iter().map(|m| (m.t, m.cut)).collect::<Vec<_>>(), o.moments.iter().map(|m| (m.t, m.cut)).collect::<Vec<_>>()); for (a, b) in r.moments.iter().zip(&o.moments) { assert!(a.eye.at.distance(b.eye.at) < 3. && a.eye.look.distance(b.eye.look) < 40., "{a:?} {b:?}"); }
        write(&mut c, &r).unwrap(); let again = read(&c.doc.kmp); assert_eq!(again.moments.len(), r.moments.len()); assert!(c.doc.kmp.rows(b"CAME").len() < had.0 + 60 && c.doc.kmp.rows(b"POTI").len() < had.1 + 60, "old cameras and routes went"); Kmp::parse(&c.doc.kmp.write()).unwrap();
    }
    #[test]
    fn the_games_own_openings_can_be_read() { let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game/files/Race/Course"); let mut n = 0; for f in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "szs")).take(12) { let Ok(c) = Course::open(&f.path()) else { continue }; let r = read(&c.doc.kmp); if r.moments.is_empty() { continue; } n += 1; assert!(r.moments.windows(2).all(|w| w[0].t < w[1].t)); assert!(seen(&c.doc.kmp, 100.).is_some()); } eprintln!("{n} openings"); }
}
