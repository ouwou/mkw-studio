//! Reads every song in the given folders; packs a few again and reports how much was lost.
use mkw_formats::brstm::{Song, encode};
use rayon::prelude::*;
fn main() {
    let all: Vec<_> = std::env::args().skip(1).flat_map(|d| std::fs::read_dir(d).unwrap().flatten().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "brstm")).collect();
    let bad = all.par_iter().filter(|p| { let b = std::fs::read(p).unwrap(); match Song::parse(&b) { Ok(_) => false, Err(e) => { println!("{}: {e}", p.display()); true } } }).count();
    println!("{} songs, {bad} unreadable", all.len());
    for p in all.iter().step_by(all.len() / 6 + 1) {
        let s = Song::parse(&std::fs::read(p).unwrap()).unwrap();
        let t = std::time::Instant::now();
        let c: Vec<Vec<i16>> = s.layers[0].iter().map(|c| s.decode(*c as usize)).collect();
        let d = t.elapsed();
        let o = Song::parse(&encode(&c, s.rate, s.loop_start).unwrap()).unwrap().decode(0);
        let (mut a, mut e) = (0f64, 0f64);
        for (x, y) in c[0].iter().zip(&o) { a += (*x as f64).powi(2); e += (*x as f64 - *y as f64).powi(2); }
        println!("{:40} {:.0}s {} Hz {} ch layers {:?} loop {:?}  read {:.2?} all {:.2?}  {:.1} dB", p.file_name().unwrap().to_string_lossy(), s.seconds(), s.rate, s.channels(), s.layers, s.loop_start, d, t.elapsed(), 10. * (a / e.max(1.)).log10());
    }
}
