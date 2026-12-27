//! Checks that every text file survives reading and writing, and lists messages matching a word.
use mkw_formats::{archive::Archive, bmg::*};
fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "szs") { out.push(p) } } }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let (mut fs, mut n, mut bad) = (vec![], 0, 0); walk(a[1].as_ref(), &mut fs);
    for f in fs { let Ok(z) = Archive::parse(&std::fs::read(&f).unwrap()) else { continue }; for e in &z.entries { if e.path.ends_with(".bmg") { let d = e.data.as_ref().unwrap(); n += 1; match Bmg::parse(d) {
        Ok(b) => { let w = b.write(); if Bmg::parse(&w).as_ref().map(|x| &x.list) != Ok(&b.list) { bad += 1; println!("BAD {f:?} {}", e.path); }
            if let Some(q) = a.get(2) { let h: Vec<_> = b.list.iter().filter(|m| m.text.as_ref().is_some_and(|t| plain(t).contains(q.as_str()))).collect(); if !h.is_empty() { println!("{} {} {}: {:?}", f.display(), e.path, b.list.len(), h.iter().take(3).map(|m| (format!("{:x}", m.id), m.text.clone())).collect::<Vec<_>>()); } } }
        Err(x) => { bad += 1; println!("BAD {f:?} {}: {x}", e.path) } } } } }
    println!("{n} text files, {bad} bad");
}
