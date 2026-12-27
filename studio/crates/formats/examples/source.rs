//! Prints everything about one particle source. `source <archive> <file in it> <name>`
use mkw_formats::{archive::Archive, breff::*, kmp::get_f32};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let z = Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let f = Effects::parse(z.get(&a[2]).unwrap()).unwrap();
    for e in f.list.iter().filter(|e| e.name == a[3]) {
        println!("{} pictures {:?} size {} {} stretch {} {} flags {:02x?} draw {:02x?} starts {:?}", e.name, e.textures(), get_f32(&e.look, 16), get_f32(&e.look, 20), get_f32(&e.look, 24), get_f32(&e.look, 28), &e.head[..16], &e.head[316..332], e.starts());
        println!("speeds {:?}", (56..132).step_by(4).map(|i| get_f32(&e.head, i)).collect::<Vec<_>>());
        for (g, t) in e.tracks.iter().enumerate().flat_map(|(g, t)| t.list.iter().map(move |t| (g, t))) { println!("  {g} {} parts {:?} frames {} names {:?} baked {} how {:02x} at 0 {:?} .5 {:?}\n     {:02x?}", t.plain(g), t.parts(), t.frames(), t.names(), t.baked(), t.0[4], t.at(0., 0.5), t.at(t.frames() as f32 / 2., 0.5), &t.0[..t.0.len().min(96)]); }
    }
    if let Some(b) = z.get(&a[2].replace(".breff", ".breft")) { println!("{:?}", pictures(b).unwrap().iter().map(|p| format!("{} {}x{} {}", p.name, p.w, p.h, p.format)).collect::<Vec<_>>()); }
}
