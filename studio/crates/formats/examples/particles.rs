//! Reads every particle file of the given archives, writes it again and compares. `particles <folder or file>...`
use mkw_formats::{archive::Archive, breff::*};
fn main() {
    let (mut files, mut same, mut effects, mut pics, mut bad) = (0, 0, 0, 0, 0);
    let mut all: Vec<std::path::PathBuf> = vec![];
    for a in std::env::args().skip(1) { let p = std::path::PathBuf::from(a); if p.is_dir() { all.extend(std::fs::read_dir(p).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "szs"))); } else { all.push(p); } }
    for p in all {
        let Ok(z) = Archive::parse(&std::fs::read(&p).unwrap()) else { continue };
        for e in &z.entries {
            let Some(d) = &e.data else { continue };
            if e.path.ends_with(".breff") {
                files += 1;
                match Effects::parse(d) {
                    Ok(x) => { effects += x.list.len(); if x.write() == *d { same += 1; } else { println!("differs: {} in {}", e.path, p.display()); }
                        for y in &x.list { let s = y.starts(); let n: usize = y.tracks[0].list.iter().filter(|t| t.kind() == 5).map(|t| t.names().len()).sum(); for (_, k) in &s { if x.get(k).is_none() { println!("{} starts {k:?}, which isn't there", y.name); } } if n > s.len() { println!("{} names {n} but starts {}", y.name, s.len()); } if y.textures().len() != 3 { println!("pictures? {}", y.name); } for t in y.tracks.iter().flat_map(|t| &t.list) { if t.curve() { let v = t.at(1., 0.5); if v.iter().any(|v| !v.is_finite() || v.abs() > 1e6) { println!("odd value {v:?} in {}", y.name); } } } } }
                    Err(x) => { bad += 1; println!("{}: {x}", e.path); }
                }
            } else if e.path.ends_with(".breft") { match pictures(d) { Ok(x) => pics += x.len(), Err(x) => { bad += 1; println!("{}: {x}", e.path); } } }
        }
    }
    println!("{files} files, {same} written back the same, {effects} sources, {pics} pictures, {bad} unreadable");
}
