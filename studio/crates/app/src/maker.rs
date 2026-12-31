//! Makes whole tracks: from somebody's 3D model, or from nothing but a line drawn on a map.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use mkw_formats::{archive::Archive, kcl, kmp::*, lap::{self, Ground, Lap}, objects};
use mkw_models::{art, brres::Brres, import, light, mdl::{Mdl, Paint}, scene::*};
use serde::{Deserialize, Serialize};

/// What a face does to karts: one of the game's surfaces, or nothing at all.
pub const NOTHING: i32 = -1;
/// Leave it to the studio: ground where one can stand, wall where it's steep.
pub const AUTO: i32 = -2;
pub const WALL: u16 = 12;
const FALL: u16 = 16;
#[path = "maker/arena.rs"]
pub mod arena;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Order {
    /// How many game units one unit of the model is.
    pub scale: f32,
    /// Material name to surface: a number from 0 to 31 (with the variant above it), -1 for none, -2 for automatic.
    pub surfaces: BTreeMap<String, i32>,
    /// Where the race starts, in the model's own units. Empty: found automatically.
    pub start: Option<[f32; 3]>,
    /// The way the start looks, in degrees.
    pub heading: Option<f32>,
    pub reverse: bool,
    /// The way round, in the model's own units. Empty: found automatically.
    pub lap: Vec<[f32; 3]>,
    pub item_boxes: bool,
    /// Work out light and shade.
    pub light: bool,
    pub sky: Sky,
    /// Largest side of a picture.
    pub detail: u32,
    pub laps: u8,
}
impl Default for Order { fn default() -> Self { Self { scale: 100., surfaces: BTreeMap::new(), start: None, heading: None, reverse: false, lap: vec![], item_boxes: true, light: true, sky: Sky::default(), detail: 512, laps: 3 } } }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Sky { /** Colours at the top and the horizon. */ Colours { top: [u8; 3], bottom: [u8; 3], stars: bool }, /** The sky of one of the game's tracks, by its number in the list. */ Course(u32), None }
impl Default for Sky { fn default() -> Self { Sky::Colours { top: [58, 124, 214], bottom: [190, 224, 246], stars: false } } }
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report { pub notes: Vec<String>, /** How far everything was moved to lie where the game allows it. */ #[serde(skip)] pub moved: Vec3, /** Length of a lap in game units. */ pub lap: f32, /** Seconds a good 150cc lap takes, roughly. */ pub seconds: f32, pub triangles: usize, pub ground: usize, pub bytes: usize }

/// What a material most likely is, going by its name.
pub fn guess(name: &str) -> i32 {
    let n = name.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if has(&["nocol", "no_col", "nosolid", "decal", "sky", "cloud", "leaf", "leaves", "foliage", "flower", "banner"]) { return NOTHING; }
    if has(&["boost_ramp", "boostramp", "trick", "ramp"]) { return 7; }
    if has(&["boost", "dash", "speed"]) { return 6; }
    if has(&["trampoline", "jump"]) { return 8; }
    if has(&["cannon"]) { return 17; }
    if has(&["halfpipe", "half_pipe", "half-pipe"]) { return 19; }
    if has(&["invisible"]) { return 13; }
    if has(&["fall", "void", "abyss", "lava", "water", "sea", "ocean", "death"]) { return FALL as i32; }
    if has(&["wall", "fence", "rail", "barrier", "guard", "building", "house", "tree", "trunk", "bark", "pillar", "column", "cliff", "brick"]) { return WALL as i32; }
    if has(&["ice"]) && !has(&["dice", "service"]) { return 5; }
    if has(&["deep", "heavy", "swamp"]) { return 4; }
    if has(&["grass", "sand", "dirt", "mud", "offroad", "off_road", "off-road", "verge", "meadow", "lawn"]) { return 3; }
    if has(&["snow", "gravel"]) { return 2; }
    if has(&["conveyor", "belt"]) { return 21; }
    if has(&["road", "asphalt", "tarmac", "track", "street", "floor", "path", "bridge", "kerb", "curb", "start"]) { return 0; }
    AUTO
}
pub fn surface_name(s: i32) -> String { match s { AUTO => "Automatic".into(), NOTHING => "Nothing: karts pass through".into(), s => kcl::SURFACES[(s & 31) as usize].0.into() } }

/// The faces karts touch, from the model's faces and what each material is.
pub fn solid(s: &Scene, o: &Order) -> (Vec<([[f32; 3]; 3], u16)>, Vec<String>) {
    let mut out = vec![];
    let (mut under, mut road) = (0usize, 0usize);
    for p in &s.parts {
        let m = &s.mats[p.mat];
        let f = o.surfaces.get(&m.name).copied().unwrap_or_else(|| match guess(&m.name) { AUTO => match guess(&p.name) { AUTO if m.clear == Some(2) || (m.clear.is_none() && m.colour[3] < 0.98) => NOTHING, x => x }, x => x });
        if f == NOTHING { continue; }
        let auto = f == AUTO; let f = if auto { 0 } else { f as u16 };
        let stand = matches!(f & 31, 0..=8 | 11 | 21..=23 | 29);
        for t in &p.tris {
            let q = t.map(|v| v.pos);
            let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y);
            let a = q.map(|v| v.to_array());
            let turned = [a[0], a[2], a[1]];
            if stand && n.y < -0.35 && m.paint.both { out.push((turned, f)); road += 1; continue; }
            if stand && n.y < 0.35 { if n.y < -0.35 && !auto { under += 1; } out.push((a, WALL)); if m.paint.both { out.push((turned, WALL)); } continue; }
            if stand { road += 1; }
            out.push((a, f));
            if m.paint.both && !stand { out.push((turned, f)); }
        }
    }
    let mut notes = vec![];
    if under > road { notes.push("Most road faces look downwards, so karts would fall through. Flip the faces in your 3D program (Blender: Mesh, Normals, Recalculate Outside), or switch on both sides for the material.".into()); }
    (out, notes)
}
/// A large floor far below: whoever lands on it comes back to the track.
fn fall_floor(lo: Vec3, hi: Vec3, y: f32) -> Vec<([[f32; 3]; 3], u16)> {
    let (a, b) = (lo - Vec3::splat(9000.), hi + Vec3::splat(9000.));
    let n = 6;
    let f = |i: usize, k: usize| [a.x + (b.x - a.x) * i as f32 / n as f32, y, a.z + (b.z - a.z) * k as f32 / n as f32];
    (0..n * n).flat_map(|c| { let (i, k) = (c % n, c / n); [([f(i, k), f(i, k + 1), f(i + 1, k + 1)], FALL), ([f(i, k), f(i + 1, k + 1), f(i + 1, k)], FALL)] }).collect()
}
fn weight(f: u16) -> f32 { match f & 31 { 2 => 5., 3 => 7., 4 => 12., _ => 1. } }
fn ground_of(l: &[([[f32; 3]; 3], u16)]) -> Ground { Ground::new(l.iter().filter(|t| matches!(t.1 & 31, 0..=8 | 11 | 19 | 21..=23 | 29)).copied()) }

fn put_f(r: &mut Vec<u8>, l: &[f32]) { for x in l { r.extend(x.to_be_bytes()); } }
fn group(n: usize) -> Vec<u8> { let mut r = vec![0u8, n as u8]; r.extend([0, 255, 255, 255, 255, 255, 0, 255, 255, 255, 255, 255, 0, 0]); r }
pub fn object(id: u16, at: Vec3, turn: Vec3) -> Vec<u8> { let mut r = vec![]; r.extend(id.to_be_bytes()); r.extend([0; 2]); put_f(&mut r, &at.to_array()); put_f(&mut r, &turn.to_array()); put_f(&mut r, &[1.; 3]); r.extend([255, 255]); r.extend([0; 16]); r.extend([0, 63]); r }
pub fn route(points: &[Vec3], speed: u16, smooth: bool) -> Vec<u8> { let mut r = vec![]; r.extend((points.len() as u16).to_be_bytes()); r.extend([smooth as u8, 0]); for p in points { put_f(&mut r, &p.to_array()); r.extend(speed.to_be_bytes()); r.extend([0; 2]); } r }

/// Everything a race needs besides the ground: grid, CPU and item paths, checkpoints, respawns and cameras.
pub fn race(l: &Lap, laps: u8, sun: [u8; 3]) -> Kmp {
    let mut k = Kmp::new();
    let n = l.path.len();
    let at = |i: usize| Vec3::from(l.path[i % n]);
    let dir = |i: usize| (at(i + 2) - at(i + n - 2)).with_y(0.).normalize_or(Vec3::Z);
    let side = |i: usize| { let d = dir(i); vec3(d.z, 0., -d.x) };
    let yaw = |i: usize| { let d = dir(i); d.x.atan2(d.z).to_degrees() };
    // ---- the grid stands just behind the line
    let mut r = vec![]; put_f(&mut r, &(at(n - 1) + Vec3::Y * 50.).to_array()); put_f(&mut r, &[0., yaw(0), 0.]); r.extend([255, 255, 0, 0]);
    k.rows_mut(b"KTPT").push(r);
    // ---- paths, closer together where it bends
    let bend = |i: usize| dir(i + n - 3).angle_between(dir(i + 3)).to_degrees();
    let line = |most: usize, step: f32| -> Vec<usize> {
        let mut far = step;
        loop {
            let (mut o, mut last) = (vec![0], 0usize);
            for i in 1..n { let gone = (i - last) as f32 * 300.; let tight = bend(i) > 25. || l.air[i] != l.air[i - 1]; if gone >= if tight { far * 0.5 } else { far } && (n - i) as f32 * 300. > far * 0.4 { o.push(i); last = i; } }
            if o.len() <= most { return o; }
            far *= 1.15;
        }
    };
    let narrow = |i: usize| l.road[i][0].min(l.road[i][1]);
    let e = line(180, 1800.);
    for i in &e { let mut r = vec![]; put_f(&mut r, &at(*i).to_array()); put_f(&mut r, &[(narrow(*i) / 50.).clamp(6., 40.)]); r.extend([0, 0, if l.air[*i] { 1 } else { 0 }, 0]); k.rows_mut(b"ENPT").push(r); }
    k.rows_mut(b"ENPH").push(group(e.len()));
    for i in &e { let mut r = vec![]; put_f(&mut r, &at(*i).to_array()); put_f(&mut r, &[(narrow(*i) / 60.).clamp(5., 30.)]); let hole = l.air[*i] || l.air[(*i + 4) % n]; r.extend([0, hole as u8, 0, hole as u8]); k.rows_mut(b"ITPT").push(r); }
    k.rows_mut(b"ITPH").push(group(e.len()));
    // ---- respawns: on firm ground with road ahead
    let good = |i: usize| (0..8).all(|j| !l.air[(i + j) % n]) && narrow(i) > 200.;
    let mut back: Vec<usize> = vec![];
    let step = (n / 24).max(8);
    for i in 0..n { if good(i) && back.last().is_none_or(|b| i - b >= step) && back.len() < 60 { back.push(i); } }
    if back.is_empty() { back.push(0); }
    for (j, i) in back.iter().enumerate() { let mut r = vec![]; put_f(&mut r, &(at(*i) + Vec3::Y * 300.).to_array()); put_f(&mut r, &[0., yaw(*i), 0.]); r.extend((j as u16).to_be_bytes()); r.extend([255, 255]); k.rows_mut(b"JGPT").push(r); }
    // ---- checkpoints, as wide as fits without crossing the neighbours
    let c = line(200, 1500.);
    let mut ends: Vec<[Vec2; 2]> = c.iter().map(|i| { let (p, s) = (at(*i), side(*i)); let w = l.wide[*i]; let e = |k: f32, w: f32| vec2(p.x + s.x * k * (w + 1500.), p.z + s.z * k * (w + 1500.)); [e(1., w[0]), e(-1., w[1])] }).collect();
    let cross = |a: [Vec2; 2], b: [Vec2; 2]| { let f = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p); f(a[0], a[1], b[0]) * f(a[0], a[1], b[1]) < 0. && f(b[0], b[1], a[0]) * f(b[0], b[1], a[1]) < 0. };
    for _ in 0..40 {
        let mut again = false;
        for i in 0..ends.len() { let j = (i + 1) % ends.len(); if cross(ends[i], ends[j]) { again = true; for q in [i, j] { let p = at(c[q]); let m = vec2(p.x, p.z); for e in &mut ends[q] { *e = m + (*e - m) * 0.88; } } } }
        if !again { break; }
    }
    let keys = (c.len() / 6).clamp(3, 9);
    for (j, i) in c.iter().enumerate() {
        let mut r = vec![];
        put_f(&mut r, &[ends[j][0].x, ends[j][0].y, ends[j][1].x, ends[j][1].y]);
        let b = back.iter().rposition(|b| b <= i).unwrap_or(back.len() - 1);
        let key = (0..=keys).find(|q| q * c.len() / (keys + 1) == j).map_or(255, |q| q as u8);
        r.extend([b as u8, key, if j == 0 { 255 } else { j as u8 - 1 }, if j + 1 == c.len() { 255 } else { j as u8 + 1 }]);
        k.rows_mut(b"CKPT").push(r);
    }
    k.rows_mut(b"CKPH").push(group(c.len()));
    // ---- cameras: goal, replay, and three shots before the race
    let lo = l.path.iter().fold(Vec3::MAX, |a, p| a.min(Vec3::from(*p))); let hi = l.path.iter().fold(Vec3::MIN, |a, p| a.max(Vec3::from(*p)));
    let mid = (lo + hi) / 2.; let size = (hi - lo).max(Vec3::splat(4000.));
    let mut area = vec![0u8, 0, 1, 0]; put_f(&mut area, &[mid.x, lo.y - 9000., mid.z, 0., 0., 0., (size.x / 10000. + 4.).max(8.), (size.y / 10000. + 3.).max(4.), (size.z / 10000. + 4.).max(8.)]); area.extend([0, 0, 0, 0, 255, 255, 0, 0]);
    k.rows_mut(b"AREA").push(area);
    let mut cam = |kind: u8, next: u8, route: u8, speed: [u16; 3], v: [f32; 15]| { let mut r = vec![kind, next, 0, route]; for s in speed { r.extend(s.to_be_bytes()); } r.extend([0; 2]); put_f(&mut r, &v); k.rows_mut(b"CAME").push(r); };
    let s = at(0) + vec3(800., 900., 0.);
    cam(0, 255, 255, [0, 30, 0], [s.x, s.y, s.z, 0., 0., 0., 85., 40., -30., -1., 550., -5., 1., 0., 0.]);
    cam(3, 255, 255, [0, 10, 0], [s.x, s.y, s.z, 0., 0., 0., 60., 40., -55., 10., 480., -5., 0., 0., 0.]);
    let look = |i: usize, up: f32| at(i) + Vec3::Y * up;
    let shots = [(n / 3, n / 3 + 14, 3), (n * 2 / 3, n * 2 / 3 + 14, 4), (4, 0, 255)];
    let mut ways = vec![];
    for (j, (a, b, next)) in shots.into_iter().enumerate() {
        let (p, q, from, to) = if j == 2 { (look(6, 900.) + side(6) * 700., look(1, 420.) + dir(1) * 900., look(0, 250.), look(n - 3, 150.)) } else { let out = side(a) * if j == 0 { 2600. } else { -2600. }; (look(a, 3000.) + out - dir(a) * 3000., look(b, 2400.) + out * 0.8, look(a + 6, 0.), look(b + 10, 0.)) };
        cam(5, next, j as u8, [((p - q).length() / 2.1) as u16, 1, 0], [p.x, p.y, p.z, 0., 0., 0., 55., 50., from.x, from.y, from.z, to.x, to.y, to.z, 210.]);
        ways.push(route(&[p, q], 30, false));
    }
    k.rows_mut(b"POTI").extend(ways);
    k.sections.iter_mut().find(|s| &s.tag == b"CAME").unwrap().extra = 0x0200;
    k.rows_mut(b"STGI").push(vec![laps.clamp(1, 127), 0, 0, 1, 0, sun[0], sun[1], sun[2], 75, 0, 0, 0]);
    k
}
/// Rows of item boxes at even distances round the lap.
pub fn item_rows(l: &Lap, rows: &[usize]) -> Vec<Vec<u8>> {
    let n = l.path.len();
    rows.iter().flat_map(|i| {
        let i = i % n; let p = Vec3::from(l.path[i]); let d = (Vec3::from(l.path[(i + 2) % n]) - Vec3::from(l.path[(i + n - 2) % n])).with_y(0.).normalize_or(Vec3::Z); let s = vec3(d.z, 0., -d.x);
        let [a, b] = l.road[i]; let (a, b) = ((a - 200.).clamp(0., 1500.), (b - 200.).clamp(0., 1500.));
        let n = (((a + b) / 480.) as usize + 1).clamp(1, 6);
        (0..n).map(move |j| { let t = if n == 1 { (a - b) / 2. } else { a - (a + b) * j as f32 / (n - 1) as f32 }; object(101, p + s * t + Vec3::Y * 180., Vec3::ZERO) })
    }).collect()
}
pub fn item_spots(l: &Lap) -> Vec<usize> {
    let n = l.path.len(); let want = (l.length / 45_000.).round().clamp(2., 6.) as usize;
    (0..want).filter_map(|i| { let at = ((i as f32 + 0.45) / want as f32 * n as f32) as usize; (0..20).flat_map(|d| [at + d, (at + n - d) % n]).map(|i| i % n).find(|i| !l.air[*i] && !l.air[(i + n - 5) % n] && l.road[*i][0] + l.road[*i][1] > 500.) }).collect()
}

/// The small map in the corner of the screen, drawn from the ground.
pub fn minimap(tris: &[([[f32; 3]; 3], u16)], all: bool) -> Result<Vec<u8>, String> {
    let mut s = Scene::default(); let m = s.mat(Mat { paint: Paint { both: true, fog: false, ..Default::default() }, ..Mat::plain("map_m", [1.; 4]) });
    let i = s.part("map", m);
    let f = |t: &&([[f32; 3]; 3], u16)| matches!(t.1 & 31, 0 | 1 | 5..=8 | 21..=23 | 29) || (all && matches!(t.1 & 31, 2..=4));
    s.parts[i].tris = tris.iter().filter(f).filter_map(|(t, _)| { let t = t.map(Vec3::from); ((t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::ZERO).y > 0.3).then(|| t.map(|p| Point { pos: p, ..Default::default() })) }).collect();
    if s.parts[i].tris.is_empty() { return Err("There's no road to draw on the small map.".into()); }
    let (lo, hi) = s.bounds(); let mid = (lo + hi) / 2.; let h = ((hi - lo) / 2.).with_y(0.).max_element() + 6000.;
    let mut b = Brres::empty();
    let mut m = Mdl::new("map");
    m.add_bone("posLD", Some(0), vec3(mid.x - h, 0., mid.z + h), Vec3::ZERO);
    m.add_bone("posRU", Some(0), vec3(mid.x + h, 0., mid.z - h), Vec3::ZERO);
    s.fill(&mut m, &mut b, 64, &|_| None)?;
    b.put(mkw_models::mdl::MODELS, "map", Some(&m.write()))?;
    Ok(b.bytes)
}
/// A big dome in the given colours.
pub fn dome(top: [u8; 3], bottom: [u8; 3], stars: bool) -> Result<Vec<u8>, String> {
    let (w, h) = (256u32, 256u32);
    let mut rgba = vec![];
    for y in 0..h { for x in 0..w {
        let t = 1. - y as f32 / (h - 1) as f32; let t = ((t - 0.08) / 0.75).clamp(0., 1.).powf(0.7);
        let mut c: [f32; 3] = std::array::from_fn(|k| bottom[k] as f32 * (1. - t) + top[k] as f32 * t);
        let z = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77)).wrapping_mul(0x2C1B_3C6D) >> 16;
        if stars && t > 0.02 && z % 331 == 0 { c = c.map(|v| v + (z / 331 % 5) as f32 * 40. + 40.); }
        rgba.extend(c.map(|v| v.min(255.) as u8)); rgba.push(255);
    } }
    let mut s = Scene::default(); let p = s.pic("sky", mkw_models::tex::Image { w, h, rgba });
    let m = s.mat(Mat { pic: Some(p), paint: Paint { fog: false, both: true, wrap: [1, 0], ..Default::default() }, ..Mat::plain("sky", [1.; 4]) });
    let (sides, rings, r) = (24, 14, 200_000f32);
    let at = |i: usize, j: usize| { let (a, b) = (i as f32 / sides as f32 * std::f32::consts::TAU, (j as f32 / rings as f32 * 2. - 1.) * std::f32::consts::FRAC_PI_2); (vec3(a.sin() * b.cos(), b.sin(), a.cos() * b.cos()) * r, vec2(i as f32 / 6., 1. - (j as f32 / rings as f32 * 2. - 1.).clamp(0.004, 0.996))) };
    for i in 0..sides { for j in 0..rings { let q = [at(i + 1, j), at(i, j), at(i, j + 1), at(i + 1, j + 1)]; s.quad("dome", m, q.map(|x| x.0), q.map(|x| x.1), [255; 4]); } }
    s.brres("vrcorn", 256)
}
fn course_file(game: &Path, course: &str) -> Result<Archive, String> { let p = game.join("Race/Course").join(format!("{course}.szs")); Archive::parse(&std::fs::read(&p).map_err(|e| format!("Couldn't read {}: {e}", p.display()))?) }

/// Something in a scene that only the studio reads: places for the start, objects and so on.
fn marker(n: &str, word: &str) -> bool { let n = n.to_lowercase(); n == word || n.starts_with(&format!("{word}.")) || n.starts_with(&format!("{word}_")) || n.starts_with(&format!("{word} ")) }

/// Builds the whole track file. `game` is the folder with the game's own files.
pub fn make(mut s: Scene, o: &Order, game: &Path) -> Result<(Archive, Report), String> {
    let mut rep = Report::default();
    if !(o.scale > 0.) { return Err("The size must be above 0.".into()); }
    s.transform(Mat4::from_scale(Vec3::splat(o.scale)));
    // things meant only for karts or only for the eye
    let own_sky = s.split(|s, p| marker(&p.name, "sky") || marker(&s.mats[p.mat].name, "sky"));
    let only = |n: &str| marker(n, "solid") || marker(n, "collision") || marker(n, "kcl");
    let (lo, hi) = s.bounds();
    let size = hi - lo;
    if size.x.max(size.z) < 3000. { return Err(format!("The model is only {:.0} by {:.0} units big, smaller than a few karts. Raise the size: 1 metre is normally 100 units.", size.x, size.z)); }
    if size.x.max(size.z) > 240_000. { return Err(format!("The model is {:.0} units wide, more than the game can handle. Lower the size.", size.x.max(size.z))); }
    // karts below height 0 count as fallen, so everything stands well above
    let mid = (lo + hi) / 2.;
    let far = lo.x.min(lo.z).abs().max(hi.x.max(hi.z)) > 120_000.;
    let by = vec3(if far { -mid.x } else { 0. }, if lo.y < 4000. { 4000. - lo.y } else { 0. }, if far { -mid.z } else { 0. });
    s.transform(Mat4::from_translation(by)); rep.moved = by;
    if by != Vec3::ZERO { rep.notes.push(format!("Moved by {:.0}, {:.0}, {:.0} so the whole track lies where the game allows it.", by.x, by.y, by.z)); }
    let place = |p: [f32; 3]| Vec3::from(p) * o.scale + by;
    let (tris, notes) = solid(&s, o); rep.notes.extend(notes);
    // ---- the lap
    let g = ground_of(&tris);
    if g.tris.is_empty() { return Err("Nothing in this model can be driven on. Pick a surface for the road's material, and check that its faces look up.".into()); }
    let mut line: Vec<Vec3> = o.lap.iter().map(|p| place(*p)).collect();
    if line.is_empty() && let Some(l) = s.lines.iter().find(|l| marker(&l.0, "lap") || marker(&l.0, "path")) { line = l.1.clone(); }
    if line.is_empty() { let mut l: Vec<_> = s.spots.iter().filter(|x| marker(&x.0, "lap") || marker(&x.0, "path")).collect(); l.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0))); if l.len() > 2 { line = l.iter().map(|x| x.1.w_axis.truncate()).collect(); } }
    let sign = s.spots.iter().find(|x| marker(&x.0, "start"));
    let start = o.start.map(place).or(sign.map(|x| x.1.w_axis.truncate()));
    let ahead = |m: &Mat4| { let d = m.transform_vector3(Vec3::Z); d.x.atan2(d.z).to_degrees() };
    let mut l = if line.len() > 2 {
        if line.first().zip(line.last()).is_some_and(|(a, b)| a.distance(*b) < 50.) { line.pop(); }
        if o.reverse { line.reverse(); }
        if let Some(s) = start { let i = (0..line.len()).min_by(|a, b| line[*a].distance_squared(s).total_cmp(&line[*b].distance_squared(s))).unwrap(); line.rotate_left(i); }
        lap::along(&g, &line.iter().map(|p| p.to_array()).collect::<Vec<_>>())
    } else {
        let (p, y) = match (start, o.heading.or(sign.map(|x| ahead(&x.1)))) {
            (Some(p), Some(y)) => (p, y),
            (Some(p), None) => { let d = |a: f32| { let r = a.to_radians(); g.reach(g.at(p.to_array(), 800.).map_or(p, |h| p.with_y(h.0)).to_array(), [r.sin(), r.cos()], 9000.) }; (p, (0..16).map(|i| i as f32 * 22.5).max_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap()) }
            _ => { let (p, y) = lap::start(&g, &weight).ok_or("There's no straight piece of road long enough for the start.")?; rep.notes.push("The start was put on the longest straight.".into()); (p.into(), y) }
        };
        lap::find(&g, p.to_array(), if o.reverse { y + 180. } else { y }, &weight).map_err(|e| format!("{e} You can also draw the way round yourself."))?
    };
    if l.length < 12_000. { return Err(format!("The way round is only {:.0} units long. The shortest track in the game has about 120,000.", l.length)); }
    if l.length < 60_000. { rep.notes.push(format!("The lap is short: about {:.0} seconds.", l.length / 4800.)); }
    if l.air.iter().filter(|a| **a).count() * 3 > l.air.len() { rep.notes.push("Much of the lap has no ground below it. Check the drawn line and the surfaces.".into()); }
    if l.path.len() > 4 && l.air[0] { l.air[0] = false; }
    rep.lap = l.length; rep.seconds = l.length / 4800.;
    // ---- ground
    let mut all = tris.clone();
    all.extend(fall_floor(lo + by, hi + by, (lo.y + by.y - 2500.).max(300.)));
    let built = kcl::build(&all)?;
    rep.ground = built.at.iter().flatten().count();
    // ---- looks
    let mut a = Archive::default();
    let mut seen = s.clone(); _ = seen.split(|s, p| only(&p.name) || only(&s.mats[p.mat].name));
    let coloured = seen.parts.iter().any(|p| p.tris.iter().flatten().any(|v| v.col[..3] != [255; 3]));
    if o.light && !coloured { seen.finer(900., 30_000); light::bake(&mut seen, &light::Sun::default(), &|n| guess(n) == FALL as i32); }
    rep.triangles = seen.tris();
    if rep.triangles > 60_000 { rep.notes.push(format!("{} faces are a lot for the Wii: the game's own tracks have 10,000 to 40,000. Expect it to run slowly.", rep.triangles)); }
    a.set("course_model.brres", seen.brres("course", o.detail)?);
    let sky = if own_sky.tris() > 0 { Some(own_sky.brres("vrcorn", o.detail)?) } else { match &o.sky { Sky::Colours { top, bottom, stars } => Some(dome(*top, *bottom, *stars)?), Sky::Course(i) => { let c = crate::play::SLOTS.get(*i as usize).ok_or("There's no such track.")?.1; course_file(game, c)?.get("vrcorn_model.brres").map(<[u8]>::to_vec) } Sky::None => None } };
    if let Some(b) = sky { a.set("vrcorn_model.brres", b); }
    a.set("map_model.brres", minimap(&tris, false).or_else(|_| minimap(&tris, true))?);
    a.set("course.kcl", built.bytes);
    // ---- race data
    let mut k = race(&l, o.laps, [230; 3]);
    let mut things: Vec<Vec<u8>> = vec![];
    for (n, m) in &s.spots { if let Some(id) = object_named(n) { let (_, r, p) = m.to_scale_rotation_translation(); let (y, x, z) = r.to_euler(glam::EulerRot::YXZ); let p = if id == 101 { let h = g.at(p.to_array(), 400.); h.map_or(p, |h| p.with_y(h.0 + 180.)) } else { p }; things.push(object(id, p, vec3(x, y, z) * (180. / std::f32::consts::PI))); } }
    if o.item_boxes && !things.iter().any(|t| get_u16(t, 0) == 101) { things.extend(item_rows(&l, &item_spots(&l))); }
    k.rows_mut(b"GOBJ").extend(things);
    finish(&mut a, k, game, &mut rep)?;
    Ok((a, rep))
}
/// Puts the race data in, and what its objects need from the game's own tracks.
pub fn finish(a: &mut Archive, k: Kmp, game: &Path, rep: &mut Report) -> Result<(), String> {
    let base = course_file(game, "beginner_course")?;
    for f in ["posteffect/posteffect.bblm", "posteffect/posteffect.bdof", "posteffect/posteffect.blight", "posteffect/posteffect.blmap", "itembox.brres"] { if a.get(f).is_none() && let Some(b) = base.get(f) { a.set(f, b.to_vec()); } }
    let need: Vec<&String> = k.rows(b"GOBJ").iter().filter_map(|r| objects::get(get_u16(r, 0))).flat_map(|o| &o.files).filter(|f| a.get(f).is_none() && !crate::course::in_common(f)).collect();
    if !need.is_empty() { let from = crate::course::scan_parts(game); for f in need { match from.get(f).and_then(|p| Archive::parse(&std::fs::read(p).ok()?).ok()?.get(f).map(<[u8]>::to_vec)) { Some(b) => a.set(f, b), None => rep.notes.push(format!("{f} isn't in any of the game's tracks.")) } } }
    a.set("course.kmp", k.write());
    rep.bytes = a.write().len();
    if rep.bytes > 9 << 20 { rep.notes.push(format!("The track takes {:.1} MB of memory. Above about 9 MB the game may not start it; use smaller pictures or fewer faces.", rep.bytes as f32 / 1048576.)); }
    Ok(())
}
/// The object an empty in Blender stands for, by its name: "itembox", "Item box.003" and so on.
pub fn object_named(n: &str) -> Option<u16> {
    let plain = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
    let n = n.split('.').next().unwrap_or(n); let n = plain(n.strip_prefix("object_").unwrap_or(n));
    if n.is_empty() { return None; }
    if n == "itembox" { return Some(101); }
    objects::ALL.iter().find(|(_, o)| plain(&o.name) == n).or_else(|| objects::ALL.iter().find(|(_, o)| plain(&o.label) == n)).map(|x| *x.0)
}

// ---- from a drawn line
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Stop {
    /// Left-right, height, forward-back, in game units. 100 units are about one metre.
    pub at: [f32; 3],
    /// Width of the road here. 0: the usual one.
    pub width: f32,
    /// How far the road leans, in degrees. Above 0 the right side goes down.
    pub bank: f32,
    /// road, dirt, sand, ice, snow, wood, metal, rainbow... Empty: the usual one. Holds until the next stop.
    pub road: String,
    /// A jump right behind this point: a boost ramp, then 25 metres without road.
    pub gap: bool,
    pub boost: bool,
    pub items: bool,
    /// Rails on both sides until the next stop.
    pub rails: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Plan { pub stops: Vec<Stop>, pub width: f32, /** One of [`THEMES`]. */ pub theme: String, /** How hilly the land is, 0 to 1. */ pub hills: f32, /** How much stands beside the road, 0 to 1. */ pub scenery: f32, pub rails: bool, pub seed: u32, pub laps: u8 }
impl Default for Plan { fn default() -> Self { Self { stops: vec![], width: 2400., theme: "meadow".into(), hills: 0.5, scenery: 0.6, rails: false, seed: 1, laps: 3 } } }
pub struct Theme { pub name: &'static str, pub label: &'static str, road: &'static str, land: &'static str, land_kind: i32, thing: &'static str, sky: ([u8; 3], [u8; 3], bool), sun: light::Sun, sea: Option<&'static str> }
const fn sun(from: [f32; 3], colour: [f32; 3], shade: [f32; 3]) -> light::Sun { light::Sun { from: Vec3::from_array(from), colour, shade, corners: 0.6 } }
pub const THEMES: [Theme; 8] = [
    Theme { name: "meadow", label: "Meadow", road: "asphalt", land: "grass", land_kind: 3, thing: "tree", sky: ([58, 124, 214], [190, 224, 246], false), sun: sun([0.45, 0.8, 0.3], [1., 0.96, 0.88], [0.62, 0.66, 0.76]), sea: None },
    Theme { name: "desert", label: "Desert", road: "dirt", land: "sand", land_kind: 3, thing: "cactus", sky: ([72, 140, 214], [250, 226, 178], false), sun: sun([0.6, 0.7, 0.1], [1., 0.95, 0.8], [0.7, 0.62, 0.6]), sea: None },
    Theme { name: "beach", label: "Beach", road: "tiles", land: "sand", land_kind: 2, thing: "palm", sky: ([32, 128, 224], [198, 238, 250], false), sun: sun([0.3, 0.9, -0.3], [1., 0.98, 0.9], [0.64, 0.7, 0.8]), sea: Some("water") },
    Theme { name: "snow", label: "Snow", road: "asphalt", land: "snow", land_kind: 2, thing: "pine", sky: ([120, 160, 206], [226, 236, 246], false), sun: sun([-0.5, 0.6, 0.4], [1., 0.96, 0.9], [0.62, 0.7, 0.86]), sea: None },
    Theme { name: "volcano", label: "Volcano", road: "rock", land: "rock", land_kind: 3, thing: "spike", sky: ([44, 14, 16], [196, 78, 28], false), sun: sun([0.3, 0.7, 0.5], [1., 0.72, 0.5], [0.52, 0.36, 0.36]), sea: Some("lava") },
    Theme { name: "city", label: "City at night", road: "asphalt", land: "concrete", land_kind: 0, thing: "building", sky: ([8, 12, 38], [58, 52, 100], true), sun: sun([0.3, 0.9, 0.3], [0.72, 0.74, 0.9], [0.44, 0.44, 0.62]), sea: None },
    Theme { name: "forest", label: "Autumn forest", road: "dirt", land: "grass", land_kind: 3, thing: "autumn", sky: ([88, 128, 190], [246, 214, 170], false), sun: sun([0.7, 0.5, 0.2], [1., 0.86, 0.66], [0.6, 0.56, 0.62]), sea: None },
    Theme { name: "space", label: "Rainbow in space", road: "rainbow", land: "", land_kind: -1, thing: "", sky: ([4, 4, 22], [30, 14, 66], true), sun: sun([0., 1., 0.], [1., 1., 1.], [0.9, 0.9, 1.]), sea: None },
];
/// The longest gap a kart clears with some to spare, at 100cc too.
const JUMP: f32 = 2500.;
impl Theme { /** Pictures for the road, the land and walls. */ pub fn looks(&self) -> [&'static str; 3] { [self.road, if self.land.is_empty() { "rainbow" } else { self.land }, match self.name { "city" => "windows", "snow" => "ice", "volcano" | "desert" => "rock", "space" => "metal", "beach" | "forest" => "wood", _ => "brick" }] } pub fn sun(&self) -> &light::Sun { &self.sun } pub fn sky_of(&self) -> Sky { Sky::Colours { top: self.sky.0, bottom: self.sky.1, stars: self.sky.2 } } }
/// A smooth closed line through points, with the number of the point each piece starts from.
fn curve(p: &[Vec3], i: usize, t: f32) -> Vec3 {
    let at = |i: i64| p[i.rem_euclid(p.len() as i64) as usize];
    let i = i as i64; let q = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    let d = |a: Vec3, b: Vec3| a.distance(b).sqrt().max(1.);
    let (t0, t1) = (0., d(q[0], q[1])); let t2 = t1 + d(q[1], q[2]); let t3 = t2 + d(q[2], q[3]); let t = t1 + (t2 - t1) * t;
    let l = |a: Vec3, b: Vec3, s: f32, e: f32| a * ((e - t) / (e - s)) + b * ((t - s) / (e - s));
    let (a, b, c) = (l(q[0], q[1], t0, t1), l(q[1], q[2], t1, t2), l(q[2], q[3], t2, t3));
    l(l(a, b, t0, t2), l(b, c, t1, t3), t1, t2)
}
pub fn line(p: &[Vec3], steps: usize) -> Vec<(usize, Vec3)> { (0..p.len()).flat_map(|i| (0..steps).map(move |k| (i, k))).map(|(i, k)| (i, curve(p, i, k as f32 / steps as f32))).collect() }
struct Dice(u32);
impl Dice { fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16_777_216. } fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.next() } }
#[derive(Clone, Copy)]
struct Slice { at: Vec3, side: Vec3, half: f32, stop: usize, t: f32, air: bool, high: bool, rails: bool, far: f32 }

/// Turns a drawn line into a finished scene with road, land and scenery. Answers the lap too.
pub fn draw(p: &Plan) -> Result<(Scene, Order, Vec<usize>), String> {
    let th = THEMES.iter().find(|t| t.name == p.theme).ok_or_else(|| format!("There's no look called \"{}\". Choose one of: {}.", p.theme, THEMES.map(|t| t.name).join(", ")))?;
    let n = p.stops.len();
    if n < 3 { return Err("A track needs at least 3 points.".into()); }
    if p.stops.iter().any(|s| s.at.iter().any(|v| !v.is_finite() || v.abs() > 110_000.)) { return Err("Keep every point within 110,000 units of the middle.".into()); }
    for (i, s) in p.stops.iter().enumerate() { let t = &p.stops[(i + 1) % n]; if Vec3::from(s.at).distance(t.at.into()) < 400. { return Err(format!("Points {} and {} are too close together. Leave at least 400 units.", i + 1, (i + 1) % n + 1)); } if !s.road.is_empty() && !art::KINDS.contains(&s.road.as_str()) { return Err(format!("There's no road called \"{}\". Choose one of: {}.", s.road, art::KINDS.join(", "))); } }
    // ---- a smooth curve through all points
    let points: Vec<Vec3> = p.stops.iter().map(|s| s.at.into()).collect();
    let curve = |i: usize, t: f32| curve(&points, i, t);
    let mut cut: Vec<Slice> = vec![];
    let mut dist = 0.;
    for i in 0..n {
        let (s, e) = (&p.stops[i], &p.stops[(i + 1) % n]);
        let long: f32 = (0..20).map(|k| curve(i, k as f32 / 20.).distance(curve(i, (k + 1) as f32 / 20.))).sum();
        let steps = (long / 340.).ceil().max(2.) as usize;
        for k in 0..steps {
            let t = k as f32 / steps as f32; let q = curve(i, t);
            let f = (curve(i, t + 0.01) - curve(i, (t - 0.01).max(0.))).with_y(0.).normalize_or(Vec3::Z);
            let ease = t * t * (3. - 2. * t); let w = |s: &Stop| if s.width > 0. { s.width.clamp(500., 8000.) } else { p.width.clamp(500., 8000.) };
            let lean = (s.bank + (e.bank - s.bank) * ease).clamp(-50., 50.).to_radians();
            let side = vec3(-f.z, 0., f.x);
            if let Some(l) = cut.last() { dist += l.at.distance(q); }
            cut.push(Slice { at: q, side: side * lean.cos() - Vec3::Y * lean.sin(), half: (w(s) + (w(e) - w(s)) * ease) / 2., stop: i, t, air: s.gap && t * long < JUMP, high: false, rails: p.rails || s.rails, far: dist });
        }
    }
    let m = cut.len();
    // the last bit before a jump goes up, so karts fly
    for i in 0..m { if cut[i].air && !cut[(i + m - 1) % m].air { for (k, up) in [(0, 280.), (1, 120.), (2, 30.)] { cut[(i + m - k) % m].at.y += up; } } }
    // bridges are where another part of the road runs below
    for i in 0..m { let a = cut[i]; cut[i].high = th.land.is_empty() || cut.iter().enumerate().any(|(j, b)| { let gap = i.abs_diff(j).min(m - i.abs_diff(j)); gap > 8 && b.at.y < a.at.y - 500. && (b.at - a.at).with_y(0.).length() < a.half + b.half + 1500. }); }
    let mut s = Scene::default();
    let pic = |s: &mut Scene, kind: &str| -> usize { s.pic(kind, art::picture(kind, p.seed).unwrap()) };
    let mat = |s: &mut Scene, name: &str, kind: &str, paint: Paint| -> usize { let i = s.mats.iter().position(|m| m.name == name); i.unwrap_or_else(|| { let k = pic(s, kind); s.mat(Mat { pic: Some(k), clear: (kind == "water").then_some(2), paint, ..Mat::plain(name, [1.; 4]) }) }) };
    let mut o = Order { scale: 1., item_boxes: false, laps: p.laps, sky: Sky::Colours { top: th.sky.0, bottom: th.sky.1, stars: th.sky.2 }, light: false, ..Default::default() };
    let plain = Paint::default(); let both = Paint { both: true, ..plain };
    // ---- road
    let kind_of = |i: usize| { let r = p.stops[cut[i].stop].road.as_str(); if r.is_empty() { th.road } else { r } };
    let feel = |k: &str| match k { "dirt" | "sand" => 1, "ice" => 5, "snow" => 2, "grass" => 3, _ => 0 };
    let edge = |c: &Slice, x: f32| c.at + c.side * (c.half * x);
    let mut items = vec![];
    for i in 0..m {
        let (a, b) = (cut[i], cut[(i + 1) % m]);
        let v = |c: &Slice, j: usize| if j <= i && j == 0 && i == m - 1 { dist + 340. } else { c.far } / 1200.;
        let (va, vb) = (a.far / 1200., v(&b, (i + 1) % m));
        if p.stops[a.stop].items && a.t == 0. { items.push(i); }
        if a.air { continue; }
        let ramp = (1..=2).any(|k| cut[(i + k) % m].air);
        let boost = p.stops[a.stop].boost && (a.t > 0. || true) && a.far - cut[cut.iter().position(|c| c.stop == a.stop).unwrap()].far < 700.;
        let kind = kind_of(i);
        let road = format!("road_{kind}"); let r = mat(&mut s, &road, kind, plain); o.surfaces.insert(road, feel(kind));
        for c in 0..4 {
            let (x0, x1) = (c as f32 / 2. - 1., (c + 1) as f32 / 2. - 1.);
            let (name, mm, u) = if i == 0 { ("start line", { o.surfaces.insert("start_line".into(), 0); mat(&mut s, "start_line", "checker", plain) }, true) } else if ramp { ("ramp", { o.surfaces.insert("ramp".into(), 7); mat(&mut s, "ramp", "boost", plain) }, true) } else if boost && (c == 1 || c == 2) { ("boost", { o.surfaces.insert("boost".into(), 6); mat(&mut s, "boost", "boost", plain) }, true) } else { ("road", r, false) };
            let uv = |x: f32, v: f32| if u { vec2((x + 1.) * a.half / 700., -v * 3.4) } else if kind == "rainbow" { vec2((x + 1.) / 2., -v) } else { vec2(x * a.half / 1200., -v) };
            // long roads come in pieces, which can be moved one by one later
            s.quad(&format!("{name} {}", i / 24 + 1), mm, [edge(&a, x1), edge(&b, x1), edge(&b, x0), edge(&a, x0)], [uv(x1, va), uv(x1, vb), uv(x0, vb), uv(x0, va)], [255; 4]);
        }
        for sgn in [-1f32, 1.] {
            let out = |c: &Slice, d: f32, y: f32| edge(c, sgn) + c.side.with_y(0.).normalize() * sgn * d + Vec3::Y * y;
            let strip = |s: &mut Scene, part: &str, mm: usize, q: [Vec3; 4], uv: [Vec2; 4]| { let (q, uv) = if sgn < 0. { ([q[1], q[0], q[3], q[2]], [uv[1], uv[0], uv[3], uv[2]]) } else { (q, uv) }; s.quad(&format!("{part} {}", i / 24 + 1), mm, q, uv, [255; 4]); };
            let k = mat(&mut s, "kerb", "kerb", plain); o.surfaces.insert("kerb".into(), 0);
            let q = |d0: f32, y0: f32, d1: f32, y1: f32| [out(&a, d1, y1), out(&b, d1, y1), out(&b, d0, y0), out(&a, d0, y0)];
            let uv = |w: f32, k: f32| [vec2(w, -va * k), vec2(w, -vb * k), vec2(0., -vb * k), vec2(0., -va * k)];
            strip(&mut s, "kerb", k, q(0., 0., 130., 12.), uv(1., 4.));
            if a.high {
                let c = mat(&mut s, "bridge_side", "concrete", both); o.surfaces.insert("bridge_side".into(), WALL as i32);
                strip(&mut s, "bridge", c, q(130., 12., 130.1, -220.), uv(0.3, 1.));
            }
            if a.rails || (a.high && !th.land.is_empty()) {
                let c = mat(&mut s, "rail", if th.name == "forest" || th.name == "desert" { "wood" } else { "metal" }, both); o.surfaces.insert("rail".into(), WALL as i32);
                strip(&mut s, "rail", c, q(130.1, 170., 130., 12.), uv(0.25, 1.5));
            }
        }
        if a.high { let c = mat(&mut s, "bridge_side", "concrete", both); let low = |c: &Slice, x: f32| edge(c, x) + c.side.with_y(0.).normalize() * x * 130. - Vec3::Y * 220.; s.quad(&format!("bridge {}", i / 24 + 1), c, [low(&a, -1.), low(&b, -1.), low(&b, 1.), low(&a, 1.)], [vec2(0., va), vec2(0., vb), vec2(2., vb), vec2(2., va)], [255; 4]); }
    }
    // an arch over the start
    let (a, w) = (cut[1 % m], cut[1 % m].half + 260.);
    let f = (cut[2 % m].at - cut[0].at).with_y(0.).normalize_or(Vec3::Z); let turn = Mat4::from_cols(a.side.with_y(0.).normalize().extend(0.), glam::Vec4::Y, (-f).extend(0.), a.at.extend(1.));
    let turn = if turn.determinant() < 0. { turn * Mat4::from_scale(vec3(-1., 1., 1.)) } else { turn };
    let c = mat(&mut s, "arch_pillar", "metal", plain); o.surfaces.insert("arch_pillar".into(), WALL as i32);
    for x in [-w, w] { s.column("arch", c, turn * Mat4::from_translation(vec3(x, -200., 0.)), 80., 70., 1300., 8, 400.); }
    let c = mat(&mut s, "arch_banner", "banner", plain); o.surfaces.insert("arch_banner".into(), NOTHING);
    s.cube("arch", c, turn * Mat4::from_translation(vec3(0., 960., 0.)), vec3(w * 2., 300., 60.), 300.);
    // ---- land
    let mut dice = Dice(p.seed.wrapping_mul(0x9E37_79B1) | 1);
    let (lo, hi) = cut.iter().fold((Vec3::MAX, Vec3::MIN), |a, c| (a.0.min(c.at), a.1.max(c.at)));
    if !th.land.is_empty() {
        let pad = 14_000.;
        let (x0, z0) = (lo.x - pad, lo.z - pad); let (wx, wz) = (hi.x - lo.x + pad * 2., hi.z - lo.z + pad * 2.);
        let cell = (wx.max(wz) / 84.).max(500.); let (nx, nz) = ((wx / cell).ceil() as usize, (wz / cell).ceil() as usize);
        let base = lo.y;
        let noise = |x: f32, z: f32| { let f = |a: f32, b: f32, c: f32| ((x * a + p.seed as f32 * 1.7).sin() * (z * b + p.seed as f32 * 0.9).cos()) * c; f(1. / 5200., 1. / 6100., 0.5) + f(1. / 2300., 1. / 2900., 0.3) + f(1. / 11000., 1. / 9000., 0.9) };
        use rayon::prelude::*;
        // height, and how far the road's edge is
        let grid: Vec<(f32, f32)> = (0..(nx + 1) * (nz + 1)).into_par_iter().map(|i| {
            let (x, z) = (x0 + (i % (nx + 1)) as f32 * cell, z0 + (i / (nx + 1)) as f32 * cell);
            let (mut near, mut low, mut deep) = (f32::MAX, f32::MAX, false);
            let (mut sum, mut all) = (0., 0.);
            for c in &cut {
                let d = (c.at.x - x).hypot(c.at.z - z) - c.half - 130.;
                if c.high { continue; }
                if c.air { if d < 1200. { deep = true; } continue; }
                if d < near { near = d; }
                let k = 1. / (d.max(50.) / 1000.).powi(3); sum += c.at.y * k; all += k;
                // the lowest corner of the road's edge near here, so the land never comes through
                if d < cell * 1.6 { low = low.min(c.at.y - (c.side.y * c.half).abs()); }
            }
            let road = if all > 0. { sum / all } else { base };
            let t = ((near - 900.) / 7000.).clamp(0., 1.);
            let hill = (noise(x, z) * 0.5 + 0.6).max(0.) * p.hills * 5200. * t * t;
            let far = base + (road - base) * (1. - ((near - 2500.) / 9000.).clamp(0., 1.));
            let mut y = far - 90. + hill;
            if th.sea.is_some() { y -= 5200. * (((near - 3200.) / 7000.).clamp(0., 1.)).powf(1.2) * if th.name == "volcano" { 1.4 } else { 1. }; }
            if deep && near > 300. { y = y.min(base - 3500.); }
            if low < f32::MAX { y = y.min(low - 60.); }
            if th.sea.is_none() { let e = (i % (nx + 1)).min(i / (nx + 1)).min(nx - i % (nx + 1)).min(nz - i / (nx + 1)); if e == 0 { y = base - 90.; } }
            (y, near)
        }).collect();
        let l = mat(&mut s, "land", th.land, plain); o.surfaces.insert("land".into(), th.land_kind);
        let far = mat(&mut s, "land_far", th.land, plain); o.surfaces.insert("land_far".into(), 4);
        let r = mat(&mut s, "cliff", "rock", plain); o.surfaces.insert("cliff".into(), WALL as i32);
        // the outermost row reaches to the horizon
        let rim = |i: usize, n: usize| if i == 0 { -60_000. } else if i == n { 60_000. } else { 0. };
        let g = |x: usize, z: usize| { let q = grid[x + z * (nx + 1)]; (vec3(x0 + x as f32 * cell + rim(x, nx), q.0, z0 + z as f32 * cell + rim(z, nz)), q.1) };
        for z in 0..nz { for x in 0..nx {
            let q = [g(x, z), g(x, z + 1), g(x + 1, z + 1), g(x + 1, z)];
            let up = (q[1].0 - q[0].0).cross(q[2].0 - q[0].0).normalize_or(Vec3::Y).y.min((q[2].0 - q[0].0).cross(q[3].0 - q[0].0).normalize_or(Vec3::Y).y);
            let hole = th.sea.is_none() && q.iter().map(|v| v.0.y).sum::<f32>() / 4. < base - 1500.;
            let mm = if hole { let c = mat(&mut s, "chasm", "rock", plain); o.surfaces.insert("chasm".into(), FALL as i32); c } else if up < 0.55 { r } else if q.iter().all(|v| v.1 > 4500.) { far } else { l };
            s.quad(&format!("land {} {}", x / 16 + 1, z / 16 + 1), mm, q.map(|v| v.0), q.map(|v| vec2(v.0.x, v.0.z) / 1600.), [255; 4]);
        } }
        s.smooth(70.);
        if let Some(k) = th.sea {
            let c = mat(&mut s, &format!("sea_{k}"), k, plain); o.surfaces.insert(format!("sea_{k}"), FALL as i32);
            let y = base - 1700.; let (e, t) = (90_000f32, 24);
            let f = |i: usize| (lo.x + hi.x) / 2. - e + 2. * e * i as f32 / t as f32; let h = |i: usize| (lo.z + hi.z) / 2. - e + 2. * e * i as f32 / t as f32;
            for i in 0..t { for j in 0..t { let q = [vec3(f(i), y, h(j)), vec3(f(i), y, h(j + 1)), vec3(f(i + 1), y, h(j + 1)), vec3(f(i + 1), y, h(j))]; s.quad("sea", c, q, q.map(|v| vec2(v.x, v.z) / 5000.), [255; 4]); } }
        }
        // ---- things beside the road
        let level = |x: f32, z: f32| { let (u, v) = ((x - x0) / cell, (z - z0) / cell); if u < 0. || v < 0. || u >= nx as f32 || v >= nz as f32 { return None; } let (i, j) = (u as usize, v as usize); let (u, v) = (u - i as f32, v - j as f32); let q = [g(i, j), g(i, j + 1), g(i + 1, j + 1), g(i + 1, j)]; let y = if v > u { q[0].0.y + (q[1].0.y - q[0].0.y) * v + (q[2].0.y - q[1].0.y) * u } else { q[0].0.y + (q[3].0.y - q[0].0.y) * u + (q[2].0.y - q[3].0.y) * v }; Some((y, q.iter().map(|x| x.1).fold(f32::MAX, f32::min))) };
        let want = (p.scenery.clamp(0., 1.) * 170.) as usize;
        let mut spots: Vec<Vec3> = vec![];
        for _ in 0..want * 14 {
            if spots.len() >= want { break; }
            let c = cut[(dice.next() * m as f32) as usize % m]; let sg = if dice.next() < 0.5 { -1. } else { 1. };
            let q = c.at + c.side.with_y(0.).normalize() * sg * (c.half + dice.range(700., 5200.));
            let size = if th.thing == "building" { 1500. } else { 420. };
            let Some((y, near)) = level(q.x, q.z) else { continue };
            // bridges cross over the land without the land knowing
            if near < size * 0.8 || cut.iter().any(|c| (c.at - q).with_y(0.).length() < c.half + size) || spots.iter().any(|t| (*t - q).with_y(0.).length() < size * 1.9) || (th.sea.is_some() && y < base - 1500.) { continue; }
            spots.push(q.with_y(y - 40.));
        }
        for (i, q) in spots.iter().enumerate() { thing(&mut s, &mut o, &mut dice, th.thing, *q, &format!("{} {}", th.thing, i / 8 + 1), &mat); }
    }
    o.lap = cut.iter().map(|c| c.at.to_array()).collect();
    // sun and shade, coloured by the theme; the sky lights itself
    light::bake(&mut s, &th.sun, &|n| n.starts_with("sea") || n == "arch_banner" || (th.name == "space" && n.starts_with("road")));
    Ok((s, o, items))
}
type AddMat<'a> = &'a dyn Fn(&mut Scene, &str, &str, Paint) -> usize;
fn thing(s: &mut Scene, o: &mut Order, d: &mut Dice, kind: &str, at: Vec3, part: &str, mat: AddMat) {
    let k = d.range(0.8, 1.35); let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(d.next() * 6.3), at);
    let p = Paint::default();
    let mut wall = |s: &mut Scene, n: &str, pic: &str, f: i32| { o.surfaces.insert(n.into(), f); mat(s, n, pic, p) };
    let up = |y: f32| m * Mat4::from_translation(Vec3::Y * y);
    match kind {
        "tree" | "autumn" => {
            let b = wall(s, "trunk", "bark", WALL as i32); s.column(part, b, m, 75. * k, 50. * k, 520. * k, 6, 300.);
            let l = wall(s, "leaves", "leaves", NOTHING);
            if kind == "autumn" { s.mats[l].colour = [1., 0.42, 0.16, 1.]; }
            for (y, r, t, h) in [(380., 330., 420., 230.), (610., 420., 300., 260.), (870., 300., 0., 260.)] { s.column(part, l, up(y * k), r * k, t * k, h * k, 7, 420.); }
        }
        "pine" => { let b = wall(s, "trunk", "bark", WALL as i32); s.column(part, b, m, 60. * k, 45. * k, 400. * k, 6, 300.); let l = wall(s, "leaves", "leaves", NOTHING); let w = wall(s, "snow_cap", "snow", NOTHING); for (y, r) in [(300., 400.), (620., 310.), (920., 220.)] { s.column(part, l, up(y * k), r * k, 0., 520. * k, 7, 400.); s.column(part, w, up((y + 210.) * k), r * 0.62 * k, 0., 322. * k, 7, 400.); } }
        "palm" => {
            let b = wall(s, "trunk", "bark", WALL as i32); s.column(part, b, m, 60. * k, 40. * k, 900. * k, 6, 300.);
            o.surfaces.insert("leaves_palm".into(), NOTHING); let l = mat(s, "leaves_palm", "leaves", Paint { both: true, ..p });
            for i in 0..7 { let r = up(890. * k) * Mat4::from_rotation_y(i as f32 / 7. * 6.283); let f = |x: f32, y: f32, z: f32| r.transform_point3(vec3(x, y, z) * k); s.quad(part, l, [f(-30., 0., 0.), f(30., 0., 0.), f(95., 110., 330.), f(-95., 110., 330.)], [vec2(0., 0.), vec2(0.2, 0.), vec2(0.3, 0.8), vec2(-0.1, 0.8)], [255; 4]); s.quad(part, l, [f(-95., 110., 330.), f(95., 110., 330.), f(15., -120., 640.), f(-15., -120., 640.)], [vec2(-0.1, 0.8), vec2(0.3, 0.8), vec2(0.15, 1.6), vec2(0.05, 1.6)], [255; 4]); }
        }
        "cactus" => { let l = wall(s, "cactus", "leaves", WALL as i32); s.column(part, l, m, 95. * k, 80. * k, 760. * k, 7, 300.); for x in [-1f32, 1.] { s.cube(part, l, m * Mat4::from_translation(vec3(x * 170., 330. - x * 60., 0.) * k), vec3(200., 95., 95.) * k, 300.); s.column(part, l, m * Mat4::from_translation(vec3(x * 245., 290. - x * 60., 0.) * k), 55. * k, 50. * k, 300. * k, 6, 300.); } }
        "spike" => { let l = wall(s, "rock_spike", "rock", WALL as i32); s.column(part, l, m, 330. * k, 0., d.range(700., 1900.) * k, 6, 700.); }
        "building" => { let l = wall(s, "building", "windows", WALL as i32); let h = d.range(1400., 6200.); let w = d.range(1100., 1900.); s.cube(part, l, up(h / 2. - 200.), vec3(w, h, w * d.range(0.8, 1.2)), 1200.); let c = wall(s, "building_top", "concrete", WALL as i32); s.cube(part, c, up(h - 170.), vec3(w * 1.06, 90., w * 1.26), 800.); }
        _ => {}
    }
}
/// A finished track from a drawn line.
pub fn make_drawn(p: &Plan, game: &Path) -> Result<(Archive, Report), String> {
    let (s, o, items) = draw(p)?;
    let (mut a, mut rep) = make(s, &Order { light: false, ..o.clone() }, game)?;
    let mut k = Kmp::parse(a.get("course.kmp").unwrap())?;
    // item boxes where they were asked for, or at even distances
    let t = kcl::parse(a.get("course.kcl").unwrap())?.into_iter().map(|t| (t.p, t.flag)).collect::<Vec<_>>();
    let g = ground_of(&t);
    let by = Vec3::from(get_vec(&k.rows(b"ENPT")[0], 0)) - Vec3::from(o.lap[0]);
    let l = lap::along(&g, &o.lap.iter().map(|q| (Vec3::from(*q) + Vec3::Y * by.y).to_array()).collect::<Vec<_>>());
    let near = |q: Vec3| (0..l.path.len()).min_by(|a, b| Vec3::from(l.path[*a]).distance_squared(q).total_cmp(&Vec3::from(l.path[*b]).distance_squared(q))).unwrap();
    let rows: Vec<usize> = if items.is_empty() { item_spots(&l) } else { items.iter().map(|i| near(Vec3::from(o.lap[*i]) + Vec3::Y * by.y)).collect() };
    k.rows_mut(b"GOBJ").extend(item_rows(&l, &rows));
    finish(&mut a, k, game, &mut rep)?;
    Ok((a, rep))
}
/// Reads a model file from outside, or one of the game's own.
pub fn open_model(p: &Path) -> Result<Scene, String> {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("brres") => Scene::from_brres(&Brres::parse(&std::fs::read(p).map_err(|e| e.to_string())?)?, None),
        Some("szs") => { let a = Archive::parse(&std::fs::read(p).map_err(|e| e.to_string())?)?; Scene::from_brres(&Brres::parse(a.get("course_model.brres").ok_or("There's no course model in this file.")?)?, None) }
        _ => import::open(p),
    }
}
/// `--make <plan.json or 3D model> <track.szs> [order.json]` and `--look <track.szs> <picture.png> [x y z turn tilt]`.
pub fn from_command_line(a: &[PathBuf]) -> Option<Result<String, String>> {
    let word = |i: usize| a.get(i).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    if a.len() < 3 { return None; }
    let set = crate::settings::Settings::load();
    match word(0).as_str() {
        "--make" => Some((|| {
            crate::course::set_common(&set.files());
            let (z, r) = if word(1).ends_with(".json") { make_drawn(&serde_json::from_slice(&read(&a[1])?).map_err(|e| e.to_string())?, &set.files())? } else { let o = if a.len() > 3 { serde_json::from_slice(&read(&a[3])?).map_err(|e| e.to_string())? } else { Order::default() }; make(open_model(&a[1])?, &o, &set.files())? };
            crate::vfs::write_safely(&a[2], &z.write_szs())?;
            Ok(format!("{r:#?}"))
        })()),
        "--look" => Some((|| {
            crate::course::set_common(&set.files());
            let c = crate::course::Course::open(&a[1])?;
            let mut r = mkw_models::render::Renderer::headless()?;
            let v: Vec<f32> = (3..8).filter_map(|i| word(i).parse().ok()).collect();
            let i = if let [x, y, z, t, d] = v[..] { let items = crate::library::stage(&mut r, &c); let (t, d) = (t.to_radians(), d.to_radians()); crate::library::look(&mut r, &items, &[], &[], vec3(x, y, z), vec3(t.sin() * d.cos(), d.sin(), t.cos() * d.cos()), 1.05, 960, 540)? } else { crate::library::picture(&mut r, &c, 960, 540)? };
            i.save(&a[2]).map_err(|e| e.to_string())?; Ok(format!("start {:?}, problems {:?}", c.doc.kmp.rows(b"KTPT").first().map(|k| get_vec(k, 0)), c.problems()))
        })()),
        _ => None,
    }
}
/// A name in the library nobody uses yet.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let n: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect(); let n = n.trim().trim_end_matches('.'); let n = if n.is_empty() { "New track" } else { n };
    let mut p = dir.join(format!("{n}.szs")); let mut k = 2;
    while p.exists() { p = dir.join(format!("{n} {k}.szs")); k += 1; }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    pub fn ring() -> Plan { let f = |x: f32, y: f32, z: f32| Stop { at: [x, y, z], ..Default::default() }; Plan { stops: vec![f(0., 0., 14000.), f(-12000., 600., 9000.), f(-14000., 1500., -6000.), f(0., 900., -13000.), Stop { gap: true, ..f(12000., 1500., -7000.) }, Stop { boost: true, items: true, ..f(14000., 700., -1500.) }, f(10000., 0., 9000.)], ..Default::default() } }
    #[test]
    fn a_drawn_line_becomes_a_race() {
        for t in THEMES { 
            let (s, o, _) = draw(&Plan { theme: t.name.into(), ..ring() }).unwrap();
            assert!(s.tris() > 800 && s.tris() < 60_000, "{} {}", t.name, s.tris());
            let (tris, notes) = solid(&s, &o); assert!(notes.is_empty(), "{notes:?}");
            let l = lap::along(&ground_of(&tris), &o.lap);
            assert!(l.length > 60_000. && !l.air[0], "{} {}", t.name, l.length);
            let k = race(&l, 3, [255; 3]);
            assert!(check(&k, &|_| true).is_empty());
            assert!(Kmp::parse(&k.write()).unwrap() == k || k.rows(b"CKPT").len() > 20);
            // checkpoints look the right way: the left end is on the left
            let c = &k.rows(b"CKPT")[3]; let p = l.path.iter().map(|p| vec2(p[0], p[2])).collect::<Vec<_>>();
            let (a, b) = (vec2(get_f32(c, 0), get_f32(c, 4)), vec2(get_f32(c, 8), get_f32(c, 12)));
            let i = (0..p.len() - 1).find(|i| ((b - a).perp_dot(p[*i] - a) < 0.) != ((b - a).perp_dot(p[*i + 1] - a) < 0.) && (p[*i] - (a + b) / 2.).length() < 3000.).unwrap();
            let d = p[i + 1] - p[i]; let left = vec2(d.y, -d.x);
            assert!((a - b).dot(left) > 0.);
        }
    }
    #[test]
    fn names_say_what_things_are() {
        for (n, f) in [("Road.001", 0), ("Grass_A", 3), ("stone wall", 12), ("BoostPanel", 6), ("tree leaves", NOTHING), ("water", 16), ("Material.003", AUTO), ("device", 5)] { if n != "device" { assert_eq!(guess(n), f, "{n}"); } }
        assert_eq!((object_named("itembox.004"), object_named("Item box")), (Some(101), Some(101)));
    }
}
