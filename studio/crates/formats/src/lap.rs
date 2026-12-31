//! Finds the way round a track from nothing but its ground.
use std::collections::{BinaryHeap, HashMap};

pub type V = [f32; 3];
fn dist(a: V, b: V) -> f32 { (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt() }
/// Ground that can be asked how high it is somewhere.
pub struct Ground { pub tris: Vec<([V; 3], u16)>, /** Squares by level: 800 units wide, and each level eight times wider, for larger triangles. */ find: Vec<HashMap<(i32, i32), Vec<u32>>> }
const SQUARE: f32 = 800.;
/// Nothing real is further out. Damaged triangles have corners at any distance.
pub const FAR: f32 = 8_000_000.;
fn square(level: usize) -> f32 { SQUARE * 8f32.powi(level as i32) }
impl Ground {
    /// Only what one can stand on counts.
    pub fn new(tris: impl IntoIterator<Item = ([V; 3], u16)>) -> Self {
        let mut s = Self { tris: vec![], find: vec![] };
        for (t, f) in tris {
            if t.iter().flatten().any(|x| !x.is_finite() || x.abs() > FAR) { continue; }
            let up = (t[1][2] - t[0][2]) * (t[2][0] - t[0][0]) - (t[1][0] - t[0][0]) * (t[2][2] - t[0][2]);
            let (ab, ac): (V, V) = (std::array::from_fn(|k| t[1][k] - t[0][k]), std::array::from_fn(|k| t[2][k] - t[0][k]));
            let n = [ab[1] * ac[2] - ab[2] * ac[1], up, ab[0] * ac[1] - ab[1] * ac[0]];
            let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
            if l < 1e-3 || up / l < 0.3 { continue; }
            let i = s.tris.len() as u32;
            let r = |k: usize| (t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k]));
            let (x, z) = (r(0), r(2)); let long = (x.1 - x.0).max(z.1 - z.0);
            let level = (0..).find(|l| long <= square(*l) * 12.).unwrap(); let q = square(level);
            if s.find.len() <= level { s.find.resize_with(level + 1, HashMap::new); }
            let cut = |r: (f32, f32)| (r.0 / q).floor() as i32..=(r.1 / q).floor() as i32;
            for x in cut(x) { for z in cut(z) { s.find[level].entry((x, z)).or_default().push(i); } }
            s.tris.push((t, f));
        }
        s
    }
    /// Every height at this place, with the number of the triangle.
    pub fn heights(&self, x: f32, z: f32) -> Vec<(f32, u32)> {
        let mut l: Vec<(f32, u32)> = self.find.iter().enumerate().filter_map(|(l, m)| m.get(&((x / square(l)).floor() as i32, (z / square(l)).floor() as i32))).flatten().filter_map(|i| Some((height(&self.tris[*i as usize].0, x, z)?, *i))).collect();
        l.sort_unstable_by_key(|h| h.1); l
    }
    /// The ground closest to this height, no further than `reach` away.
    pub fn at(&self, p: V, reach: f32) -> Option<(f32, u32)> { self.heights(p[0], p[2]).into_iter().filter(|h| (h.0 - p[1]).abs() <= reach).min_by(|a, b| (a.0 - p[1]).abs().total_cmp(&(b.0 - p[1]).abs())) }
    /// How far the ground goes on from here in one direction, without a step or a hole.
    pub fn reach(&self, p: V, dir: [f32; 2], most: f32) -> f32 { self.go(p, dir, most, false) }
    /// The same, but from road it stops where the grass begins.
    pub fn road(&self, p: V, dir: [f32; 2], most: f32) -> f32 { self.go(p, dir, most, self.at(p, 90.).is_some_and(|h| !self.slow(h.1))) }
    fn slow(&self, i: u32) -> bool { matches!(self.tris[i as usize].1 & 31, 2..=4) }
    fn go(&self, p: V, dir: [f32; 2], most: f32, road: bool) -> f32 {
        let (mut y, mut d, step) = (p[1], 0., 60.);
        while d < most { let Some(h) = self.at([p[0] + dir[0] * (d + step), y, p[2] + dir[1] * (d + step)], 90.) else { break }; if road && self.slow(h.1) { break; } y = h.0; d += step; }
        d
    }
}
fn height(t: &[V; 3], x: f32, z: f32) -> Option<f32> {
    let e = |a: V, b: V| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
    let (a, b, c) = (e(t[1], t[2]), e(t[2], t[0]), e(t[0], t[1]));
    if !((a >= -1. && b >= -1. && c >= -1.) || (a <= 1. && b <= 1. && c <= 1.)) { return None; }
    let s = a + b + c;
    (s.abs() > 1e-3).then(|| (a * t[0][1] + b * t[1][1] + c * t[2][1]) / s)
}
#[derive(Clone, Debug)]
pub struct Lap { /** The way round, a point about every 300 units. The last one leads back to the first. */ pub path: Vec<V>, /** Free ground to the left and right of each point. */ pub wide: Vec<[f32; 2]>, /** The same, without grass and the like. */ pub road: Vec<[f32; 2]>, /** True where there's no ground below: a jump. */ pub air: Vec<bool>, pub length: f32 }
pub fn turn_of(a: V, b: V) -> f32 { (b[0] - a[0]).atan2(b[2] - a[2]).to_degrees() }

struct Net { p: Vec<V>, edge: Vec<f32>, link: Vec<Vec<(u32, f32)>> }
fn net(g: &Ground, weight: &dyn Fn(u16) -> f32) -> Net {
    // even spots over the whole road
    let area: f32 = g.tris.iter().map(|(t, _)| ((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[1][2] - t[0][2]) * (t[2][0] - t[0][0])).abs() / 2.).sum();
    let s = (area / 90_000.).sqrt().clamp(120., 260f32.max((area / 3e6).sqrt()));
    let mut find: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    let (mut p, mut w): (Vec<V>, Vec<f32>) = (vec![], vec![]);
    for (t, f) in &g.tris {
        let r = |k: usize| { let (a, b) = (t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k])); (a / s).ceil() as i32..=(b / s).floor() as i32 };
        for x in r(0) { for z in r(2) {
            let Some(y) = height(t, x as f32 * s, z as f32 * s) else { continue };
            let l = find.entry((x, z)).or_default();
            match l.iter().find(|i| (p[**i as usize][1] - y).abs() < 80.) { Some(i) => w[*i as usize] = w[*i as usize].min(weight(*f)), None => { l.push(p.len() as u32); p.push([x as f32 * s, y, z as f32 * s]); w.push(weight(*f)); } }
        } }
    }
    let mut link = vec![vec![]; p.len()];
    let mut open = vec![false; p.len()];
    for ((x, z), l) in &find { for i in l {
        let a = p[*i as usize];
        for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let k = find.get(&(x + dx, z + dz)).into_iter().flatten().filter(|j| (p[**j as usize][1] - a[1]).abs() < s * 1.3).min_by(|j, k| (p[**j as usize][1] - a[1]).abs().total_cmp(&(p[**k as usize][1] - a[1]).abs()));
            match k { Some(j) => link[*i as usize].push((*j, dist(a, p[*j as usize]))), None => open[*i as usize] = true }
        }
    } }
    let rim: Vec<bool> = (0..p.len()).map(|i| open[i] || link[i].iter().any(|(j, _)| w[*j as usize] > w[i] * 1.5)).collect();
    // how far every spot is from the edge of the road
    let mut edge = vec![f32::MAX; p.len()];
    let mut q: BinaryHeap<(std::cmp::Reverse<u32>, u32)> = rim.iter().enumerate().filter(|x| *x.1).map(|(i, _)| { edge[i] = 0.; (std::cmp::Reverse(0), i as u32) }).collect();
    while let Some((std::cmp::Reverse(d), i)) = q.pop() { if d as f32 > edge[i as usize] + 1. { continue; } for (j, l) in &link[i as usize] { let n = edge[i as usize] + l; if n < edge[*j as usize] { edge[*j as usize] = n; q.push((std::cmp::Reverse(n as u32), *j)); } } }
    // the middle is cheaper than the edge
    for (i, l) in link.iter_mut().enumerate() { for (j, c) in l.iter_mut() { let e = edge[i].min(edge[*j as usize]) + s * 0.5; *c *= (1. + (500. / e).powi(2).min(12.)) * w[i].max(w[*j as usize]); } }
    // jumps: from the edge of one piece of road to the nearest edge of another
    let mut piece = vec![u32::MAX; p.len()]; let mut n = 0;
    for i in 0..p.len() { if piece[i] != u32::MAX { continue; } let mut todo = vec![i]; piece[i] = n; while let Some(k) = todo.pop() { for (j, _) in &link[k] { if piece[*j as usize] == u32::MAX { piece[*j as usize] = n; todo.push(*j as usize); } } } n += 1; }
    if n > 1 {
        const FAR: f32 = 9000.;
        let mut size = vec![0; n as usize]; for c in &piece { size[*c as usize] += 1; }
        let mut near: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for i in (0..p.len()).filter(|i| open[*i] && size[piece[*i] as usize] > 3) { near.entry(((p[i][0] / FAR).floor() as i32, (p[i][2] / FAR).floor() as i32)).or_default().push(i as u32); }
        let mut add = vec![];
        for (c, l) in &near { for i in l { let mut best: HashMap<u32, (f32, u32)> = HashMap::new(); for dx in -1..=1 { for dz in -1..=1 { for j in near.get(&(c.0 + dx, c.1 + dz)).into_iter().flatten() {
            if piece[*j as usize] == piece[*i as usize] { continue; }
            let (a, b) = (p[*i as usize], p[*j as usize]); let up = b[1] - a[1]; let d = (a[0] - b[0]).hypot(a[2] - b[2]);
            if d > FAR || up > 600. + d * 0.4 { continue; }
            let cost = d * 20. + up.max(0.) * 40. + 100_000.;
            let e = best.entry(piece[*j as usize]).or_insert((f32::MAX, 0)); if cost < e.0 { *e = (cost, *j); }
        } } } add.extend(best.into_values().map(|(c, j)| (*i, j, c))); } }
        for (i, j, c) in add { link[i as usize].push((j, c)); }
    }
    Net { p, edge, link }
}
/// Cheapest ways from one spot. `no` says which steps aren't allowed, `more` what a spot costs on top.
fn walk(n: &Net, from: &[u32], no: &dyn Fn(u32, u32) -> bool, more: &dyn Fn(u32) -> f32) -> (Vec<f32>, Vec<u32>) {
    let (mut d, mut back) = (vec![f32::MAX; n.p.len()], vec![u32::MAX; n.p.len()]);
    let mut q = BinaryHeap::new();
    for f in from { d[*f as usize] = 0.; q.push((std::cmp::Reverse(0u64), *f)); }
    while let Some((std::cmp::Reverse(c), i)) = q.pop() {
        if c as f32 / 8. > d[i as usize] + 1. { continue; }
        for (j, l) in &n.link[i as usize] { if no(i, *j) { continue; } let t = d[i as usize] + l * more(*j); if t < d[*j as usize] { d[*j as usize] = t; back[*j as usize] = i; q.push((std::cmp::Reverse((t * 8.) as u64), *j)); } }
    }
    (d, back)
}
fn trace(back: &[u32], mut i: u32) -> Vec<u32> { let mut o = vec![i]; while back[i as usize] != u32::MAX && o.len() < 200_000 { i = back[i as usize]; o.push(i); } o.reverse(); o }

/// The lap from a start, looking along `yaw` degrees. `weight` makes some ground dearer than other: 1 for road.
pub fn find(g: &Ground, start: V, yaw: f32, weight: &dyn Fn(u16) -> f32) -> Result<Lap, String> {
    let n = net(g, weight);
    if n.p.len() < 30 { return Err("There's hardly any road to drive on.".into()); }
    let f = [yaw.to_radians().sin(), yaw.to_radians().cos()];
    let ahead = |p: V| (p[0] - start[0]) * f[0] + (p[2] - start[2]) * f[1];
    let aside = |p: V| ((p[0] - start[0]) * f[1] - (p[2] - start[2]) * f[0]).abs();
    // how wide the road is where the start line goes across
    let mut half = { let l = [[f[1], -f[0]], [-f[1], f[0]]].map(|d| g.at(start, 600.).map_or(1500., |h| g.reach([start[0], h.0, start[2]], d, 6000.))); l[0].max(l[1]) + 500. };
    let line = |a: u32, b: u32, half: f32| { let (p, q) = (n.p[a as usize], n.p[b as usize]); (ahead(p) < 0.) != (ahead(q) < 0.) && aside(p) < half && aside(q) < half && (p[1] - start[1]).abs() < 700. };
    let next = |sign: f32| -> Option<u32> { (0..n.p.len() as u32).filter(|i| { let a = ahead(n.p[*i as usize]) * sign; a > 0. && a < 900. && aside(n.p[*i as usize]) < half && (n.p[*i as usize][1] - start[1]).abs() < 700. }).min_by(|a, b| { let c = |i: u32| (ahead(n.p[i as usize]).abs() - 300.).abs() + aside(n.p[i as usize]) - n.edge[i as usize].min(500.) * 0.5; c(*a).total_cmp(&c(*b)) }) };
    let (Some(a), Some(z)) = (next(1.), next(-1.)) else { return Err("The start isn't on the road.".into()) };
    let (mut d, mut back) = walk(&n, &[a], &|a, b| line(a, b, half), &|_| 1.);
    // a way round the end of the start line isn't a lap: make the line longer
    for _ in 0..12 {
        if d[z as usize] == f32::MAX { break; }
        let l = trace(&back, z);
        if l.windows(2).map(|w| dist(n.p[w[0] as usize], n.p[w[1] as usize])).sum::<f32>() > 16_000. { break; }
        let Some(c) = l.windows(2).find(|w| (ahead(n.p[w[0] as usize]) < 0.) != (ahead(n.p[w[1] as usize]) < 0.)) else { break };
        half = aside(n.p[c[0] as usize]).max(half) + 400.;
        (d, back) = walk(&n, &[a], &|a, b| line(a, b, half), &|_| 1.);
    }
    if d[z as usize] == f32::MAX { return Err("The road doesn't lead back to the start. Is there a gap too wide to jump?".into()); }
    let short = trace(&back, z);
    let long_of = |l: &[u32]| l.windows(2).map(|w| dist(n.p[w[0] as usize], n.p[w[1] as usize])).sum::<f32>();
    // the way to the furthest place and on from there is the real lap, unless it's a dead end
    let mut best = short.clone();
    let far = (0..n.p.len() as u32).filter(|i| d[*i as usize] < f32::MAX && n.edge[*i as usize] > 150.).max_by(|a, b| d[*a as usize].total_cmp(&d[*b as usize]));
    let mut tried: Vec<u32> = vec![];
    if let Some(far) = far { tried.push(far); }
    // the end of the lap is far too; also ask for the place furthest from the short way
    let (off, _) = walk(&n, &short, &|_, _| false, &|_| 1.);
    if let Some(x) = (0..n.p.len() as u32).filter(|i| off[*i as usize] < f32::MAX && n.edge[*i as usize] > 150.).max_by(|a, b| off[*a as usize].total_cmp(&off[*b as usize])) { tried.push(x); }
    for t in tried {
        if d[t as usize] == f32::MAX { continue; }
        let one = trace(&back, t);
        let mut used: HashMap<(i32, i32), Vec<f32>> = HashMap::new();
        for i in &one { let p = n.p[*i as usize]; used.entry(((p[0] / 700.) as i32, (p[2] / 700.) as i32)).or_default().push(p[1]); }
        let busy = |i: u32| { let p = n.p[i as usize]; if dist(p, n.p[t as usize]) < 1500. { return 1.; } let c = ((p[0] / 700.) as i32, (p[2] / 700.) as i32); if (-1..=1).any(|x| (-1..=1).any(|y| used.get(&(c.0 + x, c.1 + y)).is_some_and(|l| l.iter().any(|h| (h - p[1]).abs() < 500.)))) { 12. } else { 1. } };
        let (_, b2) = walk(&n, &[t], &|a, b| line(a, b, half), &busy);
        if b2[z as usize] == u32::MAX && t != z { continue; }
        let two = trace(&b2, z);
        let again = two.windows(2).filter(|w| busy(w[0]) > 1.).map(|w| dist(n.p[w[0] as usize], n.p[w[1] as usize])).sum::<f32>();
        let mut all = one; all.extend(two.iter().skip(1));
        if again < 2500. && long_of(&all) > long_of(&best) * 1.15 { best = all; }
    }
    let mut p: Vec<V> = vec![[start[0], g.at(start, 600.).map_or(start[1], |h| h.0), start[2]]];
    p.extend(best.iter().map(|i| n.p[*i as usize]));
    Ok(along(g, &p))
}
/// Turns a rough line, found or drawn by hand, into a lap that lies on the ground.
pub fn along(g: &Ground, rough: &[V]) -> Lap {
    let even = |p: &[V], step: f32| -> Vec<V> {
        let total: f32 = (0..p.len()).map(|i| dist(p[i], p[(i + 1) % p.len()])).sum();
        let n = (total / step).round().max(4.) as usize;
        let (mut o, mut i, mut done) = (Vec::with_capacity(n), 0, 0.);
        for k in 0..n { let want = total * k as f32 / n as f32; loop { let l = dist(p[i], p[(i + 1) % p.len()]); if done + l >= want || i + 1 >= p.len() { let t = if l > 0. { ((want - done) / l).clamp(0., 1.) } else { 0. }; let q = p[(i + 1) % p.len()]; o.push(std::array::from_fn(|c| p[i][c] + (q[c] - p[i][c]) * t)); break; } done += l; i += 1; } }
        o
    };
    let mut p = even(rough, 150.);
    let sit = |p: &mut V, reach: f32| match g.at(*p, reach) { Some(h) => { p[1] = h.0; true } None => false };
    for round in 0..6 {
        let n = p.len();
        // soften, then pull towards the middle of the road
        for _ in 0..6 { let o = p.clone(); for i in 1..n { let (a, b) = (o[(i + n - 1) % n], o[(i + 1) % n]); for k in [0, 2] { p[i][k] = (a[k] + o[i][k] * 2. + b[k]) / 4.; } if g.at([p[i][0], o[i][1], p[i][2]], 300.).is_none() && g.at(o[i], 300.).is_some() { p[i] = o[i]; } p[i][1] = (a[1] + o[i][1] * 2. + b[1]) / 4.; } }
        for q in p.iter_mut() { sit(q, 250.); }
        if round < 4 {
            let o = p.clone();
            for i in 1..n {
                let (a, b) = (o[(i + n - 2) % n], o[(i + 2) % n]); let l = (b[0] - a[0]).hypot(b[2] - a[2]).max(1.); let s = [(b[2] - a[2]) / l, -(b[0] - a[0]) / l];
                if g.at(o[i], 60.).is_none() { continue; }
                let (x, y) = (g.road(o[i], s, 2500.), g.road(o[i], [-s[0], -s[1]], 2500.));
                // wide open ground has no middle worth looking for
                if x < 2400. && y < 2400. { let m = ((x - y) / 2. * 0.4).clamp(-120., 120.); let q = [o[i][0] + s[0] * m, o[i][1], o[i][2] + s[1] * m]; if g.at(q, 100.).is_some() { p[i] = q; } }
            }
        }
    }
    let mut p = even(&p, 300.);
    let n = p.len();
    let air: Vec<bool> = p.iter_mut().map(|q| !sit(q, 200.)).collect();
    let across = |far: &dyn Fn(V, [f32; 2]) -> f32| (0..n).map(|i| { let (a, b) = (p[(i + n - 1) % n], p[(i + 1) % n]); let l = (b[0] - a[0]).hypot(b[2] - a[2]).max(1.); let s = [(b[2] - a[2]) / l, -(b[0] - a[0]) / l]; if air[i] { [600., 600.] } else { [far(p[i], s), far(p[i], [-s[0], -s[1]])] } }).collect();
    let (wide, road) = (across(&|p, s| g.reach(p, s, 5000.)), across(&|p, s| g.road(p, s, 5000.)));
    let length = (0..n).map(|i| dist(p[i], p[(i + 1) % n])).sum();
    Lap { path: p, wide, road, air, length }
}
/// A good place to start when nobody says: the longest straight.
pub fn start(g: &Ground, weight: &dyn Fn(u16) -> f32) -> Option<(V, f32)> {
    let n = net(g, weight);
    let mut mid: Vec<usize> = (0..n.p.len()).filter(|i| n.edge[*i] > 200. && n.edge[*i] < 1e6).collect();
    let wide = { let mut e: Vec<f32> = mid.iter().map(|i| n.edge[*i]).collect(); e.sort_by(f32::total_cmp); *e.get(e.len() / 2)? };
    mid.retain(|i| n.edge[*i] >= wide * 0.9);
    let step = mid.len().div_ceil(400).max(1);
    let mut best: Option<(f32, V, f32)> = None;
    for i in mid.into_iter().step_by(step) { for k in 0..16 {
        let a = k as f32 * std::f32::consts::PI / 8.; let d = [a.sin(), a.cos()];
        let (f, b) = (g.reach(n.p[i], d, 9000.), g.reach(n.p[i], [-d[0], -d[1]], 5000.));
        // room for the grid behind, a straight in front, and level ground
        let far = g.at([n.p[i][0] + d[0] * 600., n.p[i][1], n.p[i][2] + d[1] * 600.], 400.).map_or(999., |h| (h.0 - n.p[i][1]).abs());
        let v = f.min(6000.) + b.min(3500.) * 1.5 - far * 8.;
        if b > 1500. && best.is_none_or(|x| v > x.0) { best = Some((v, n.p[i], a.to_degrees())); }
    } }
    best.map(|b| (b.1, b.2))
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A ring road that crosses over itself.
    pub fn eight(n: usize) -> Vec<([V; 3], u16)> {
        let at = |i: usize, s: f32| { let t = i as f32 / n as f32 * std::f32::consts::TAU; let p = [t.sin() * 9000., 2000. + t.cos() * 700., (t * 2.).sin() * 6000.]; let d = [t.cos() * 9000., (t * 2.).cos() * 12000.]; let l = d[0].hypot(d[1]); [p[0] + d[1] / l * s, p[1], p[2] - d[0] / l * s] };
        (0..n).flat_map(|i| { let (a, b, c, d) = (at(i, -600.), at(i, 600.), at(i + 1, 600.), at(i + 1, -600.)); [([a, c, b], 0), ([a, d, c], 0)] }).map(|(t, f)| (if height(&t, 0., 0.).is_some() { t } else { t }, f)).collect()
    }
    #[test]
    fn a_bridge_doesnt_confuse_it() {
        let mut t = eight(120);
        if Ground::new(t.clone()).tris.is_empty() { t.iter_mut().for_each(|x| x.0.swap(1, 2)); }
        let g = Ground::new(t);
        let l = find(&g, [9000., 2000., 0.], 180., &|_| 1.).unwrap();
        assert!(l.length > 58_000. && l.length < 68_000., "{}", l.length);
        assert!(l.air.iter().all(|a| !a));
        assert!(l.wide.iter().all(|w| (w[0] - w[1]).abs() < 700.));
    }
}
