use mkw_formats::{archive::Archive, kcl, kmp, objects};
#[test]
fn courses_round_trip() {
    // needs an unpacked game: in ../game, or wherever MKW_GAME says. MKW_TRACKS may name a folder with more tracks
    let game = std::env::var_os("MKW_GAME").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game").into(), std::path::PathBuf::from);
    let Ok(l) = std::fs::read_dir(game.join("files/Race/Course")) else { return println!("skipped: no game at {}", game.display()) };
    let more = std::env::var_os("MKW_TRACKS").and_then(|d| std::fs::read_dir(d).ok());
    let mut files: Vec<_> = l.chain(more.into_iter().flatten()).flatten().map(|e| e.path()).collect();
    files.retain(|f| f.extension().is_some_and(|x| x == "szs") && f.is_file());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(vec![]);
    let n = std::sync::atomic::AtomicUsize::new(0);
    let packed = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| while let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let r = (|| -> Result<(), String> {
            let raw = std::fs::read(f).map_err(|e| e.to_string())?;
            // LZMA-packed tracks from other distributions can't be read yet
            if raw.starts_with(b"WLZ") { packed.fetch_add(1, std::sync::atomic::Ordering::Relaxed); return Ok(()); }
            let a = Archive::parse(&raw)?;
            let Some(b) = a.get("course.kmp") else { return Ok(()) };
            let k = kmp::Kmp::parse(b)?;
            if k.write() != b { return Err("kmp differs".into()); }
            let t = kcl::parse(a.get("course.kcl").ok_or("no kcl")?)?;
            if t.iter().filter(|t| t.p[0] != t.p[1]).count() < t.len() / 2 { return Err("kcl mostly broken".into()); }
            let p = kmp::check(&k, &|f| a.get(f).is_some());
            if p.iter().any(|p| p.bad) { println!("{:?}: {}", f.file_name().unwrap(), p.iter().filter(|p| p.bad).map(|p| p.title.clone()).collect::<Vec<_>>().join("; ")); }
            n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        })();
        if let Err(e) = r { bad.lock().unwrap().push(format!("{f:?}: {e}")); }
    }); });
    println!("{n:?} fine, {packed:?} skipped as LZMA; objects {}, surfaces {}", objects::ALL.len(), objects::SURFACES.len());
    for b in bad.lock().unwrap().iter() { println!("BAD {b}"); }
    assert!(bad.lock().unwrap().len() < 6);
}
