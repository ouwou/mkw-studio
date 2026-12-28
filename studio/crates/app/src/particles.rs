//! Particle effects: a live preview, curves over a particle's life, settings and pictures.
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Align2, Color32, ColorImage, Mesh, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};
use glam::{EulerRot, Mat3, Quat, Vec3, vec3};
use mkw_formats::{archive::Archive, breff::*, kmp::{Field, get_f32, get_u16, get_vec}};
use mkw_models::tex;

use crate::panels::control;
use crate::theme::{icon as ic, *};
use crate::App;

const MOST: usize = 2500;
/// What a preview needs of a picture: its bright part, its dark part, and the picture itself.
#[derive(Clone)]
struct Pic { parts: [TextureHandle; 2], plain: TextureHandle, w: usize, h: usize }
/// The open particle file.
#[derive(Default)]
pub struct Stage {
    pub file: String,
    raw: Vec<u8>, raw_pics: Vec<u8>,
    pub fx: Option<Effects>,
    pics: HashMap<String, Pic>, order: Vec<String>,
    pub at: usize,
    curve: (usize, usize), point: usize,
    sim: Sim,
    hue: f32,
    turn: (f32, f32), zoom: f32, big: f32, clock: f64, paused: bool,
}

/// A few well-mixed numbers are all the chance this needs.
struct Dice(u32);
impl Default for Dice { fn default() -> Self { Self(0x2545_F491) } }
impl Dice {
    fn roll(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16_777_216. }
    fn both(&mut self) -> f32 { self.roll() * 2. - 1. }
    fn way(&mut self) -> Vec3 { let (y, a) = (self.both(), self.roll() * std::f32::consts::TAU); let r = (1. - y * y).sqrt(); vec3(r * a.cos(), y, r * a.sin()) }
}
struct Source { e: usize, age: f32, owed: f32, at: Vec3 }
struct Bit { e: usize, age: f32, life: f32, at: Vec3, way: Vec3, luck: f32, spin: Vec3, line: u32 }
#[derive(Default)]
struct Sim { dice: Dice, sources: Vec<Source>, bits: Vec<Bit>, serial: u32 }

fn turned(r: Vec3) -> Mat3 { Mat3::from_euler(EulerRot::ZYX, r.z, r.y, r.x) }
fn first(e: &Effect, group: usize, kind: u8, target: u8) -> Option<&Track> { e.tracks[group].list.iter().find(|t| t.kind() == kind && t.target() == target) }

impl Sim {
    fn start(&mut self, e: usize) { self.sources = vec![Source { e, age: 0., owed: 0., at: Vec3::ZERO }]; self.bits.clear(); }
    /// One frame of the game, a sixtieth of a second.
    fn step(&mut self, fx: &Effects) {
        let mut born = vec![];
        let Self { dice, sources, bits, serial } = self;
        sources.retain_mut(|s| {
            let Some(e) = fx.list.get(s.e) else { return false };
            let h = &e.head;
            let (life, wait, gap) = (get_u16(h, 8), get_u16(h, 20) as f32, get_u16(h, 24).max(1) as f32);
            let t = s.age - wait;
            s.age += 1.;
            if life != 65535 && t >= life as f32 { return false; }
            if t < 0. || t % gap != 0. { return true; }
            let rate = first(e, 1, 11, 8).and_then(|r| r.at(r.time(t, life as f32), 0.5).first().copied()).unwrap_or(get_f32(h, 16));
            s.owed += (rate * (1. + dice.both() * h[15].min(100) as f32 / 100.)).max(0.);
            let n = s.owed as usize;
            s.owed -= n as f32;
            for _ in 0..n.min(200) { if bits.len() >= MOST { break; } bits.push(appear(e, s.e, s.at, dice, *serial)); }
            true
        });
        bits.retain_mut(|b| {
            let Some(e) = fx.list.get(b.e) else { return false };
            for (z, n) in e.starts() { if z == b.age && let Some(k) = fx.get(&n) && k != b.e { born.push(Source { e: k, age: 0., owed: 0., at: b.at }); } }
            for t in e.tracks[0].list.iter().filter(|t| t.kind() == 7) {
                let Some((o, _)) = t.force() else { continue };
                let r = &t.0[o..];
                // the strength can change over time, the rest can't
                let v = t.at(t.time(b.age, b.life), b.luck);
                let k = if t.parts().is_empty() { get_f32(r, 4) } else { v.first().copied().unwrap_or(0.) };
                match t.target() {
                    0 => b.way += turned(get_vec(r, 8).into()) * Vec3::Y * k,
                    1 => b.way *= k,
                    2 => b.way += (Vec3::from(get_vec(r, 8)) - b.at).normalize_or_zero() * k,
                    6 => b.way = Quat::from_axis_angle(turned(get_vec(r, 8).into()) * Vec3::Y, k) * b.way,
                    7 if b.age % (r[3].max(1) as f32) == 0. => b.way += dice.way() * k,
                    _ => {}
                }
            }
            b.at += b.way;
            b.age += 1.;
            b.age < b.life
        });
        *serial += 1;
        if sources.len() < 300 { sources.append(&mut born); }
    }
}
fn appear(e: &Effect, k: usize, base: Vec3, d: &mut Dice, line: u32) -> Bit {
    let h = &e.head;
    let q: [f32; 6] = std::array::from_fn(|i| get_f32(h, 28 + i * 4));
    let rim = (q[1] / 100.).clamp(0., 1.);
    let steps = get_u16(h, 52) as f32;
    let mut a = d.roll();
    if steps > 1. && h[6] & 2 != 0 { a = (a * steps).floor() / steps; }
    let a = q[2] + (q[3] - q[2]) * a;
    let far = (rim * rim + (1. - rim * rim) * d.roll()).sqrt();
    let round = vec3(a.sin(), 0., a.cos());
    let (at, off) = match h[7] {
        0 => (vec3(q[0], 0., q[4]) * round * far, Vec3::Y),
        1 => (vec3(0., 0., q[0] * d.both()), Vec3::Y),
        5 => { let v = vec3(d.both(), d.both(), d.both()); (v * vec3(q[0], q[1], q[2]), v.normalize_or(Vec3::Y)) }
        7 => (vec3(q[0], 0., q[5]) * round * far + Vec3::Y * q[4] * d.both(), round),
        8 => { let y = d.both(); let v = vec3(a.sin() * (1. - y * y).sqrt(), y, a.cos() * (1. - y * y).sqrt()); (v * vec3(q[0], q[4], q[5]) * far, v) }
        10 => (vec3(q[0], 0., q[0]) * round, round),
        _ => (Vec3::ZERO, Vec3::Y),
    };
    let any = d.way();
    let fan = |d: &mut Dice, v: Vec3, wide: f32| { let side = v.any_orthonormal_vector(); let tip = Quat::from_axis_angle(side, wide * d.roll()); Quat::from_axis_angle(v, d.roll() * std::f32::consts::TAU) * tip * v };
    let out = if h[7] == 9 { any } else { at.normalize_or(any) };
    let one = turned(get_vec(h, 84).into()) * Vec3::Z;
    // the game keeps this direction as two turns: round the up axis, then away from it
    let (round_y, tilt) = (get_f32(h, 84), get_f32(h, 88));
    let one = if one.is_finite() { vec3(tilt.cos() * round_y.sin(), tilt.sin(), tilt.cos() * round_y.cos()) } else { Vec3::Y };
    let mut way = out * get_f32(h, 56) + Vec3::Y * get_f32(h, 60) + any * get_f32(h, 64) * d.roll();
    if get_f32(h, 68) != 0. { way += fan(d, off.normalize_or(Vec3::Y), get_f32(h, 72)) * get_f32(h, 68); }
    if get_f32(h, 76) != 0. { way += fan(d, one, get_f32(h, 80)) * get_f32(h, 76); }
    way *= 1. - h[54].min(100) as f32 / 100. * d.roll();
    let m = turned(get_vec(h, 108).into());
    let size = Vec3::from(get_vec(h, 96));
    let pct = |k: usize| (e.look[0x6D + k] as i8 as f32 / 100.).abs();
    let more = Vec3::from(get_vec(&e.look, 0x70));
    let spin = Vec3::from(get_vec(&e.look, 32)) + vec3(more.x * (1. - pct(0) * d.roll()), more.y * (1. - pct(1) * d.roll()), more.z * (1. - pct(2) * d.roll()));
    let life = get_u16(h, 10).max(1) as f32 * (1. - h[12].min(100) as f32 / 100. * d.roll());
    Bit { e: k, age: 0., life: life.max(1.), at: base + Vec3::from(get_vec(h, 120)) + m * (at * size), way: m * way, luck: d.roll(), spin, line }
}
/// The two colours and how visible it is, now.
fn paint(e: &Effect, b: &Bit) -> ([f32; 3], [f32; 3], f32) {
    let l = &e.look;
    let mut c: [f32; 8] = std::array::from_fn(|i| l[i] as f32);
    for t in e.tracks[0].list.iter().filter(|t| t.kind() == 0 && t.target() < 8) {
        for (i, v) in t.parts().into_iter().zip(t.at(t.time(b.age, b.life), b.luck)) { if let Some(x) = c.get_mut(t.target() as usize + i) { *x = v; } }
    }
    ([c[0], c[1], c[2]], [c[4], c[5], c[6]], c[3])
}
fn number(e: &Effect, b: &Bit, kind: u8, target: u8, base: Vec3) -> Vec3 {
    let mut v = base;
    if let Some(t) = first(e, 0, kind, target) { for (i, x) in t.parts().into_iter().zip(t.at(t.time(b.age, b.life), b.luck)) { if i < 3 { v[i] = x; } } }
    v
}

/// Turns the colours of these sources by an angle.
pub fn recolour(fx: &mut Effects, turn: f32, which: &[usize]) {
    let one = |c: [u8; 3]| { let mut h = egui::epaint::Hsva::from_srgb(c); h.h = (h.h + turn / 360.).rem_euclid(1.); h.to_srgb() };
    for (_, e) in fx.list.iter_mut().enumerate().filter(|(i, _)| which.contains(i)) {
        for k in [0, 4, 8, 12] { let c = one([e.look[k], e.look[k + 1], e.look[k + 2]]); e.look[k..k + 3].copy_from_slice(&c); }
        let look = e.look.clone();
        for t in e.tracks[0].list.iter_mut().filter(|t| t.is_colour() && t.target() % 4 == 0 && !t.random()) {
            full(t, &look);
            let p: Vec<_> = t.points().into_iter().map(|(z, v)| { let c = one([v[0] as u8, v[1] as u8, v[2] as u8]); (z, c.iter().map(|x| *x as f32).collect()) }).collect();
            t.set_points(&p);
        }
    }
}
/// Makes a colour track that sets only green, say, set all three parts.
fn full(t: &mut Track, look: &[u8]) {
    let parts = t.parts();
    if parts == [0, 1, 2] || t.target() % 4 != 0 { return; }
    let k = t.target() as usize;
    let p: Vec<_> = t.points().into_iter().map(|(z, v)| { let mut c = vec![look[k] as f32, look[k + 1] as f32, look[k + 2] as f32]; for (i, x) in parts.iter().zip(v) { if *i < 3 { c[*i] = x; } } (z, c) }).collect();
    t.0[3] = 7;
    t.set_points(&p);
}

/// Smooth hand-drawn dot for sources without a picture of their own.
fn dot() -> tex::Image {
    let mut v = vec![];
    for y in 0..32 { for x in 0..32 { let d = vec2(x as f32 - 15.5, y as f32 - 15.5).length() / 15.5; v.extend([255, 255, 255, ((1. - d).clamp(0., 1.) * 255.) as u8]); } }
    tex::Image { w: 32, h: 32, rgba: v }
}
fn load(ctx: &egui::Context, name: &str, i: &tex::Image) -> Pic {
    let size = [i.w as usize, i.h as usize];
    let px = |f: &dyn Fn(u8, u8, u8, u8) -> Color32| ColorImage::new(size, i.rgba.chunks(4).map(|c| f(c[0], c[1], c[2], c[3])).collect());
    let mul = |a: u8, b: u8| (a as u32 * b as u32 / 255) as u8;
    let opt = TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
    Pic {
        // light and shade are added up when drawn, which gives the game's blend between the two colours
        parts: [ctx.load_texture(format!("{name} light"), px(&|r, g, b, a| Color32::from_rgba_premultiplied(mul(r, a), mul(g, a), mul(b, a), a)), opt), ctx.load_texture(format!("{name} shade"), px(&|r, g, b, a| Color32::from_rgba_premultiplied(mul(255 - r, a), mul(255 - g, a), mul(255 - b, a), 0)), opt)],
        plain: ctx.load_texture(name, px(&|r, g, b, a| Color32::from_rgba_unmultiplied(r, g, b, a)), TextureOptions::LINEAR), w: size[0], h: size[1],
    }
}
pub fn picture(b: &[u8], p: &Picture) -> Result<tex::Image, String> { tex::decode(p.format, p.w, p.h, &b[p.data.clone()], &tex::palette(p.colour_format, &b[p.colours.clone()])) }
/// What the makers' names mean; many are Japanese. The first that fits counts.
const WORDS: [(&str, &str); 96] = [
    ("driftSpark1", "Drift sparks, blue"), ("driftSpark2", "Drift sparks, orange"), ("blueSpark", "Drift sparks, blue"), ("blueChip", "Drift chips, blue"), ("orangeSpark", "Drift sparks, orange"), ("orangeChip", "Drift chips, orange"),
    ("driftSmoke", "Drift smoke"), ("autoDrift", "Automatic drift smoke"), ("miniTurbo", "Mini-turbo"), ("gasSmoke", "Exhaust smoke"), ("wheelSpin", "Wheels spinning"), ("wheelie", "Wheelie"), ("brakeSmk", "Brake smoke"),
    ("startSeikou", "Rocket start"), ("startMiss", "Burnt-out start"), ("start", "Start smoke"), ("slipStream", "Slipstream"), ("jumpSeikou", "Trick"), ("jumpSmokeBike", "Landing smoke, bike"), ("jumpSmoke", "Landing smoke"), ("jumpTail", "Jump trail"), ("hangOn", "Bike leaning"),
    ("koukasen", "Speed lines"), ("crashWater", "Crash into water"), ("crash", "Crash"), ("uchiage", "Thrown up"), ("ac_star", "Hit, stars"), ("ac_fireChp", "Hit, sparks"), ("ac_hitMrk", "Hit, flash"), ("hitA", "Bump"), ("spinWater", "Spin on water"), ("spinHalf", "Half spin"), ("spin", "Spin"),
    ("starB", "Star"), ("star", "Star"), ("kurokoge", "Burnt black"), ("jugem", "Lakitu"), ("itemVan", "Item vanishes"), ("itemBox", "Item box breaks"), ("niseBoxBiri", "Fake item box, electric"), ("niseBox", "Fake item box"), ("kouraBrkR", "Red shell breaks"), ("kouraBrkG", "Green shell breaks"), ("kouraBrk", "Shell breaks"), ("kouraTailB", "Blue shell trail"), ("kouraTailR", "Red shell trail"), ("kouraTailG", "Green shell trail"),
    ("bombHei", "Bob-omb explosion"), ("bombRed", "Explosion, red"), ("bombBlue", "Explosion, blue"), ("haneKoura", "Blue shell explosion"), ("thunderBiri", "Lightning, electrified"), ("thunder", "Lightning"), ("kaminariGumo", "Thunder Cloud"), ("bananaSmk", "Banana smoke"), ("powReduce", "POW Block, dodged"), ("powUp", "POW Block, thrown up"), ("pow", "POW Block"), ("kyodai", "Mega Mushroom"), ("gesso", "Blooper ink"), ("killer", "Bullet Bill"), ("K_bomb_car", "Bob-omb car"),
    ("dirtSmoke", "Off-road dust"), ("dirtSand", "Sand dust"), ("weed", "Grass"), ("deepSnow", "Deep snow"), ("snow", "Snow"), ("stone", "Stones"), ("mud", "Mud"), ("flower", "Petals"), ("water", "Water spray"), ("wave", "Wave"), ("awa", "Bubbles"), ("oil", "Oil"), ("ice", "Ice"),
    ("housi", "Spores"), ("moya", "Mist"), ("kinokoCloud", "Mushroom cloud"), ("baloon", "Balloon pops"), ("wanSmk", "Chain Chomp smoke"), ("wanwan", "Chain Chomp"), ("taimatsu", "Torch"), ("pochaYogan", "Lava splash"), ("PochaWater", "Splash"), ("pochaWater", "Splash"), ("pochaLeaf", "Leaves"), ("pocha", "Splash"), ("dossun", "Thwomp"), ("flamePole", "Fire pillar"), ("koopaBall", "Bowser's fireball"), ("hanabi", "Fireworks"), ("stHanabi", "Fireworks"), ("kamifubuki", "Confetti"), ("Kamifubuki", "Confetti"), ("choropu", "Monty Mole"), ("cruiser", "Cruise ship"),
];
/// `rk_EnvFire0` reads better as `Env Fire 0`, and `rk_taimatsu` as `Torch`.
pub fn plain(n: &str) -> String {
    let n = n.trim_start_matches("rk_").trim_start_matches("ef_").trim_start_matches('_');
    if let Some((w, rest)) = WORDS.iter().find_map(|(a, b)| Some((b, n.strip_prefix(a)?))) { let r = spaced(rest); return if r.is_empty() { (*w).into() } else { format!("{w}  {r}") }; }
    spaced(n)
}
fn spaced(n: &str) -> String {
    let mut o = String::new();
    let mut last = ' ';
    for c in n.chars() {
        if c == '_' { if !o.is_empty() && !o.ends_with(' ') { o.push(' '); } last = ' '; continue; }
        if (c.is_uppercase() && last.is_lowercase()) || (c.is_ascii_digit() && last.is_alphabetic()) { o.push(' '); }
        o.push(if o.is_empty() { c.to_ascii_uppercase() } else { c });
        last = c;
    }
    o
}

impl Stage {
    /// Takes the file as it is now. Undo and other pages may have changed it.
    pub fn sync(&mut self, ctx: &egui::Context, file: &str, b: &[u8], pics: &[u8]) -> Result<(), String> {
        let other = self.file != file;
        if other || self.raw_pics != pics {
            self.pics.clear(); self.order.clear(); self.raw_pics = pics.to_vec();
            self.pics.insert(String::new(), load(ctx, "particle dot", &dot()));
            if !pics.is_empty() { for p in pictures(pics)? { if let Ok(i) = picture(pics, &p) { self.pics.insert(p.name.clone(), load(ctx, &p.name, &i)); self.order.push(p.name); } } }
        }
        if other || self.raw != b {
            self.fx = Some(Effects::parse(b)?);
            self.raw = b.to_vec();
            if other { self.file = file.into(); self.at = 0; self.turn = (0.5, 0.25); self.hue = 0.; self.restart(); }
        }
        Ok(())
    }
    pub fn restart(&mut self) {
        let Some(fx) = &self.fx else { return };
        self.at = self.at.min(fx.list.len().saturating_sub(1));
        self.curve = (0, 0); self.point = 0;
        // watch it for a moment to know how much room it needs
        self.sim.start(self.at);
        let mut far = vec![];
        for _ in 0..150 { self.sim.step(fx); far.extend(self.sim.bits.iter().map(|b| b.at.length() + get_f32(&fx.list[b.e].look, 16).max(get_f32(&fx.list[b.e].look, 20)))); if far.len() > 60_000 { break; } }
        far.sort_by(f32::total_cmp);
        self.big = far.get(far.len() * 9 / 10).copied().unwrap_or(300.).clamp(30., 40_000.);
        self.zoom = 1.;
        self.sim.start(self.at);
        for _ in 0..40 { self.sim.step(fx); }
    }
    /// The effect as it moves. Drag to look around it, turn the wheel to come closer.
    fn show(&mut self, ui: &mut Ui, r: Rect) {
        let q = p();
        let resp = ui.interact(r, ui.scope_id().with("stage"), Sense::click_and_drag());
        let pt = ui.painter_at(r);
        pt.rect_filled(r, 0., q.back);
        let d = resp.drag_delta();
        self.turn = (self.turn.0 - d.x * 0.01, (self.turn.1 + d.y * 0.01).clamp(-1.5, 1.5));
        if resp.hovered() { self.zoom = (self.zoom * (-ui.input(|i| i.smooth_scroll_delta.y) * 0.002).exp()).clamp(0.05, 20.); }
        let Some(fx) = &self.fx else { return };
        let now = ui.input(|i| i.time);
        // at most a few frames at once, so a busy moment doesn't make it jump
        let n = (((now - self.clock) * 60.) as usize).min(4);
        if n > 0 { self.clock = now; if !self.paused { for _ in 0..n { self.sim.step(fx); } } }
        if self.sim.bits.is_empty() && self.sim.sources.is_empty() && !self.paused { self.sim.start(self.at); }
        let far = self.big * 3. * self.zoom;
        let ((sy, cy), (sp, cp)) = (self.turn.0.sin_cos(), self.turn.1.sin_cos());
        let back = vec3(sy * cp, sp, cy * cp);
        let right = vec3(cy, 0., -sy);
        let up = back.cross(right);
        let mid = Vec3::from(get_vec(&fx.list[self.at].head, 120));
        let eye = mid + back * far;
        let px = r.height() * 0.9;
        let project = |v: Vec3| { let d = v - eye; let z = -d.dot(back); (z > far * 0.02).then(|| (r.center() + vec2(d.dot(right), -d.dot(up)) * (px / z), z)) };
        // the ground, for a feeling of size
        let g = 10f32.powf((self.big / 2.).log10().floor()) * if self.big > 1000. { 2. } else { 1. };
        for i in -10..=10 { for flip in [false, true] {
            let (a, b) = (i as f32 * g, 10. * g);
            let l = if flip { [vec3(a, 0., -b), vec3(a, 0., b)] } else { [vec3(-b, 0., a), vec3(b, 0., a)] };
            if let [Some(x), Some(y)] = l.map(|v| project(v + vec3(mid.x, 0., mid.z))) { pt.line_segment([x.0, y.0], Stroke::new(1., q.dim.gamma_multiply(if i == 0 { 0.45 } else { 0.16 }))); }
        } }
        let mut bits: Vec<(f32, &Bit)> = self.sim.bits.iter().filter(|b| fx.list.get(b.e).is_some_and(|e| e.head[3] & 2 == 0)).filter_map(|b| Some((project(b.at)?.1, b))).collect();
        bits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut mesh = Mesh::default();
        let mut before: HashMap<usize, (u32, Vec3)> = HashMap::new();
        for (_, b) in bits {
            let e = &fx.list[b.e];
            let l = &e.look;
            let names = first(e, 0, 4, 0x68).map(|t| t.names()).filter(|n| !n.is_empty());
            let name = names.map_or_else(|| e.textures().first().cloned().unwrap_or_default(), |n| n[((b.luck * n.len() as f32) as usize).min(n.len() - 1)].clone());
            // "#1_2" and the like belong to sources that only start others
            let Some(pic) = self.pics.get(&name) else { continue };
            let size = number(e, b, 3, 0x10, vec3(get_f32(l, 16), get_f32(l, 20), 0.));
            let grow = number(e, b, 3, 0x18, vec3(get_f32(l, 24), get_f32(l, 28), 1.));
            let spin = b.spin + number(e, b, 6, 0x20, Vec3::ZERO);
            let (w, h) = (size.x * grow.x, size.y * grow.y);
            let (mut x, mut y) = match e.head[320] {
                2 => { let m = turned(spin); (m * Vec3::X, m * Vec3::Y) }
                1 | 4 => { let v = b.way - back * b.way.dot(back); let v = v.normalize_or(up); (v.cross(back), v) }
                _ => { let (s, c) = spin.z.sin_cos(); (right * c + up * s, up * c - right * s) }
            };
            let mut at = b.at;
            if e.head[320] >= 5 {
                // a ribbon: each piece reaches back to the one before it
                let Some((_, from)) = before.insert(b.e, (b.line, b.at)) else { continue };
                let v = b.at - from;
                if v.length() < 0.01 { continue; }
                at = (b.at + from) / 2.; y = v / 2.; x = v.normalize().cross(back).normalize_or(right) * w;
            } else { x *= if e.head[320] == 1 { w.max(far * 0.003) } else { w }; y *= h; }
            let c = [at - x + y, at + x + y, at + x - y, at - x - y].map(|v| project(v).map(|s| s.0));
            let [Some(p0), Some(p1), Some(p2), Some(p3)] = c else { continue };
            let (light, dark, seen) = paint(e, b);
            let a = (seen / 255.).clamp(0., 1.);
            let tint = |c: [f32; 3], a: f32| Color32::from_rgba_premultiplied((c[0] * a) as u8, (c[1] * a) as u8, (c[2] * a) as u8, (a * 255.) as u8);
            let glow = e.head[242] == 1;
            let s = number(e, b, 3, 0x2C, vec3(get_f32(l, 0x2C), get_f32(l, 0x30), 0.));
            let t = number(e, b, 3, 0x50, vec3(get_f32(l, 0x50), get_f32(l, 0x54), 0.));
            let uv = |u: f32, v: f32| pos2((u - 0.5) * s.x + 0.5 + t.x, (v - 0.5) * s.y + 0.5 + t.y);
            for (k, col) in [(0, light), (1, dark)] {
                // drawing with no coverage adds light instead of hiding what's behind
                let mut col = tint(col, a);
                if glow { col = Color32::from_rgba_premultiplied(col.r(), col.g(), col.b(), 0); }
                let id = pic.parts[k].id();
                if mesh.texture_id != id { if !mesh.is_empty() { pt.add(std::mem::take(&mut mesh)); } mesh.texture_id = id; }
                let n = mesh.vertices.len() as u32;
                for (p, w) in [(p0, uv(0., 0.)), (p1, uv(1., 0.)), (p2, uv(1., 1.)), (p3, uv(0., 1.))] { mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: w, color: col }); }
                mesh.indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
            }
        }
        if !mesh.is_empty() { pt.add(mesh); }
        pt.text(r.left_bottom() + vec2(14., -14.), Align2::LEFT_CENTER, format!("{} particles   one square is {g:.0} units", self.sim.bits.len()), body(12.), q.dim);
        ui.ctx().request_repaint();
    }
    /// The things that change over time, and the chosen one as a curve or a strip of colours.
    fn curves(&mut self, ui: &mut Ui) -> bool {
        let q = p();
        let Some(fx) = &mut self.fx else { return false };
        let e = &mut fx.list[self.at];
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Over its life").font(bold(14.)));
            for g in 0..2 { for (i, t) in e.tracks[g].list.iter().enumerate().filter(|(_, t)| t.curve() && (g == 1 || !t.parts().is_empty())) {
                if ui.selectable_label(self.curve == (g, i), t.plain(g)).clicked() { self.curve = (g, i); self.point = 0; }
            } }
        });
        let look = e.look.clone();
        let life = get_u16(&e.head, 10);
        let usable = |c: (usize, usize), e: &Effect| e.tracks[c.0].list.get(c.1).is_some_and(|t| t.curve() && !t.parts().is_empty());
        if !usable(self.curve, e) { let Some(c) = (0..2).flat_map(|g| (0..e.tracks[g].list.len()).map(move |i| (g, i))).find(|c| usable(*c, e)) else { note(ui, "Nothing changes while a particle lives. It keeps its first look."); return false }; self.curve = c; }
        let (g, i) = self.curve;
        let t = &mut e.tracks[g].list[i];
        let colour = t.is_colour() && t.target() % 4 == 0;
        let luck = t.random();
        let pts = t.points();
        let end = (t.frames().max(2) - 1) as f32;
        let (b, resp) = ui.allocate_exact_size(vec2(ui.available_width(), (ui.available_height() - if luck { 66. } else { 34. }).clamp(50., 220.)), Sense::click_and_drag());
        let pt = ui.painter_at(b);
        pt.rect_filled(b, 9., q.back);
        let inner = b.shrink2(vec2(14., 12.));
        let x_of = |z: f32| inner.left() + z / end * inner.width();
        let z_of = |x: f32| ((x - inner.left()) / inner.width() * end).clamp(0., end);
        let (mut lo, mut hi) = pts.iter().flat_map(|p| &p.1).fold((0f32, 0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        if t.is_colour() { (lo, hi) = (0., 255.); }
        if hi - lo < 1e-5 { hi = lo + 1.; }
        let y_of = |v: f32| inner.bottom() - (v - lo) / (hi - lo) * inner.height();
        let parts = t.parts();
        let tones = [q.accent, Color32::from_rgb(90, 180, 255), Color32::from_rgb(120, 220, 130)];
        let n = 80;
        if colour {
            for k in 0..n {
                let v = t.at(k as f32 / (n - 1) as f32 * end, 0.5);
                let mut c = [look[t.target() as usize], look[t.target() as usize + 1], look[t.target() as usize + 2]];
                for (i, v) in parts.iter().zip(v) { if *i < 3 { c[*i] = v as u8; } }
                let w = inner.width() / n as f32;
                pt.rect_filled(Rect::from_min_size(pos2(inner.left() + k as f32 * w, inner.top()), vec2(w + 1., inner.height())), 0., Color32::from_rgb(c[0], c[1], c[2]));
            }
        } else {
            for j in 0..parts.len() { let l: Vec<Pos2> = (0..n).map(|k| { let z = k as f32 / (n - 1) as f32 * end; pos2(x_of(z), y_of(t.at(z, 0.5)[j])) }).collect(); pt.add(egui::Shape::line(l, Stroke::new(2., tones[j % 3]))); }
        }
        // a baked track has a point for every frame; show them only when there's room
        let many = pts.len() > 24;
        let spot = |p: &(f32, Vec<f32>), j: usize| pos2(x_of(p.0), if colour { inner.bottom() - 4. } else { y_of(p.1[j]) });
        if !many { for (k, p) in pts.iter().enumerate() { for j in 0..if colour { 1 } else { parts.len() } { let c = spot(p, j); pt.circle_filled(c, if k == self.point { 7. } else { 5. }, tones[j % 3]); pt.circle_stroke(c, if k == self.point { 7. } else { 5. }, Stroke::new(1.5, q.text)); } } }
        self.point = self.point.min(pts.len().saturating_sub(1));
        if luck { note(ui, "This one is different for every particle by chance; the line shows the middle. It can be made the same for all."); if ui.button("Make it the same for all").clicked() { t.set_points(&pts); changed = true; } return changed; }
        let near = |m: Pos2| (0..pts.len()).flat_map(|k| (0..if colour { 1 } else { parts.len() }).map(move |j| (k, j))).min_by(|a, b| (spot(&pts[a.0], a.1).distance(m) + a.1 as f32 * 0.01).total_cmp(&(spot(&pts[b.0], b.1).distance(m) + b.1 as f32 * 0.01)));
        let id = ui.scope_id().with("grabbed");
        if many {
            ui.horizontal(|ui| { note(ui, format!("Set for each of its {} frames.", pts.len())); if ui.button("Make it easy to change").on_hover_text("Keeps nine points of the curve").clicked() { let p: Vec<_> = (0..9).map(|k| { let z = (k as f32 / 8. * end).round(); (z, t.at(z, 0.5)) }).collect(); t.set_points(&p); changed = true; } });
            return changed;
        }
        if let Some(m) = resp.interact_pointer_pos() {
            if resp.drag_started() || resp.clicked() { let hit = near(m).filter(|h| spot(&pts[h.0], h.1).distance(m) < 16.); if let Some(h) = hit { self.point = h.0; } ui.data_mut(|d| d.insert_temp(id, hit)); }
            let held: Option<(usize, usize)> = ui.data(|d| d.get_temp(id)).flatten();
            if resp.dragged() && let Some((k, j)) = held.filter(|h| h.0 < pts.len()) {
                let mut p = pts.clone();
                // the ends stay at the ends, the others between their neighbours
                if k > 0 && k + 1 < p.len() { p[k].0 = z_of(m.x).round().clamp(p[k - 1].0 + 1., (p[k + 1].0 - 1.).max(p[k - 1].0 + 1.)); }
                if !colour { let v = lo + (inner.bottom() - m.y) / inner.height() * (hi - lo); let was = p[k].1.clone(); p[k].1[j] = if t.is_colour() { v.clamp(0., 255.) } else { v }; if was.len() == 2 && was[0] == was[1] { p[k].1[1 - j] = p[k].1[j]; } }
                if p != pts { t.set_points(&p); changed = true; }
            }
            if resp.double_clicked() && near(m).is_none_or(|h| spot(&pts[h.0], h.1).distance(m) > 16.) {
                let z = z_of(m.x).round();
                if pts.iter().all(|p| p.0 != z) { let mut p = pts.clone(); let k = p.iter().position(|p| p.0 > z).unwrap_or(p.len()); p.insert(k, (z, t.at(z, 0.5))); t.set_points(&p); self.point = k; changed = true; }
            }
        }
        ui.horizontal(|ui| {
            let mut p = t.points();
            let k = self.point.min(p.len() - 1);
            ui.label(dim(format!("Point {} of {}, {:.0}%", k + 1, p.len(), p[k].0 / end * 100.)));
            if colour {
                let mut c = [look[t.target() as usize], look[t.target() as usize + 1], look[t.target() as usize + 2]];
                for (i, v) in parts.iter().zip(&p[k].1) { if *i < 3 { c[*i] = *v as u8; } }
                if ui.color_edit_button_srgb(&mut c).changed() { full(t, &look); p = t.points(); p[k].1 = c.iter().map(|x| *x as f32).collect(); t.set_points(&p); changed = true; }
            } else {
                for j in 0..p[k].1.len() { let mut v = p[k].1[j]; let slow = (v.abs() * 0.01).max(0.005); if ui.add(egui::DragValue::new(&mut v).speed(slow).max_decimals(3)).changed() { p[k].1[j] = v; t.set_points(&p); changed = true; } }
            }
            if k > 0 && k + 1 < p.len() && ui.button(ic::TRASH).on_hover_text("Remove this point").clicked() { p.remove(k); t.set_points(&p); changed = true; }
            ui.label(dim(format!("Double-click for a new point.   A particle lives {life} frames.")));
        });
        changed
    }
    /// The settings of the chosen source.
    fn settings(&mut self, ui: &mut Ui, shown: Option<&[usize]>) -> (bool, Option<(String, bool)>) {
        let q = p();
        let mut swap = None;
        let Some(fx) = &mut self.fx else { return (false, None) };
        let before = (self.at, fx.list[self.at].clone());
        let mut all = false;
        let e = &mut fx.list[self.at];
        title(ui, &plain(&e.name));
        note(ui, format!("Its name in the file is {}.", e.name));
        let invisible = e.head[3] & 2 != 0 || e.textures().first().is_some_and(|t| t.starts_with('#'));
        if invisible { note(ui, "This source shows nothing itself. It only starts others."); }
        let st: Vec<String> = e.starts().iter().map(|s| plain(&s.1)).collect();
        if !st.is_empty() { note(ui, format!("Starts: {}", st.join(", "))); }
        let group = |ui: &mut Ui, name: &str, l: &[Field], b: &mut Vec<u8>| {
            head(ui, name);
            for f in l.iter().filter(|f| !f.advanced) { control(ui, b"POST", f, b, 0); }
            if l.iter().any(|f| f.advanced) { egui::CollapsingHeader::new(RichText::new("Advanced").font(bold(13.))).id_salt(name).show(ui, |ui| for f in l.iter().filter(|f| f.advanced) { control(ui, b"POST", f, b, 0); }); }
        };
        if !invisible {
            head(ui, "Picture");
            let now = e.textures();
            ui.horizontal_wrapped(|ui| for n in &self.order {
                let pic = &self.pics[n];
                let on = now.first() == Some(n);
                let (b, resp) = ui.allocate_exact_size(vec2(58., 58.), Sense::click());
                ui.painter().rect_filled(b, 8., q.back);
                let s = vec2(pic.w as f32, pic.h as f32); let s = s * (50. / s.max_elem());
                ui.painter().image(pic.plain.id(), Rect::from_center_size(b.center(), s), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
                if on { outline(ui, b, 8., 2., q.accent); }
                let resp = resp.on_hover_text(format!("{n}, {} x {}. Right-click to replace or export", pic.w, pic.h));
                if resp.clicked() { e.set_texture(0, n); }
                resp.context_menu(|ui| { if ui.button("Replace").clicked() { swap = Some((n.clone(), true)); ui.close(); } if ui.button("Export").clicked() { swap = Some((n.clone(), false)); ui.close(); } });
            });
            group(ui, "Look", &LOOKS, &mut e.look);
            for f in DRAW.iter().filter(|f| !f.advanced) { control(ui, b"POST", f, &mut e.head, 0); }
        }
        group(ui, "How many", &MANY, &mut e.head);
        group(ui, "Where", &WHERE, &mut e.head);
        group(ui, "How they start moving", &MOVE, &mut e.head);
        for t in e.tracks[0].list.iter_mut() {
            let name = t.plain(0);
            if let Some((at, l)) = t.force() { head(ui, &name); if !t.parts().is_empty() { note(ui, "Its strength changes over time."); } for f in l { control(ui, b"POST", f, &mut t.0, at); } }
        }
        let which: Vec<usize> = shown.map_or_else(|| (0..fx.list.len()).collect(), <[usize]>::to_vec);
        head(ui, &if shown.is_some() { format!("The {} shown on the left", which.len()) } else { "All sources in this file".into() });
        note(ui, "Turns every colour round the colour wheel: 180 makes orange fire blue.");
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.hue, -180. ..=180.).suffix("°").max_decimals(0));
            if ui.button("Recolour").clicked() && self.hue != 0. { recolour(fx, self.hue, &which); self.hue = 0.; all = true; }
        });
        ui.add_space(20.);
        (all || fx.list[before.0] != before.1, swap)
    }
    pub fn bytes(&mut self) -> Vec<u8> { let b = self.fx.as_ref().map(Effects::write).unwrap_or_default(); self.raw = b.clone(); b }
}

impl App {
    /// Particle files of the track, for the list on the Look page.
    pub fn particle_list(&mut self, ui: &mut Ui) {
        let q = p();
        let Some(c) = &self.course else { return };
        let l: Vec<String> = c.doc.files.entries.iter().filter(|e| e.data.is_some() && e.path.ends_with(".breff")).map(|e| e.path.clone()).collect();
        head(ui, "Particles");
        if l.is_empty() { note(ui, "This track brings none of its own. Objects that need some, like fire, bring them along."); return; }
        for f in l {
            let on = self.stage_open && self.stage.file == f;
            // a folder can hold a variant of the same file, so the folder is what tells them apart
            let name = f.rsplit('/').nth(1).unwrap_or(&f).to_owned();
            if item(ui, ic::SPARKLE, q.accent, &plain(&name), "", on).clicked() { self.stage_open = !on; if !on { self.stage.file.clear(); self.open_particles(ui.ctx(), &f); self.air = None; self.mat = None; } }
            if on && let Some(fx) = &self.stage.fx {
                let names: Vec<String> = fx.list.iter().map(|e| e.name.clone()).collect();
                let mut go = None;
                ui.indent("sources", |ui| for (i, n) in names.iter().enumerate() { if item(ui, ic::DOTS_NINE, q.dim, &plain(n), "", self.stage.at == i).clicked() { go = Some(i); } });
                if let Some(i) = go { self.stage.at = i; self.stage.restart(); }
            }
        }
    }
    pub fn open_particles(&mut self, ctx: &egui::Context, f: &str) {
        let Some(c) = &self.course else { return };
        let r = match c.doc.files.get(f) { Some(b) => self.stage.sync(ctx, f, b, c.doc.files.get(&f.replace(".breff", ".breft")).unwrap_or(&[])), None => Err("This particle file is gone.".into()) };
        self.stage_open = r.is_ok();
        if let Err(e) = r { self.say(ctx, e); }
    }
    /// The middle of the window while a particle file is open.
    pub fn stage_view(&mut self, ui: &mut Ui) {
        let f = self.stage.file.clone();
        self.open_particles(&ui.ctx().clone(), &f);
        if !self.stage_open { return; }
        let full = ui.available_rect_before_wrap();
        let low = (full.height() * 0.34).clamp(150., 330.);
        let top = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - low));
        self.stage.show(ui, top);
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(top.shrink(10.)));
        bar.horizontal(|ui| {
            if ui.button(format!("{}  Back to the track", ic::ARROW_LEFT)).clicked() { self.stage_open = false; }
            if ui.button(if self.stage.paused { ic::PLAY } else { ic::PAUSE }).on_hover_text("Pause").clicked() { self.stage.paused = !self.stage.paused; }
            if ui.button(ic::ARROW_COUNTER_CLOCKWISE).on_hover_text("From the start").clicked() { self.stage.restart(); }
        });
        let mut b = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(full.left(), top.bottom()), full.max).shrink2(vec2(14., 10.))));
        if self.stage.curves(&mut b) { self.keep_particles(ui, "change a particle's life"); }
    }
    pub fn stage_facts(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        if more(ui, "How particles work") { self.guide("Particles"); return; }
        let (changed, swap) = self.stage.settings(ui, None);
        if changed { self.keep_particles(ui, "change particles"); }
        if let Some((n, replace)) = swap { if let Err(e) = self.swap_particle(&n, replace) { self.say(ctx, e); } }
        let busy = ui.input(|i| i.pointer.any_down()) || ctx.text_edit_focused();
        let now = ui.input(|i| i.time);
        if !busy && self.editing.as_ref().is_some_and(|e| now - e.1 > 0.5) { self.editing = None; }
    }
    fn keep_particles(&mut self, ui: &Ui, what: &str) {
        let now = ui.input(|i| i.time);
        let key = format!("particles {what} {}", self.stage.at);
        let c = self.course.as_mut().unwrap();
        if self.editing.as_ref().is_none_or(|e| e.0 != key) { c.mark(what); }
        self.editing = Some((key, now));
        let b = self.stage.bytes();
        Arc::make_mut(&mut c.doc.files).set(&self.stage.file, b);
    }
    fn swap_particle(&mut self, name: &str, replace: bool) -> Result<(), String> {
        let f = self.stage.file.replace(".breff", ".breft");
        let c = self.course.as_mut().unwrap();
        let b = c.doc.files.get(&f).ok_or("This file has no pictures.")?.to_vec();
        if let Some(b) = swapped(b, name, replace)? { c.mark(format!("replace {name}")); Arc::make_mut(&mut c.doc.files).set(&f, b); }
        Ok(())
    }
    /// The effects all races share: drift sparks, boosts, items. Changes go into the open distribution.
    pub fn shared_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let q = p();
        let (from, own) = self.file_source(SHARED.0);
        if self.shared.from != from || self.shared.file.is_none() {
            let read = |p: &std::path::Path| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| Archive::parse(&b));
            let r = read(&from).and_then(|a| {
                let first = read(&self.set.files().join(SHARED.0))?;
                self.shared.first = Some(Effects::parse(first.get(SHARED.1).ok_or("The shared effects are missing.")?)?);
                self.shared.stage.sync(&ctx, SHARED.1, a.get(SHARED.1).ok_or("The shared effects are missing.")?, a.get(SHARED.2).unwrap_or(&[]))?;
                Ok(a)
            });
            self.shared.from = from;
            match r { Ok(a) => self.shared.file = Some(a), Err(e) => { ui.painter().text(ui.max_rect().center(), Align2::CENTER_CENTER, e, body(15.), q.bad); return; } }
        }
        let words: Vec<String> = self.shared.find.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let l: Vec<(usize, String)> = self.shared.stage.fx.iter().flat_map(|f| f.list.iter().enumerate()).map(|(i, e)| (i, plain(&e.name))).filter(|x| { let n = x.1.to_lowercase(); words.iter().all(|w| n.contains(w)) }).collect();
        let shown: Vec<usize> = l.iter().map(|x| x.0).collect();
        egui::Panel::left("sources").default_size(340.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.shared.find).hint_text(format!("{}  Find, such as blue or shell", ic::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
            ui.add_space(4.);
            let s = &mut self.shared;
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 30., l.len(), |ui, rows| for k in rows {
                let (i, n) = &l[k];
                let new = s.stage.fx.as_ref().map(|f| &f.list[*i]) != s.first.as_ref().and_then(|f| f.list.get(*i));
                if item(ui, ic::SPARKLE, if new { q.accent } else { q.dim }, n, if new { "changed" } else { "" }, s.stage.at == *i).clicked() { s.stage.at = *i; s.stage.restart(); }
            });
        });
        let (mut changed, mut swap) = (false, None);
        egui::Panel::right("source").default_size(340.).show_separator_line(false).frame(egui::Frame::new().fill(q.panel).inner_margin(14)).show(ui, |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            note(ui, match &self.cups.open { Some((_, d)) => if own { format!("Changed in {}", d.name) } else { format!("Changes go into {}", d.name) }, None => "Your first change makes a distribution".into() });
            if more(ui, "How particles work") { self.guide("Particles"); return; }
            let s = &mut self.shared;
            let at = s.stage.at;
            if let (Some(a), Some(b)) = (&mut s.stage.fx, &s.first) && let Some(o) = b.list.get(at) && a.list[at] != *o && ui.button(format!("{}  Back to the original", ic::ARROW_COUNTER_CLOCKWISE)).clicked() { a.list[at] = o.clone(); changed = true; }
            let (c, w) = s.stage.settings(ui, Some(&shown));
            changed |= c; swap = w;
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(q.back)).show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let low = (full.height() * 0.34).clamp(150., 330.);
            let s = &mut self.shared.stage;
            s.show(ui, Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - low)));
            let mut b = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(full.left(), full.bottom() - low), full.max).shrink2(vec2(14., 10.))));
            changed |= s.curves(&mut b);
        });
        let now = ui.input(|i| i.time);
        if changed { let b = self.shared.stage.bytes(); if let Some(a) = &mut self.shared.file { a.set(SHARED.1, b); } self.shared.unsaved = Some(now); }
        if let Some((n, replace)) = swap && let Some(a) = &mut self.shared.file {
            let r = swapped(a.get(SHARED.2).unwrap_or(&[]).to_vec(), &n, replace);
            match r { Ok(Some(b)) => { a.set(SHARED.2, b.clone()); let fx = self.shared.stage.raw.clone(); let r = self.shared.stage.sync(&ctx, SHARED.1, &fx, &b); self.shared.unsaved = Some(now); if let Err(e) = r { self.say(&ctx, e); } } Ok(None) => {} Err(e) => self.say(&ctx, e) }
        }
        // packing the archive takes a moment, so it waits until the hand is off the mouse
        if self.shared.unsaved.is_some_and(|t| now - t > 0.6) && !ui.input(|i| i.pointer.any_down()) { self.keep_shared(&ctx); }
    }
    pub fn keep_shared(&mut self, ctx: &egui::Context) {
        if self.shared.unsaved.take().is_none() { return; }
        if self.cups.open.is_none() { self.look_for_dists(); }
        if self.cups.open.is_none() { self.new_dist("My Distribution"); }
        let Some(a) = &self.shared.file else { return };
        let b = mkw_formats::archive::yaz0_pack(&a.write(), 32);
        self.put_file(ctx, SHARED.0, &b);
        // this copy is already what's shown
        self.shared.from = self.file_source(SHARED.0).0;
    }
}
const SHARED: (&str, &str, &str) = ("Race/Common.szs", "Effect/RKRace.breff", "Effect/RKRace.breft");
#[derive(Default)]
pub struct Shared { from: std::path::PathBuf, pub file: Option<Archive>, first: Option<Effects>, pub stage: Stage, pub find: String, pub unsaved: Option<f64> }
/// Asks for a picture to put in, or for a place to save one. Answers with the new file when it changed.
fn swapped(mut b: Vec<u8>, name: &str, replace: bool) -> Result<Option<Vec<u8>>, String> {
        let q = pictures(&b)?.into_iter().find(|p| p.name == name).ok_or("That picture isn't in this file.")?;
        if !replace {
            let i = picture(&b, &q)?;
            if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{name}.png")).save_file() { image::save_buffer(&p, &i.rgba, i.w, i.h, image::ColorType::Rgba8).map_err(|e| e.to_string())?; }
            return Ok(None);
        }
        let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "bmp", "tga", "webp"]).pick_file() else { return Ok(None) };
        let i = image::open(&p).map_err(|e| e.to_string())?.to_rgba8();
        put_picture(&mut b, &q, &tex::Image { w: i.width(), h: i.height(), rgba: i.into_raw() })?;
        Ok(Some(b))
}
/// Puts a picture of any size in place of one in a picture file.
pub fn put_picture(b: &mut [u8], q: &Picture, i: &tex::Image) -> Result<(), String> {
    let i = image::RgbaImage::from_raw(i.w, i.h, i.rgba.clone()).ok_or("That picture is cut short.")?;
    let i = image::imageops::resize(&i, q.w as u32, q.h as u32, image::imageops::FilterType::Lanczos3);
    let e = tex::encode(q.format, &tex::Image { w: q.w as u32, h: q.h as u32, rgba: i.into_raw() })?;
    let n = e.len().min(q.data.len());
    b[q.data.start..q.data.start + n].copy_from_slice(&e[..n]);
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn names() { assert_eq!((super::plain("rk_EnvFire0").as_str(), super::plain("rk_flamePole_A").as_str(), super::plain("rk_star1_spin").as_str()), ("Env Fire 0", "Fire pillar  A", "Star  1 spin")); }
}
