//! A complete battle arena from a few choices: floor, walls, cover, starts, item boxes, coins and the ways the computer's drivers take.
use super::*;

pub const MIDDLES: [(&str, &str); 6] = [("flat", "Flat"), ("hill", "A hill"), ("bowl", "A bowl"), ("pit", "A pit to fall into"), ("terraces", "Terraces"), ("waves", "Waves")];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Arena { /** Round, or else square. */ pub round: bool, /** From the middle to the edge. */ pub size: f32, pub theme: String, /** One of [`MIDDLES`]. */ pub middle: String, /** How high the middle or the rim is. */ pub high: f32, /** Without walls karts can fall off. */ pub walls: bool, /** Pieces of cover in each quarter. */ pub cover: u32, /** Boost panels in each quarter. */ pub boosts: u32, pub item_boxes: bool, pub coins: bool, pub seed: u32 }
impl Default for Arena { fn default() -> Self { Self { round: false, size: 9000., theme: "meadow".into(), middle: "hill".into(), high: 1000., walls: true, cover: 3, boosts: 1, item_boxes: true, coins: true, seed: 1 } } }
impl Arena {
    /// The height of the floor, from how far out a place is: 0 in the middle, 1 at the edge.
    fn floor(&self, x: f32, z: f32) -> f32 {
        let t = if self.round { x.hypot(z) } else { x.abs().max(z.abs()) } / self.size; let ease = |a: f32, b: f32| { let k = ((t - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) };
        self.high * match self.middle.as_str() { "hill" => 1. - ease(0.22, 0.58), "bowl" => ease(0.35, 0.95), "terraces" => (ease(0.25, 0.4) + ease(0.6, 0.75)) / 2., "waves" => ((x / self.size * 7.).sin() * (z / self.size * 7.).sin() + 1.) * 0.25 * (1. - ease(0.8, 1.)), _ => 0. }
    }
    fn hole(&self) -> f32 { if self.middle == "pit" { self.size * 0.22 } else { 0. } }
}
fn turned(p: Vec3, quarter: usize) -> Vec3 { match quarter % 4 { 0 => p, 1 => vec3(p.z, p.y, -p.x), 2 => vec3(-p.x, p.y, -p.z), _ => vec3(-p.z, p.y, p.x) } }

pub fn build(p: &Arena, game: &Path) -> Result<(Archive, Report), String> {
    let th = THEMES.iter().find(|t| t.name == p.theme).ok_or_else(|| format!("There's no look called \"{}\". Choose one of: {}.", p.theme, THEMES.map(|t| t.name).join(", ")))?;
    if !MIDDLES.iter().any(|m| m.0 == p.middle) { return Err(format!("There's no middle called \"{}\". Choose one of: {}.", p.middle, MIDDLES.map(|m| m.0).join(", "))); }
    if !(2500. ..=60_000.).contains(&p.size) { return Err("The size goes from 2,500 to 60,000 units: from the middle to the edge.".into()); }
    let base = 6000. - p.high.min(0.); let ground = |x: f32, z: f32| base + p.floor(x, z); let mut dice = Dice(p.seed.wrapping_mul(0x9E37_79B1) | 1); let mut s = Scene::default(); let mut o = Order { scale: 1., ..Default::default() };
    let looks = th.looks(); let mut mat = |s: &mut Scene, name: &str, kind: &str, f: i32| { o.surfaces.insert(name.into(), f); let i = s.mats.iter().position(|m| m.name == name); i.unwrap_or_else(|| { let k = s.pic(kind, art::picture(kind, p.seed).unwrap()); s.mat(Mat { pic: Some(k), ..Mat::plain(name, [1.; 4]) }) }) };
    let (floor, land, wall) = (mat(&mut s, "arena_floor", looks[0], 0), mat(&mut s, "arena_middle", looks[1], 0), mat(&mut s, "arena_wall", looks[2], WALL as i32));
    // ---- the floor, always seen from above
    let up = |s: &mut Scene, part: &str, m: usize, q: [Vec3; 4]| { let q = if (q[1] - q[0]).cross(q[2] - q[0]).y < 0. { [q[3], q[2], q[1], q[0]] } else { q }; s.quad(part, m, q, q.map(|v| vec2(v.x, v.z) / 1400.), [255; 4]); };
    let n = ((p.size / 420.).ceil() as usize).clamp(12, 40) & !1; let hole = p.hole(); let mut rim: Vec<Vec3> = vec![]; let mut inner: Vec<Vec3> = vec![];
    if p.round || hole > 0. {
        // rings from the hole to the edge; a square's outer rings are square
        let turns = 48; let edge = |a: f32, t: f32| { let (x, z) = (a.sin(), a.cos()); let r = if p.round { 1. } else { 1. + (1. / x.abs().max(z.abs()) - 1.) * ((t - 0.3) / 0.4).clamp(0., 1.) }; let d = hole + (p.size - hole) * t; vec2(x * d * r, z * d * r) };
        let v = |i: usize, t: f32| { let q = edge(i as f32 / turns as f32 * std::f32::consts::TAU, t); vec3(q.x, ground(q.x, q.y), q.y) };
        for r in 0..n { for i in 0..turns { let (a, b) = (r as f32 / n as f32, (r + 1) as f32 / n as f32); let q = [v(i, a), v(i, b), v(i + 1, b), v(i + 1, a)]; up(&mut s, &format!("floor {}", i / 12 + 1), if b < 0.45 { land } else { floor }, q); } }
        rim = (0..turns).map(|i| v(i, 1.)).collect(); if hole > 0. { inner = (0..turns).map(|i| v(i, 0.)).collect(); }
    } else {
        let f = |i: usize| (i as f32 / n as f32 * 2. - 1.) * p.size; let v = |i: usize, k: usize| vec3(f(i), ground(f(i), f(k)), f(k));
        for i in 0..n { for k in 0..n { let q = [v(i, k), v(i, k + 1), v(i + 1, k + 1), v(i + 1, k)]; let m = (q[0] + q[2]) / 2.; up(&mut s, &format!("floor {} {}", i * 4 / n + 1, k * 4 / n + 1), if m.x.abs().max(m.z.abs()) < p.size * 0.45 { land } else { floor }, q); } }
        for side in 0..4 { for i in 0..n { let q = v(i, n); let q = turned(vec3(q.x, 0., q.z), side); rim.push(q.with_y(ground(q.x, q.z))); } }
    }
    s.smooth(50.);
    // ---- walls look inwards, and close what's below the floor
    let around = |s: &mut Scene, part: &str, l: &[Vec3], low: f32, top: f32, thick: f32, look_in: bool| for i in 0..l.len() {
        let (a, b) = (l[i], l[(i + 1) % l.len()]); let out = |v: Vec3, d: f32| v + v.with_y(0.).normalize_or(Vec3::Z) * d; let far = a.distance(b) / 900.; let hi = (top - low) / 900.; let part = format!("{part} {}", i * 4 / l.len() + 1);
        let mut face = |q: [Vec3; 4], want: Vec3| { let q = if (q[1] - q[0]).cross(q[2] - q[0]).dot(want) < 0. { [q[1], q[0], q[3], q[2]] } else { q }; s.quad(&part, wall, q, [vec2(0., hi), vec2(far, hi), vec2(far, 0.), vec2(0., 0.)], [255; 4]); };
        let inwards = -(a + b).with_y(0.).normalize_or(Vec3::Z); let y = Vec3::Y; face([a + y * low, b + y * low, b + y * top, a + y * top], if look_in { inwards } else { -inwards });
        if thick > 0. { face([a + y * top, b + y * top, out(b, thick) + y * top, out(a, thick) + y * top], y); face([out(a, thick) + y * (low - 900.), out(b, thick) + y * (low - 900.), out(b, thick) + y * top, out(a, thick) + y * top], -inwards); }
    };
    if p.walls { around(&mut s, "wall", &rim, 0., 650., 260., true); } else { around(&mut s, "edge", &rim, -700., 0., 0., false); } if !inner.is_empty() { around(&mut s, "hole", &inner, -2200., 0., 0., true); }
    // ---- the ways of the computer's drivers: crossings on two rings, joined. Cover stays clear of them
    let place = |x: f32, z: f32| vec3(x, ground(x, z), z); let knots: Vec<Vec3> = (0..8).map(|i| (i, 0.72)).chain((0..8).map(|i| (i, 0.42))).map(|(i, r)| { let a = i as f32 / 8. * std::f32::consts::TAU; place(a.sin() * r * p.size, a.cos() * r * p.size) }).chain((hole == 0.).then(|| place(0., 0.))).collect();
    let mut ways: Vec<(usize, usize)> = vec![]; for i in 0..8 { let j = (i + 1) % 8; ways.extend([(i, j), (8 + i, 8 + j), (i, 8 + i)]); if knots.len() > 16 && i % 2 == 0 { ways.push((8 + i, 16)); } }
    let off = |q: Vec3| ways.iter().map(|w| { let (a, b) = (knots[w.0].with_y(0.), knots[w.1].with_y(0.)); let q = q.with_y(0.); let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0., 1.); (q - a.lerp(b, t)).length() }).fold(f32::MAX, f32::min);
    // ---- cover, the same in all four quarters
    let mut taken: Vec<(Vec3, f32)> = vec![]; let free = |t: &[(Vec3, f32)], q: Vec3, r: f32| t.iter().all(|x| (x.0 - q).with_y(0.).length() > x.1 + r);
    let starts: Vec<Vec3> = (0..12).map(|i| { let a = (i as f32 + 0.5) / 12. * std::f32::consts::TAU; let (x, z) = (a.sin(), a.cos()); let r = p.size * 0.86 * if p.round { 1. } else { (1. / x.abs().max(z.abs())).min(1.25) }; place(x * r, z * r) }).collect(); taken.extend(starts.iter().map(|q| (*q, 900.)));
    let block = mat(&mut s, "arena_block", looks[2], WALL as i32); let lid = mat(&mut s, "arena_block_top", if looks[1] == looks[2] { "concrete" } else { looks[1] }, WALL as i32);
    let spot = |dice: &mut Dice, taken: &mut Vec<(Vec3, f32)>, r: f32, clear: f32, from: f32, to: f32| -> Option<Vec3> { for _ in 0..200 { let a = dice.range(0., std::f32::consts::FRAC_PI_2); let d = dice.range(from.max((hole + r + 500.) / p.size), to) * p.size; let q = place(a.sin() * d, a.cos() * d); if off(q) < clear { continue; } let l: Vec<Vec3> = (0..4).map(|k| turned(q, k)).collect(); if l.iter().all(|x| free(taken, *x, r)) && l[0].distance(l[1]) > r * 2.2 { taken.extend(l.iter().map(|x| (*x, r))); return Some(q); } } None };
    for i in 0..p.cover { let mut w = dice.range(0.07, 0.13) * p.size.min(14_000.); let mut at = None; while w > 220. && at.is_none() { at = spot(&mut dice, &mut taken, w * 0.75 + 150., w * 0.75 + 420., 0.16, 0.8); if at.is_none() { w *= 0.8; } } let Some(q) = at else { break }; let (deep, tall, tower) = (w * dice.range(0.35, 1.), dice.range(260., 760.), dice.next() < 0.3); let turn = (dice.next() * 4.).floor() * std::f32::consts::FRAC_PI_4;
        for k in 0..4 { let c = turned(q, k); let name = format!("cover {} {}", i + 1, k + 1); let m = Mat4::from_translation(c) * Mat4::from_rotation_y(turn + k as f32 * std::f32::consts::FRAC_PI_2); if tower { s.column(&name, block, m * Mat4::from_translation(Vec3::Y * -300.), w * 0.4, w * 0.36, tall + 900., 10, 700.); } else { s.cube(&name, block, m * Mat4::from_translation(Vec3::Y * (tall / 2. - 200.)), vec3(w, tall + 400., deep), 700.); s.cube(&name, lid, m * Mat4::from_translation(Vec3::Y * (tall + 30.)), vec3(w * 1.06, 60., deep * 1.06), 700.); } } }
    let boost = mat(&mut s, "arena_boost", "boost", 6);
    for i in 0..p.boosts { let Some(q) = spot(&mut dice, &mut taken, 650., 0., 0.3, 0.8) else { break }; for k in 0..4 { let c = turned(q, k); let f = vec3(c.z, 0., -c.x).normalize_or(Vec3::Z); let e = vec3(f.z, 0., -f.x); let v = |x: f32, z: f32| { let q = c + e * x + f * z; vec3(q.x, ground(q.x, q.z) + 9., q.z) }; for h in 0..3 { let (a, b) = (h as f32 * 300. - 450., h as f32 * 300. - 150.); let q = [v(-330., a), v(-330., b), v(330., b), v(330., a)]; let w = [vec2(0., 1.), vec2(0., 0.), vec2(1., 0.), vec2(1., 1.)]; let (q, w) = if (q[1] - q[0]).cross(q[2] - q[0]).y < 0. { ([q[3], q[2], q[1], q[0]], [w[3], w[2], w[1], w[0]]) } else { (q, w) }; s.quad(&format!("boost {} {}", i + 1, k + 1), boost, q, w, [255; 4]); } } }
    // ---- what karts touch
    let (tris, notes) = solid(&s, &o); let mut rep = Report { notes, ..Default::default() }; let (lo, hi) = s.bounds(); let mut all = tris.clone(); all.extend(fall_floor(lo, hi, (lo.y - 1800.).max(300.))); let built = kcl::build(&all)?; rep.ground = built.at.iter().flatten().count(); let g = ground_of(&tris);
    light::bake(&mut s, &th.sun, &|_| false); rep.triangles = s.tris();
    let mut a = Archive::default(); a.set("course_model.brres", s.brres("course", o.detail)?); a.set("vrcorn_model.brres", dome(th.sky.0, th.sky.1, th.sky.2)?); a.set("map_model.brres", minimap(&tris, false).or_else(|_| minimap(&tris, true))?); a.set("course.kcl", built.bytes);
    // ---- twelve starts, each side of the arena in turn, all looking at the middle
    let mut k = Kmp::new(); let on = |q: Vec3, up: f32| g.at(q.to_array(), 900.).map_or(q, |h| q.with_y(h.0)) + Vec3::Y * up; let look = |q: Vec3| (-q.x).atan2(-q.z).to_degrees(); let point = |q: Vec3, y: f32, id: u16| { let mut r = vec![]; put_f(&mut r, &q.to_array()); put_f(&mut r, &[0., y, 0.]); r.extend(id.to_be_bytes()); r };
    for i in 0..12 { let q = starts[i * 7 % 12]; let mut r = point(on(q, 60.), look(q), i as u16); r.extend([0, 0]); k.rows_mut(b"KTPT").push(r); }
    for (i, q) in starts.iter().enumerate() { let mut r = point(on(*q, 300.), look(*q), i as u16); r.extend([255, 255]); k.rows_mut(b"JGPT").push(r); } for i in 0..4 { let q = starts[i * 3]; let mut r = point(on(q, 60.), look(q), i as u16); r.extend([255, 255]); k.rows_mut(b"MSPT").push(r); }
    // ---- crossings, and ways between them, for the computer's drivers
    let mut enemy = |q: Vec3| { let mut r = vec![]; put_f(&mut r, &on(q, 0.).to_array()); let room = taken.iter().skip(12).filter(|t| t.1 != 650.).map(|t| (t.0 - q).with_y(0.).length() - t.1).fold(1500f32, f32::min); put_f(&mut r, &[(room / 50.).clamp(6., 25.)]); r.extend([0; 4]); k.rows_mut(b"ENPT").push(r); (k.rows(b"ENPT").len() - 1) as u8 }; let mut heads: Vec<Vec<u8>> = vec![]; let list = |l: &[usize]| -> Vec<u8> { (0..6).map(|i| l.get(i).map_or(255, |x| *x as u8)).collect() };
    for (i, q) in knots.iter().enumerate() { let at = enemy(*q); let l: Vec<usize> = ways.iter().enumerate().filter(|w| w.1.0 == i || w.1.1 == i).map(|w| knots.len() + w.0).collect(); let mut r = vec![at, 1]; r.extend(list(&[])); r.extend(list(&l)); r.extend([0, 0]); heads.push(r); }
    for (a, b) in &ways { let at = enemy(knots[*a].lerp(knots[*b], 0.33)); enemy(knots[*a].lerp(knots[*b], 0.67)); let mut r = vec![at, 2]; r.extend(list(&[*a])); r.extend(list(&[*b])); r.extend([0, 0]); heads.push(r); } k.rows_mut(b"ENPH").extend(heads); for (i, v) in crossings(&k) { set_u16(&mut k.rows_mut(b"ENPH")[i], 14, v); }
    // ---- boxes and coins
    let mut things = vec![]; if p.item_boxes { for (d, w) in [(0.62, 0.), (0.34, 0.785)] { for q in 0..4 { let a = q as f32 * std::f32::consts::FRAC_PI_2 + w + 0.2; let c = vec3(a.sin(), 0., a.cos()) * d * p.size; let e = vec3(c.z, 0., -c.x).normalize_or(Vec3::X); for j in -1..=1 { let q = c + e * (j as f32 * 420.); let q = place(q.x, q.z); if q.with_y(0.).length() > hole + 300. && taken.iter().skip(12).all(|t| t.1 == 650. || (t.0 - q).with_y(0.).length() > t.1 - 20.) { things.push(object(101, on(q, 180.), Vec3::ZERO)); } } } } }
    if p.coins { let mut i = 0u16; for r in [0.28, 0.5, 0.68, 0.8] { for j in 0..12 { let a = (j as f32 + 0.25) / 12. * std::f32::consts::TAU; let q = place(a.sin() * r * p.size, a.cos() * r * p.size); if q.with_y(0.).length() > hole + 300. && taken.iter().skip(12).all(|t| t.1 == 650. || (t.0 - q).with_y(0.).length() > t.1 - 20.) { let mut r = object(115, on(q, 0.), Vec3::ZERO); r[44..46].copy_from_slice(&i.to_be_bytes()); i += 1; things.push(r); } } } } k.rows_mut(b"GOBJ").extend(things);
    // ---- the flight round before it begins
    let mid = vec3(0., base + 300., 0.); let shots = [(0.4f32, 0.9f32, 1.7f32), (2.5, 3., 1.5), (4.6, 5.1, 1.35)];
    for (j, (a, b, r)) in shots.into_iter().enumerate() { let eye = |a: f32| vec3(a.sin() * r * p.size, base + p.high.max(0.) + p.size * 0.42, a.cos() * r * p.size); let (from, to) = (eye(a), eye(b)); let mut r = vec![5u8, if j == 2 { 255 } else { j as u8 + 1 }, 0, j as u8]; for s in [((from - to).length() / 2.1) as u16, 1, 0] { r.extend(s.to_be_bytes()); } r.extend([0; 2]); put_f(&mut r, &[from.x, from.y, from.z, 0., 0., 0., 55., 50., mid.x, mid.y, mid.z, mid.x, mid.y, mid.z, 210.]); k.rows_mut(b"CAME").push(r); k.rows_mut(b"POTI").push(route(&[from, to], 30, false)); }
    let mut r = vec![1u8, 255, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]; put_f(&mut r, &[p.size * 0.4, base + 2400., p.size * 0.3, 0., 0., 0., 10., 10., 0., 0., 0., 0., 0., 0., 0.]); k.rows_mut(b"CAME").push(r); k.sections.iter_mut().find(|s| &s.tag == b"CAME").unwrap().extra = 0x0000;
    k.rows_mut(b"STGI").push(vec![3, 0, 0, 1, 0, 230, 230, 230, 75, 0, 0, 0]); finish(&mut a, k, game, &mut rep)?; Ok((a, rep))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_kind_of_arena_is_whole() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game/files"); if !game.join("Race").exists() { eprintln!("skipped: no game files here"); return; }
        for (i, m) in MIDDLES.iter().enumerate() { for round in [false, true] {
            let a = Arena { round, middle: m.0.into(), walls: i % 2 == 0, cover: i as u32 * 2, seed: i as u32, ..Default::default() }; let (z, r) = build(&a, &game).unwrap_or_else(|e| panic!("{}: {e}", m.0)); assert!(r.ground > 100);
            let k = Kmp::parse(z.get("course.kmp").unwrap()).unwrap(); assert_eq!(k.rows(b"KTPT").len(), 12); assert!(k.rows(b"CKPT").is_empty() && crossings(&k).is_empty()); let g = ground_of(&kcl::parse(z.get("course.kcl").unwrap()).unwrap().iter().map(|t| (t.p, t.flag)).collect::<Vec<_>>());
            for t in [b"KTPT", b"ENPT"] { for r in k.rows(t) { let v = get_vec(r, 0); assert!(g.at(v, 600.).is_some(), "{} {round}: nothing below {v:?}", m.0); } }
        } }
    }
}
