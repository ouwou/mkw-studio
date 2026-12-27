//! Reads a .brsar, tells what it understood, and swaps one recording to prove it survives. `effects <file> [name]`
use mkw_formats::brsar::{Brsar, Kind};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let mut b = Brsar::parse(std::fs::read(&a[1]).unwrap()).unwrap();
    println!("{} sounds, {} recordings, {:?}", b.effects.len(), b.recordings(), t.elapsed());
    for k in [Kind::Notes, Kind::Recording] { let l: Vec<_> = b.effects.iter().filter(|e| e.kind == k).collect(); let none: Vec<_> = l.iter().filter(|e| e.plays.is_empty()).map(|e| e.name.as_str()).collect(); println!("{k:?}: {} of them, {} play nothing: {:?}", l.len(), none.len(), none.iter().step_by((none.len() / 60).max(1)).collect::<Vec<_>>()); }
    if let Some(f) = a.get(2) { for e in b.effects.iter().filter(|e| e.name.contains(f.as_str())) { println!("{} {:?}", e.name, e.plays.iter().map(|p| { let w = b.wave(p.0).unwrap(); (p.0, format!("x{:.2} {} Hz {:.2}s loop {:?}", p.1, w.rate, w.samples as f32 / w.rate as f32, w.loops)) }).collect::<Vec<_>>()); } }
    let ids: std::collections::BTreeSet<_> = b.effects.iter().flat_map(|e| e.plays.iter().map(|p| p.0)).collect();
    let (mut bad, mut loud) = (0, 0);
    for id in &ids { match b.decode(*id) { Ok((_, s)) => { let clip = s.iter().filter(|x| x[0].unsigned_abs() > 32700).count(); if clip * 20 > s.len() { loud += 1; } } Err(e) => { if bad < 5 { println!("{id:?} {e}"); } bad += 1; } } }
    println!("{} used recordings, {bad} unreadable, {loud} noisy", ids.len());
    let (mut worst, mut n) = (99f64, 0);
    for id in ids.iter().step_by(97) {
        let (w, s) = b.decode(*id).unwrap();
        b.replace(*id, w.rate, &s).unwrap();
        let (v, r) = b.decode(*id).unwrap();
        assert_eq!((w.samples, w.rate, w.room), (v.samples, v.rate, v.room), "{id:?}");
        let (sig, err) = s.iter().zip(&r).fold((1f64, 1f64), |a, (x, y)| (a.0 + (x[0] as f64).powi(2), a.1 + (x[0] as f64 - y[0] as f64).powi(2)));
        worst = worst.min(10. * (sig / err).log10()); n += 1;
    }
    println!("{n} repacked, worst {worst:.1} dB");
    Brsar::parse(b.data).unwrap();
}
