//! Takes every model of the game apart, puts it back together and compares. `again <folder> [deep]`
use mkw_formats::archive::Archive;
use mkw_models::{brres::*, mdl::*};
use rayon::prelude::*;
use std::collections::BTreeMap;
fn walk(d: &std::path::Path, o: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o) } else if p.extension().is_some_and(|e| e == "szs") { o.push(p) } } }
/// Everything drawn, as triangles in drawing order with what they look like.
fn soup(m: &Model) -> Vec<(String, [[i64; 12]; 3])> {
    let mut o: Vec<_> = m.draws.iter().flat_map(|d| m.index[d.first as usize..(d.first + d.count) as usize].chunks(3).map(move |t| {
        let v: [[i64; 12]; 3] = std::array::from_fn(|k| { let v = &m.verts[t[k] as usize]; let p = m.nodes.get(v.node as usize).map_or(glam::Vec3::from(v.pos), |n| n.transform_point3(v.pos.into())); let r = |x: f32| (x * 100.).round() as i64; [r(p.x), r(p.y), r(p.z), r(v.nrm[0]), r(v.nrm[1]), r(v.nrm[2]), u32::from_be_bytes(v.c0) as i64, u32::from_be_bytes(v.c1) as i64, r(v.uv[0][0]), r(v.uv[0][1]), r(v.uv[1][0]), r(v.uv[1][1])] });
        // start with the smallest corner, keep the direction
        let k = (0..3).min_by_key(|k| v[*k]).unwrap();
        (m.materials[d.material as usize].name.clone(), [v[k], v[(k + 1) % 3], v[(k + 2) % 3]])
    })).filter(|(_, t)| t[0][..3] != t[1][..3] && t[1][..3] != t[2][..3] && t[2][..3] != t[0][..3]).collect();
    o.sort(); o
}
fn main() {
    let deep = std::env::args().nth(2).is_some();
    let mut l = vec![]; walk(std::env::args().nth(1).unwrap().as_ref(), &mut l);
    let all: Vec<(String, String, usize, usize)> = l.par_iter().filter(|p| !p.to_string_lossy().ends_with("_d.szs")).flat_map(|p| {
        let mut r = vec![];
        let Ok(z) = Archive::parse(&std::fs::read(p).unwrap()) else { return r };
        for e in &z.entries {
            let Some(d) = &e.data else { continue };
            let Ok(b) = Brres::parse(d) else { continue };
            for f in b.list(MODELS) {
                let w = format!("{} {} in {}", f.name, e.path, p.file_name().unwrap().to_string_lossy());
                let Ok(a) = Model::load(&b, Some(&f.name), &|_| None) else { r.push(("unreadable".into(), w, 0, 0)); continue };
                let k = (|| -> Res<(String, usize)> {
                    let mut m = Mdl::read(&b, Some(&f.name))?;
                    if deep { for i in 0..m.objs.len() { let g = m.geo(i)?; let n = m.objs[i].name.clone(); m.set_geo(Some(i), &n, &g)?; } }
                    let mut c = Brres::parse(&b.bytes)?;
                    c.put(MODELS, &f.name, Some(&m.write()))?;
                    let n = c.list(MODELS).find(|x| x.name == f.name).unwrap().len;
                    let x = Model::load(&c, Some(&f.name), &|_| None)?;
                    if format!("{:?}{:?}", a.materials, a.bones) != format!("{:?}{:?}", x.materials, x.bones) { return Ok(("materials or bones differ".into(), n)); }
                    if a.missing != x.missing { return Ok(("pictures differ".into(), n)); }
                    if a.nodes != x.nodes { return Ok(("nodes differ".into(), n)); }
                    let (s, t) = (soup(&a), soup(&x));
                    if s.len() != t.len() { return Ok((format!("triangles lost"), n)); }
                    let off = s.iter().zip(&t).filter(|(a, b)| a.0 != b.0 || a.1.iter().flatten().zip(b.1.iter().flatten()).any(|(a, b)| (a - b).abs() > 1)).count();
                    Ok((if off * 200 > s.len() { "triangles differ".into() } else { "same".into() }, n))
                })();
                match k { Ok((k, n)) => r.push((k, w, f.len, n)), Err(e) => r.push((format!("error: {e}"), w, 0, 0)) }
            }
        }
        r
    }).collect();
    let mut c = BTreeMap::<String, (usize, Vec<String>, usize, usize)>::new();
    for (k, w, a, b) in all { let e = c.entry(k).or_default(); e.0 += 1; e.2 += a; e.3 += b; if e.1.len() < 4 { e.1.push(w); } }
    for (k, (n, w, a, b)) in c { println!("{n:6} {k}  {a} -> {b} bytes\n         {}", w.join("\n         ")); }
}
