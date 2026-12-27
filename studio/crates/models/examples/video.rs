//! Shows one moment of a game video, and packs it again: video <in.thp> <moment> <out.png> [out.thp]
use mkw_models::thp::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let m = Movie::parse(std::fs::read(&a[0]).unwrap()).unwrap();
    println!("{} pictures {}x{} at {} a second, sound {} x {} Hz, {} tracks, {} samples", m.len(), m.w, m.h, m.fps, m.channels, m.rate, m.tracks, m.sound().len());
    let i = m.picture(a[1].parse().unwrap()).unwrap(); image::save_buffer(&a[2], &i.rgba, i.w, i.h, image::ExtendedColorType::Rgba8).unwrap();
    if let Some(o) = a.get(3) { let t = std::time::Instant::now(); use rayon::prelude::*; let p: Vec<_> = (0..m.len()).into_par_iter().map(|k| pack_picture(&m.picture(k).unwrap(), 85)).collect(); let b = write(&m, &p, &m.sound(), m.rate).unwrap(); println!("packed {} bytes in {:?}", b.len(), t.elapsed()); std::fs::write(o, &b).unwrap(); let n = Movie::parse(b).unwrap(); let j = n.picture(a[1].parse().unwrap()).unwrap(); println!("difference {}", i.rgba.iter().zip(&j.rgba).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f32 / i.rgba.len() as f32); }
}
