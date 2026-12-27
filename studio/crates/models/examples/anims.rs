//! Reads every animation of the given archives, writes the sliding and swapping ones again and compares. `anims <folder or file>...`
use mkw_formats::archive::Archive;
use mkw_models::{anim::*, brres::*};
use rayon::prelude::*;
fn main() {
    let mut all: Vec<std::path::PathBuf> = vec![];
    for a in std::env::args().skip(1) { let p = std::path::PathBuf::from(a); if p.is_dir() { all.extend(std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "szs"))); } else { all.push(p); } }
    let say = std::sync::Mutex::new(std::collections::BTreeMap::<String, (usize, String)>::new());
    let count = |k: &str, w: String| { let mut s = say.lock().unwrap(); let e = s.entry(k.into()).or_insert((0, w)); e.0 += 1; };
    all.par_iter().for_each(|p| {
        let Ok(z) = Archive::parse(&std::fs::read(p).unwrap()) else { return };
        for e in &z.entries {
            let Some(d) = &e.data else { continue };
            if !d.starts_with(b"bres") { continue; }
            let at = || format!("{} in {}", e.path, p.file_name().unwrap().to_string_lossy());
            let Ok(b) = Brres::parse(d) else { count("model file unreadable", at()); continue };
            count("model files", at());
            let r = B(d);
            let mut trees = vec![r.u16(12).unwrap() + 8];
            trees.extend(r.dict(trees[0]).unwrap().iter().map(|x| x.1));
            for t in trees {
                let n: Vec<String> = r.dict(t).unwrap().into_iter().map(|x| x.0).collect();
                let game: Vec<_> = (0..=n.len()).map(|i| { let e = t + 8 + i * 16; (r.u16(e).unwrap() as u16, r.u16(e + 4).unwrap(), r.u16(e + 6).unwrap()) }).collect();
                if tree(&n) == game { count("name trees same as the game's", at()) } else { count("name trees DIFFERENT", format!("{} {n:?}\n  game {game:?}\n  mine {:?}", at(), tree(&n))) }
            }
            for f in &b.files {
                if r.i32(f.at + 12).unwrap() != -(f.at as i32) { count("odd way back", format!("{} {}", at(), f.name)); }
                let w = format!("{} {}", at(), f.name);
                let again = |m: Made, ok: &dyn Fn(&Brres, usize) -> bool| {
                    let mut c = Brres::parse(d).unwrap();
                    for round in 0..2 {
                        if let Err(x) = c.put(&f.folder, &f.name, Some(&m)) { return count("can't put", format!("{w} {x}")); }
                        let at = c.files.iter().find(|g| g.folder == f.folder && g.name == f.name).unwrap().at;
                        if !ok(&c, at) { return count("comes back CHANGED", w.clone()); }
                        for g in c.files.iter().filter(|g| (&g.folder, &g.name) != (&f.folder, &f.name)) {
                            let Some(o) = b.files.iter().find(|o| o.folder == g.folder && o.name == g.name) else { return count("neighbour LOST", format!("{w}: {:?} {:?}, had {:?}", g.folder, g.name, b.files.iter().map(|f| (&f.name, f.at)).collect::<Vec<_>>())) };
                            if d[o.at..o.at + 12] != c.bytes[g.at..g.at + 12] || d[o.at + 16..o.at + o.len] != c.bytes[g.at + 16..g.at + g.len] || g.at % 32 != o.at % 32 { return count("neighbour DAMAGED", w.clone()); }
                        }
                        if round == 1 { count("written, put back, read the same", w.clone()); }
                    }
                    let one = c.bytes.len();
                    c.put(&f.folder, &f.name, Some(&m)).unwrap();
                    if c.bytes.len() != one { count("GROWS with every change", w.clone()); }
                    for l in b.list("3DModels(NW4R)") { let (x, y) = (Model::load(&b, Some(&l.name), &|_| None), Model::load(&c, Some(&l.name), &|_| None)); if let (Ok(x), Ok(y)) = (x, y) { if x.verts.len() != y.verts.len() || x.materials.iter().map(|m| (&m.name, m.layers.iter().map(|l| &l.texture).collect::<Vec<_>>())).ne(y.materials.iter().map(|m| (&m.name, m.layers.iter().map(|l| &l.texture).collect::<Vec<_>>()))) { count("model CHANGED", w.clone()); } } }
                };
                match f.folder.as_str() {
                    SLIDES => match slide(r, f.at, &f.name) { Ok(s) => { count("sliding", w.clone()); again(s.write(), &|c, at| slide(B(&c.bytes), at, &f.name).as_ref() == Ok(&s)); for t in &s.tracks { if t.curves.iter().all(|c| c.straight(s.frames as f32).is_some()) { count("straight layers", w.clone()) } else { count("curved layers", w.clone()) } } if !s.repeats { count("plays once", w.clone()); } } Err(x) => count("sliding UNREADABLE", format!("{w}: {x}")) },
                    SWAPS => match swap(r, f.at, &f.name) { Ok(s) => { count("swapping", w.clone()); again(s.write(), &|c, at| swap(B(&c.bytes), at, &f.name).as_ref() == Ok(&s)); } Err(x) => count("swapping UNREADABLE", format!("{w}: {x}")) },
                    TINTS => match tint(r, f.at, &f.name) { Ok(s) => { count("tinting", w.clone()); again(s.write(), &|c, at| tint(B(&c.bytes), at, &f.name).as_ref() == Ok(&s)); for t in &s.tracks { let k = t.stops(); if t.colours.len() > 1 { let mut n = t.clone(); n.set_stops(&k, s.frames); let far = n.colours.iter().zip(&t.colours).flat_map(|(a, b)| a.to_be_bytes().into_iter().zip(b.to_be_bytes())).map(|(a, b)| a.abs_diff(b)).max().unwrap(); if far > 4 { count("stops too rough", format!("{w} {} off by {far}", t.material)); } } } } Err(x) => count("tinting UNREADABLE", format!("{w}: {x}")) },
                    _ => {}
                }
            }
            for f in b.list("3DModels(NW4R)") {
                let Ok(m) = Model::load(&b, Some(&f.name), &|_| None) else { continue };
                let w = format!("{} {}", at(), f.name);
                if let Some(a) = &m.anims.motion {
                    count("moving models", w.clone());
                    let size = (m.max - m.min).length().max(100.);
                    let hits = a.tracks.iter().filter(|t| m.bones.iter().any(|b| b.name == t.bone)).count();
                    if hits == 0 { count("motion fits no bone", format!("{w} {}", a.name)); }
                    let far = (0..20).flat_map(|i| m.moving(i as f32 * a.frames as f32 / 1200.).unwrap()).flat_map(|x| x.to_cols_array()).map(|x| if x.is_finite() { x.abs() } else { f32::MAX }).fold(0., f32::max);
                    let still = m.nodes.iter().flat_map(|x| x.to_cols_array()).map(f32::abs).fold(0., f32::max);
                    if far > still * 4. + size * 30. { count("odd motion", format!("{w} {} {far} against {still}, size {size}", a.name)); if std::env::var("ODD").is_ok() { for t in &a.tracks { println!("{w} {} {} {:?}", a.name, t.bone, t.curves.iter().map(|c| c.as_ref().map(|c| [0., 20., 60.].map(|f| c.each_ref().map(|c| c.at(f))))).collect::<Vec<_>>()); } } }
                }
                if !m.anims.tints.is_empty() { count("colour changing models", w.clone()); }
                for t in m.anims.slides.iter().flat_map(|s| &s.tracks) { if !m.materials.iter().any(|x| x.name == t.material) { count("slide without its material", format!("{w} {}", t.material)); } }
            }
        }
    });
    for (k, (n, w)) in say.lock().unwrap().iter() { println!("{n:6} {k}   e.g. {w}"); }
}
