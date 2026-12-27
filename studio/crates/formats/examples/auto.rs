//! Opens every track under the given folders and reports what fails.
use mkw_formats::{archive::*, kcl, kmp};
use std::{collections::BTreeMap, path::*, sync::*, time::Instant};
fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| ["szs", "wu8", "wbz", "wlz"].iter().any(|y| x == *y)) { out.push(p) } } }
fn main() {
    let t = Instant::now();
    let o = find_originals(&["../game/files/Race/Course".into(), "../backup".into()]);
    println!("{} originals in {:?}", o.len(), t.elapsed());
    if let Ok(d) = std::env::var("AA") { let mut names = vec![]; fn w(d: &Path, r: &Path, o: &mut Vec<String>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { w(&p, r, o) } else { o.push(p.strip_prefix(r).unwrap().to_string_lossy().replace('\\', "/").to_lowercase()) } } } w(Path::new(&d), Path::new(&d), &mut names);
        println!("extra {:?}", o.keys().filter(|k| !names.contains(k)).collect::<Vec<_>>()); println!("lacking {:?}", names.iter().filter(|k| !o.contains_key(*k)).collect::<Vec<_>>());
        println!("different {:?}", names.iter().filter(|k| o.get(*k).is_some_and(|x| *x != std::fs::read(Path::new(&d).join(k)).unwrap())).collect::<Vec<_>>()); }
    set_originals(vec!["../game/files/Race/Course".into(), "../backup".into()]);
    for a in std::env::args().skip(1) {
        let (d, step) = a.split_once('|').map(|x| (x.0.to_owned(), x.1.parse().unwrap())).unwrap_or((a.clone(), 1));
        let t = Instant::now(); let mut fs = vec![]; walk(Path::new(&d), &mut fs); let fs: Vec<_> = fs.into_iter().step_by(step).collect();
        let next = atomic::AtomicUsize::new(0); let bad = Mutex::new(BTreeMap::<String, Vec<String>>::new()); let good = atomic::AtomicUsize::new(0);
        std::thread::scope(|s| for _ in 0..8 { s.spawn(|| while let Some(f) = fs.get(next.fetch_add(1, atomic::Ordering::Relaxed)) {
            let r = std::panic::catch_unwind(|| -> Result<bool> { let a = Archive::parse(&std::fs::read(f).map_err(|e| e.to_string())?)?; let Some(k) = a.get("course.kmp") else { return Ok(false) }; kmp::Kmp::parse(k)?; kcl::parse(a.get("course.kcl").ok_or("no kcl")?)?; Ok(true) }).unwrap_or_else(|_| Err("PANIC".into()));
            match r { Ok(true) => { good.fetch_add(1, atomic::Ordering::Relaxed); } Ok(false) => bad.lock().unwrap().entry("not a track".into()).or_default().push(String::new()), Err(e) => bad.lock().unwrap().entry(e).or_default().push(f.file_name().unwrap().to_string_lossy().into()) }
        }); });
        println!("{d}: {} files, {good:?} tracks, {:?}", fs.len(), t.elapsed()); for (e, f) in bad.into_inner().unwrap() { println!("   {} x {e} {:?}", f.len(), &f[..f.len().min(4)]); }
    }
}
