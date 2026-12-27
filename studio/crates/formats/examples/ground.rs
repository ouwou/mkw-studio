//! Rebuilds the ground of every course and compares it with the game's own. `ground <folder>`
use mkw_formats::{archive::Archive, kcl::*};
use rayon::prelude::*;
fn far(p: [f32; 3], t: &Tri) -> f32 { // distance from the triangle's flat side, if above it
    let d = [0, 1, 2].map(|k| p[k] - t.p[0][k]); (0..3).map(|k| d[k] * t.n[k]).sum()
}
fn main() {
    let l: Vec<_> = std::fs::read_dir(std::env::args().nth(1).unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "szs") && !p.to_string_lossy().ends_with("_d.szs")).collect();
    let mut o: Vec<String> = l.par_iter().filter_map(|p| {
        let z = Archive::parse(&std::fs::read(p).ok()?).ok()?;
        let old = z.get("course.kcl")?;
        let t = parse(old).ok()?;
        let b = match build(&t.iter().map(|t| (t.p, t.flag)).collect::<Vec<_>>()) { Ok(b) => b, Err(e) => return Some(format!("{p:?} {e}")) };
        let new = parse(&b.bytes).ok()?;
        let (mut worst, mut turned) = (0f32, 0);
        for (i, a) in b.at.iter().enumerate() { if let Some(a) = a { let (x, y) = (&t[i], &new[*a]); worst = x.p.iter().flatten().zip(y.p.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(worst, f32::max); if (0..3).map(|k| x.n[k] * y.n[k]).sum::<f32>() < 0.9 { turned += 1; } } }
        // near the ground, everything the game's own tree finds close by must be found in ours
        let (mut asked, mut lost, mut a_len, mut b_len) = (0, 0, 0, 0);
        for (i, x) in t.iter().enumerate().step_by(3) { if b.at[i].is_none() { continue; } for h in [0., 60., 150.] {
            let q: [f32; 3] = std::array::from_fn(|k| (x.p[0][k] + x.p[1][k] + x.p[2][k]) / 3. + x.n[k] * h);
            let (u, v) = (near(old, q), near(&b.bytes, q));
            a_len += u.len(); b_len += v.len(); asked += 1;
            if !v.contains(&b.at[i].unwrap()) && u.contains(&i) { lost += 1; }
            _ = far;
        } }
        Some(format!("{:28} {:6} faces, {:4} too small, moved by {worst:.2}, turned {turned}, lost {lost}/{asked}, looks at {:.1} (game {:.1}), {} bytes (game {}), header {:?} (game {:?})", p.file_name()?.to_string_lossy(), t.len(), b.at.iter().filter(|a| a.is_none()).count(), b_len as f32 / asked as f32, a_len as f32 / asked as f32, b.bytes.len(), old.len(),
            [0x20, 0x24, 0x28, 0x2C, 0x30, 0x34].map(|k| u32::from_be_bytes(b.bytes[k..k + 4].try_into().unwrap()) as i32), [0x20, 0x24, 0x28, 0x2C, 0x30, 0x34].map(|k| u32::from_be_bytes(old[k..k + 4].try_into().unwrap()) as i32)))
    }).collect();
    o.sort(); for l in o { println!("{l}"); }
}
