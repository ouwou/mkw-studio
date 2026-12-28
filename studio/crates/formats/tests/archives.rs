use mkw_formats::archive::*;
fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "szs" || x == "arc") { out.push(p) } }
}
#[test]
fn every_game_archive_round_trips() {
    // needs an unpacked game: in ../game, or wherever MKW_GAME says
    let game = std::env::var_os("MKW_GAME").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game").into(), std::path::PathBuf::from).join("files");
    if !game.is_dir() { return println!("skipped: no game at {}", game.display()); }
    let mut files = vec![];
    walk(&game, &mut files);
    files.retain(|f| !f.iter().any(|x| x == "Strap")); // pictures, not archives
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (same, full) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    std::thread::scope(|s| for _ in 0..12 { s.spawn(|| loop {
        let Some(f) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
        let raw = std::fs::read(f).unwrap();
        let u8 = if raw.starts_with(b"Yaz0") { yaz0_unpack(&raw).unwrap() } else { raw };
        let a = Archive::parse(&u8).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        let w = a.write();
        assert!(Archive::parse(&w).unwrap() == a, "{f:?} changed");
        assert!(yaz0_unpack(&yaz0_pack(&w, 16)).unwrap() == w, "{f:?} compression");
        if w == u8 { same.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } else { println!("differs in layout only: {f:?} {} {}", w.len(), u8.len()); }
        full.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }); });
    println!("{same:?} identical of {full:?}");
}
