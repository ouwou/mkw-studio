//! Finds the lap of every course from its ground alone and checks it against the real checkpoints. `laps <folder>`
use mkw_formats::{archive::Archive, kcl, kmp::*, lap::*};
use rayon::prelude::*;
fn main() {
    let l: Vec<_> = std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "szs") && !p.to_string_lossy().ends_with("_d.szs")).collect();
    let mut o: Vec<String> = l.par_iter().filter_map(|p| {
        let z = Archive::parse(&std::fs::read(p).ok()?).ok()?;
        let k = Kmp::parse(z.get("course.kmp")?).ok()?;
        if k.rows(b"CKPT").is_empty() { return None; }
        let name = p.file_name()?.to_string_lossy().into_owned();
        let t0 = std::time::Instant::now();
        let g = Ground::new(kcl::parse(z.get("course.kcl")?).ok()?.into_iter().filter(|t| matches!(t.flag & 31, 0..=8 | 11 | 17 | 19 | 21..=23 | 29)).map(|t| (t.p, t.flag)));
        let w = |f: u16| match f & 31 { 2 => 5., 3 => 7., 4 => 12., _ => 1. };
        let s = &k.rows(b"KTPT")[0];
        let yaw = heading(get_vec(s, 12));
        let guess = start(&g, &w);
        let r = find(&g, get_vec(s, 0), yaw, &w);
        let ms = t0.elapsed().as_millis();
        let r = match r { Ok(r) => r, Err(e) => return Some(format!("{name:28} {e}")) };
        // key checkpoints in the order the found lap crosses them
        let ck = k.rows(b"CKPT");
        let keys = ck.iter().filter(|c| c[17] as i8 >= 0).count();
        let mut seen: Vec<i8> = vec![];
        let n = r.path.len();
        for i in 0..n { let (a, b) = (r.path[i], r.path[(i + 1) % n]); for c in ck.iter().filter(|c| c[17] as i8 >= 0) { let (l, q) = ([get_f32(c, 0), get_f32(c, 4)], [get_f32(c, 8), get_f32(c, 12)]);
            let x = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let (pa, pb) = ([a[0], a[2]], [b[0], b[2]]);
            if x(l, q, pa) * x(l, q, pb) < 0. && x(pa, pb, l) * x(pa, pb, q) < 0. { let v = c[17] as i8; if seen.last() != Some(&v) { seen.push(v); } } } }
        let top = ck.iter().map(|c| c[17] as i8).max().unwrap(); let ok = seen.first() == Some(&0) && seen.last() == Some(&top) && seen.windows(2).all(|w| w[1] > w[0]);
        let e: f32 = { let e = k.rows(b"ENPT"); (0..e.len()).map(|i| { let p = get_vec(&e[i], 0); r.path.iter().map(|q| (p[0] - q[0]).hypot(p[2] - q[2])).fold(f32::MAX, f32::min) }).sum::<f32>() / e.len() as f32 };
        let on = guess.map(|(p, y)| { let i = (0..n).min_by(|a, b| { let d = |i: usize| (r.path[i][0] - p[0]).hypot(r.path[i][2] - p[2]); d(*a).total_cmp(&d(*b)) }).unwrap(); let t = turn_of(r.path[i], r.path[(i + 1) % n]); ((y - t + 540.) % 360. - 180.).abs() });
        let extra = if ok { String::new() } else { format!("  seen {seen:?} start {:?} {}", get_vec(s, 0), get_f32(s, 16)) };
        Some(format!("{name:28} {} keys {}/{} length {:.0} from CPU path {e:.0} in the air {} guess off by {:.0?} {ms} ms{extra}", if ok { "good" } else { "BAD " }, seen.len(), keys, r.length, r.air.iter().filter(|a| **a).count(), on))
    }).collect();
    o.sort(); for l in o { println!("{l}"); }
}
