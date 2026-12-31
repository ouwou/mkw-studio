//! course.kcl: what karts touch. Reading and repainting; geometry stays as it is.
use crate::archive::{Result, be32};

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [[f32; 3]; 3],
    pub n: [f32; 3],
    pub flag: u16,
}
fn v3(b: &[u8], at: usize) -> Option<[f32; 3]> {
    let x = b.get(at..at + 12)?;
    Some([0, 4, 8].map(|k| f32::from_be_bytes(x[k..k + 4].try_into().unwrap())))
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// One entry per stored triangle. Broken ones come back flattened to a point, so numbering stays the file's own.
pub fn parse(b: &[u8]) -> Result<Vec<Tri>> {
    let [pos, nrm, tri, tree] = [be32(b, 0)? as usize, be32(b, 4)? as usize, be32(b, 8)? as usize + 16, be32(b, 12)? as usize];
    if tree < tri || tree > b.len() || pos >= b.len() || nrm >= b.len() {
        return Err("This collision file is damaged.".into());
    }
    let read = |i: usize| -> Option<Tri> {
        let r = &b[tri + i * 16..tri + i * 16 + 16];
        let h = |k: usize| u16::from_be_bytes([r[k], r[k + 1]]) as usize;
        let len = f32::from_be_bytes(r[..4].try_into().unwrap());
        let n = |k| v3(b, nrm + h(k) * 12);
        let (p, d, a, bb, c) = (v3(b, pos + h(4) * 12)?, n(6)?, n(8)?, n(10)?, n(12)?);
        let (ca, cb) = (cross(a, d), cross(bb, d));
        let at = |x: [f32; 3]| { let k = len / dot(x, c); [p[0] + x[0] * k, p[1] + x[1] * k, p[2] + x[2] * k] };
        let t = Tri { p: [p, at(cb), at(ca)], n: d, flag: h(14) as u16 };
        t.p.iter().flatten().all(|x| x.is_finite() && x.abs() < 1e7).then_some(t)
    };
    Ok((0..(tree - tri) / 16).map(|i| read(i).unwrap_or(Tri { p: [[0.; 3]; 3], n: [0., 1., 0.], flag: 0 })).collect())
}
/// Changes what a triangle is made of.
pub fn set_flag(b: &mut [u8], i: usize, flag: u16) -> Result<()> {
    let at = be32(b, 8)? as usize + 16 + i * 16 + 14;
    b.get_mut(at..at + 2).ok_or("No such triangle.")?.copy_from_slice(&flag.to_be_bytes());
    Ok(())
}

/// Name, what it does, and the colour the studio draws it in.
pub const SURFACES: [(&str, &str, u32); 32] = [
    ("Road", "Normal ground.", 0x9aa3ad),
    ("Slippery road", "Sand or dirt: a little less grip, no slowdown.", 0xc9b183),
    ("Light off-road", "Slows karts a little.", 0xa3b86c),
    ("Off-road", "Slows karts, like grass.", 0x6fa04a),
    ("Heavy off-road", "Slows karts a lot.", 0x4c7a35),
    ("Ice", "Very little grip.", 0xa8dcf0),
    ("Boost panel", "Gives a speed boost, as a mushroom does.", 0xff9d2e),
    ("Boost ramp", "Boosts and throws karts into the air, where they can do a trick.", 0xffc22e),
    ("Jump pad", "Throws karts up to a set height. The variant picks how high.", 0xf6e05e),
    ("Item road", "Only items touch it.", 0x7fd6c2),
    ("Solid fall", "You can touch it, but you're put back on the track, as with lava.", 0xc7462e),
    ("Moving water", "Pushes karts along a route, slowly.", 0x3f8fe0),
    ("Wall", "Solid.", 0x7d6bb0),
    ("Invisible wall", "Solid, without sparks or sound.", 0x9e8fd0),
    ("Item wall", "Only items hit it.", 0x5fb3a3),
    ("Wall 2", "Solid, like Wall.", 0x6a5a99),
    ("Fall boundary", "Touching it counts as falling: you go back to a respawn point.", 0xe0403c),
    ("Cannon", "Launches karts. The variant is the number of the cannon target.", 0xe85fb0),
    ("Recalculate", "CPU drivers touching it work out their way again.", 0x8a8f55),
    ("Half-pipe ramp", "Karts can ride up and do tricks off the edge.", 0x55b5f0),
    ("Player wall", "Stops players; items and CPU drivers pass.", 0x8a78c4),
    ("Moving road", "Carries karts along, like a conveyor belt.", 0x3fc0b0),
    ("Sticky road", "Pulls karts down onto it, for loops and steep bends.", 0xb08f5a),
    ("Road 2", "Normal ground, like Road.", 0xaeb6c0),
    ("Sound trigger", "Invisible. Changes the music or echo when crossed.", 0xd070d8),
    ("Weak wall", "A wall you barely bounce off.", 0x948aa8),
    ("Effect trigger", "Invisible. Switches an effect, such as splashes or shade.", 0xb48cf0),
    ("Item switch", "Changes how items behave when crossed.", 0x6fd0a0),
    ("Half-pipe wall", "Invisible wall beside a half-pipe.", 0x7a90c8),
    ("Rotating road", "Spinning floor.", 0x40b8a0),
    ("Special wall", "A wall whose effect depends on the variant.", 0x8468a0),
    ("Invisible wall 2", "Solid, like Invisible wall.", 0xa79ad6),
];

// ---- building
/// What a finished collision file holds.
#[derive(Clone, Debug)]
pub struct Built { pub bytes: Vec<u8>, /** For every triangle put in, its number in the file, unless it was too small to keep. */ pub at: Vec<Option<usize>> }
struct Pool { list: Vec<[f32; 3]>, find: std::collections::HashMap<[i64; 3], u16>, fine: f32 }
impl Pool {
    fn new(fine: f32) -> Self { Self { list: vec![], find: Default::default(), fine } }
    fn add(&mut self, v: [f32; 3]) -> Option<u16> {
        let k = v.map(|x| (x * self.fine).round() as i64);
        if let Some(i) = self.find.get(&k) { return Some(*i); }
        let i = u16::try_from(self.list.len()).ok()?;
        self.list.push(v); self.find.insert(k, i);
        Some(i)
    }
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn unit(a: [f32; 3]) -> Option<[f32; 3]> { let l = dot(a, a).sqrt(); (l > 1e-9).then(|| a.map(|x| x / l)) }
/// Does a triangle reach into a box? The box is given by its middle and half size.
fn touches(t: &[[f32; 3]; 3], mid: [f32; 3], h: f32) -> bool {
    let v = t.map(|p| sub(p, mid));
    for k in 0..3 { let (a, b) = (v[0][k].min(v[1][k]).min(v[2][k]), v[0][k].max(v[1][k]).max(v[2][k])); if a > h || b < -h { return false; } }
    let e = [sub(v[1], v[0]), sub(v[2], v[1]), sub(v[0], v[2])];
    let n = cross(e[0], e[1]);
    if dot(n, v[0]).abs() > h * (n[0].abs() + n[1].abs() + n[2].abs()) { return false; }
    for s in e { for k in 0..3 {
        let mut u = [0.; 3]; u[k] = 1.;
        let x = cross(u, s);
        let p = v.map(|q| dot(q, x));
        let r = h * (x[0].abs() + x[1].abs() + x[2].abs());
        if p[0].min(p[1]).min(p[2]) > r || p[0].max(p[1]).max(p[2]) < -r { return false; }
    } }
    true
}
enum Cell { Leaf(Vec<u16>), /** All that comes near, and the same by eighths. */ Kids(Vec<u16>, Vec<Cell>) }
/// How far around a cube triangles still count for it. The game only looks into the one cube a wheel is in.
const REACH: f32 = 400.;
const SMALLEST: u32 = 9;
fn cell(all: &[[[f32; 3]; 3]], list: Vec<u16>, at: [f32; 3], bits: u32, few: usize) -> Cell {
    if list.len() <= few || bits <= SMALLEST { return Cell::Leaf(list); }
    let half = (1u32 << (bits - 1)) as f32;
    let kids: Vec<Vec<u16>> = (0..8).map(|k| { let mid: [f32; 3] = std::array::from_fn(|a| at[a] + half * ((k >> a & 1) as f32 + 0.5)); list.iter().copied().filter(|i| touches(&all[*i as usize - 1], mid, half / 2. + REACH)).collect() }).collect();
    // stop where cutting no longer helps
    if kids.iter().map(Vec::len).sum::<usize>() >= list.len() * 7 && bits <= SMALLEST + 1 { return Cell::Leaf(list); }
    Cell::Kids(list, kids.into_iter().enumerate().map(|(k, l)| cell(all, l, std::array::from_fn(|a| at[a] + half * (k >> a & 1) as f32), bits - 1, few)).collect())
}
/// How far out ground can be. What reaches further is cut off there.
pub const EDGE: f32 = 1_000_000.;
/// The parts of a triangle that are near enough. Nothing is left of one with corners that aren't places.
fn within(t: &[[f32; 3]; 3]) -> Vec<[[f32; 3]; 3]> {
    if t.iter().flatten().all(|x| x.abs() <= EDGE) { return vec![*t]; }
    if t.iter().flatten().any(|x| !x.is_finite() || x.abs() > crate::lap::FAR) { return vec![]; }
    let mut p: Vec<[f64; 3]> = t.iter().map(|c| c.map(f64::from)).collect(); let edge = EDGE as f64;
    for k in 0..3 { for side in [1., -1.] {
        let mut o = vec![];
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]); let (x, y) = (edge - a[k] * side, edge - b[k] * side);
            if x >= 0. { o.push(a); }
            if (x >= 0.) != (y >= 0.) { let f = x / (x - y); o.push(std::array::from_fn(|j| a[j] + (b[j] - a[j]) * f)); }
        }
        p = o;
    } }
    let p: Vec<[f32; 3]> = p.into_iter().map(|c| c.map(|x| x as f32)).collect();
    (1..p.len().saturating_sub(1)).map(|i| [p[0], p[i], p[i + 1]]).collect()
}
/// Makes a collision file. The front of a triangle is the side from which its corners go counter-clockwise.
pub fn build(tris: &[([[f32; 3]; 3], u16)]) -> Result<Built> {
    let mut made = None;
    for (fine, turn) in [(256., 65536.), (64., 8192.), (16., 2048.), (4., 512.), (4., 200.)] {
        let (mut pos, mut nrm, mut rows, mut at, mut keep) = (Pool::new(fine), Pool::new(turn), Vec::<u8>::new(), vec![], vec![]);
        let mut full = false;
        for (whole, flag) in tris { let mut first = None; for t in &within(whole) {
            let r = (|| {
                let [a, b, c] = *t;
                let (ab, ac) = (sub(b, a), sub(c, a));
                let n = cross(ab, ac);
                let long = dot(ab, ab).max(dot(ac, ac)).max(dot(sub(c, b), sub(c, b))).sqrt();
                // slivers thinner than a unit only cause trouble
                if long < 1. || dot(n, n).sqrt() / long < 0.5 { return None; }
                let n = unit(n)?;
                let (ea, eb, ec) = (unit(cross(sub(a, c), n))?, unit(cross(ab, n))?, unit(cross(sub(c, b), n))?);
                Some((a, n, ea, eb, ec, dot(ab, ec)))
            })();
            let Some((a, n, ea, eb, ec, len)) = r else { continue };
            let ids = [pos.add(a), nrm.add(n), nrm.add(ea), nrm.add(eb), nrm.add(ec)];
            if ids.iter().any(Option::is_none) || keep.len() >= 65534 { full = true; break; }
            rows.extend(len.to_be_bytes());
            for i in ids { rows.extend(i.unwrap().to_be_bytes()); }
            rows.extend(flag.to_be_bytes());
            first = first.or(Some(keep.len()));
            keep.push(*t);
        } at.push(first); if full { break; } }
        if !full { made = Some((pos, nrm, rows, at, keep)); break; }
    }
    let (pos, nrm, rows, at, keep) = made.ok_or("The ground has too many faces: the game can hold about 65,000. Use a simpler shape for what karts touch.")?;
    if keep.is_empty() { return Err("There's no ground: every face is missing or too small.".into()); }
    // ---- the space it takes, in cubes
    let mut lo = [f32::MAX; 3]; let mut hi = [f32::MIN; 3];
    for p in keep.iter().flatten() { for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
    let lo = lo.map(|x| (x - REACH - 100.).floor());
    let wide: [u32; 3] = std::array::from_fn(|k| ((hi[k] + REACH + 100. - lo[k]).ceil() as u32).next_power_of_two().trailing_zeros().max(SMALLEST));
    let cube = wide.into_iter().min().unwrap().min(wide.into_iter().max().unwrap().saturating_sub(2)).max(SMALLEST).max(wide.iter().sum::<u32>().saturating_sub(12).div_ceil(3));
    let wide = wide.map(|w| w.max(cube));
    let n = wide.map(|w| 1usize << (w - cube));
    let size = (1u32 << cube) as f32;
    // which triangles come near which cube
    let mut start: Vec<Vec<u16>> = vec![vec![]; n[0] * n[1] * n[2]];
    for (i, t) in keep.iter().enumerate() {
        let r: [(usize, usize); 3] = std::array::from_fn(|k| { let (a, b) = (t[0][k].min(t[1][k]).min(t[2][k]) - REACH, t[0][k].max(t[1][k]).max(t[2][k]) + REACH); ((((a - lo[k]) / size).floor().max(0.) as usize).min(n[k] - 1), (((b - lo[k]) / size).floor().max(0.) as usize).min(n[k] - 1)) });
        for z in r[2].0..=r[2].1 { for y in r[1].0..=r[1].1 { for x in r[0].0..=r[0].1 {
            let mid = [lo[0] + (x as f32 + 0.5) * size, lo[1] + (y as f32 + 0.5) * size, lo[2] + (z as f32 + 0.5) * size];
            if touches(t, mid, size / 2. + REACH) { start[x + n[0] * (y + n[1] * z)].push(i as u16 + 1); }
        } } }
    }
    let cells: Vec<Cell> = {
        let work = |(i, l): (usize, &Vec<u16>)| cell(&keep, l.clone(), [lo[0] + (i % n[0]) as f32 * size, lo[1] + (i / n[0] % n[1]) as f32 * size, lo[2] + (i / n[0] / n[1]) as f32 * size], cube, 10);
        use rayon::prelude::*;
        start.par_iter().enumerate().map(work).collect()
    };
    let mut tree = vec![];
    for few in [10, 20, 35, 60] {
        // blocks of numbers first, lists of triangles behind them, each list only once
        let (mut blocks, mut lists, mut find) = (vec![0u32; cells.len()], Vec::<u16>::new(), std::collections::HashMap::<Vec<u16>, usize>::new());
        let mut links = vec![];
        let mut todo: std::collections::VecDeque<(usize, &[Cell])> = [(0, &cells[..])].into();
        while let Some((base, l)) = todo.pop_front() {
            for (i, c) in l.iter().enumerate() { match c {
                Cell::Kids(all, k) if all.len() > few => { let to = blocks.len(); blocks.resize(to + 8, 0); blocks[base + i] = ((to - base) * 4) as u32; todo.push_back((to, k)); }
                Cell::Leaf(t) | Cell::Kids(t, _) => { let p = *find.entry(t.clone()).or_insert_with(|| { let p = lists.len(); lists.extend(t); lists.push(0); p }); links.push((base, base + i, p)); }
            } }
        }
        // a list is read from two bytes behind where the number points
        for (base, i, p) in links { blocks[i] = 0x8000_0000 | ((blocks.len() - base) * 4 + p * 2 - 2) as u32; }
        tree = blocks.iter().flat_map(|b| b.to_be_bytes()).chain(lists.iter().flat_map(|l| l.to_be_bytes())).collect::<Vec<u8>>();
        if tree.len() < 700_000 { break; }
    }
    let mut o = vec![0u8; 0x3C];
    let put = |o: &mut Vec<u8>, k: usize, v: u32| o[k..k + 4].copy_from_slice(&v.to_be_bytes());
    let here = o.len() as u32; put(&mut o, 0, here);
    for v in pos.list.iter().flatten() { o.extend(v.to_be_bytes()); }
    let here = o.len() as u32; put(&mut o, 4, here);
    for v in nrm.list.iter().flatten() { o.extend(v.to_be_bytes()); }
    // triangles count from one
    let here = o.len() as u32 - 16; put(&mut o, 8, here);
    o.extend(rows);
    let here = o.len() as u32; put(&mut o, 12, here);
    o.extend(tree);
    while o.len() % 4 != 0 { o.push(0); }
    put(&mut o, 0x10, 300f32.to_bits());
    for k in 0..3 { put(&mut o, 0x14 + k * 4, lo[k].to_bits()); put(&mut o, 0x20 + k * 4, !((1u32 << wide[k]) - 1)); }
    put(&mut o, 0x2C, cube); put(&mut o, 0x30, wide[0] - cube); put(&mut o, 0x34, wide[0] - cube + wide[1] - cube);
    put(&mut o, 0x38, 250f32.to_bits());
    Ok(Built { bytes: o, at })
}
/// The triangles the game would try for something at this place, found the way the game does it.
pub fn near(b: &[u8], p: [f32; 3]) -> Vec<usize> {
    let w = |at: usize| be32(b, at).unwrap_or(0);
    let c: [u32; 3] = std::array::from_fn(|k| (p[k] - f32::from_bits(w(0x14 + k * 4))) as i32 as u32);
    if (0..3).any(|k| c[k] & w(0x20 + k * 4) != 0) { return vec![]; }
    let mut s = w(0x2C);
    let mut base = w(12) as usize;
    let mut i = (c[2] >> s) << w(0x34) | (c[1] >> s) << w(0x30) | c[0] >> s;
    loop {
        let v = w(base + i as usize * 4);
        if v & 0x8000_0000 != 0 {
            let mut at = base + (v & 0x7FFF_FFFF) as usize + 2;
            let mut o = vec![];
            while let Some(x) = b.get(at..at + 2) { let x = u16::from_be_bytes([x[0], x[1]]); if x == 0 { break; } o.push(x as usize - 1); at += 2; }
            return o;
        }
        base += v as usize;
        if s == 0 || v == 0 { return vec![]; }
        s -= 1;
        i = (c[2] >> s & 1) << 2 | (c[1] >> s & 1) << 1 | c[0] >> s & 1;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ground_is_found_where_it_is() {
        let mut t = vec![];
        for x in 0..30 { for z in 0..30 { let f = |a: i32, b: i32| { let (x, z) = ((x + a) as f32 * 700. - 9000., (z + b) as f32 * 700.); [x, 1000. + (x * 0.001).sin() * 800., z] }; t.push(([f(0, 0), f(0, 1), f(1, 1)], 0)); t.push(([f(0, 0), f(1, 1), f(1, 0)], 12)); } }
        t.push(([[0.; 3], [0.; 3], [1.; 3]], 0));
        let b = build(&t).unwrap();
        assert_eq!((b.at[0], b.at[1799], b.at[1800]), (Some(0), Some(1799), None));
        let back = parse(&b.bytes).unwrap();
        assert_eq!(back.len(), 1800);
        for (i, (a, c)) in t.iter().zip(&back).enumerate() {
            assert!(c.n[1] > 0. && c.flag == a.1);
            assert!(a.0.iter().flatten().zip(c.p.iter().flatten()).all(|(x, y)| (x - y).abs() < 0.5), "{i} {:?} {:?}", a.0, c.p);
            let m: [f32; 3] = std::array::from_fn(|k| (a.0[0][k] + a.0[1][k] + a.0[2][k]) / 3.);
            for up in [-200., 0., 200.] { assert!(near(&b.bytes, [m[0], m[1] + up, m[2]]).contains(&i)); }
        }
        assert!(build(&[]).is_err());
    }
}
