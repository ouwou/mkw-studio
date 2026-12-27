//! Gives every particle source two fixed colours, through the same reader and writer the app uses. `tint <in.szs> <out.szs>`
use mkw_formats::{archive::Archive, breff::Effects};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut z = Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let l: Vec<String> = z.entries.iter().filter(|e| e.data.is_some() && e.path.ends_with(".breff")).map(|e| e.path.clone()).collect();
    for p in l {
        let mut f = Effects::parse(z.get(&p).unwrap()).unwrap();
        for e in &mut f.list {
            e.look[..3].copy_from_slice(&[0, 255, 0]);
            e.look[4..7].copy_from_slice(&[255, 0, 0]);
            for t in e.tracks[0].list.iter_mut().filter(|t| t.is_colour() && t.target() % 4 == 0 && t.target() < 8 && !t.random()) {
                let first = t.target() == 0;
                let parts = t.parts();
                let p: Vec<_> = t.points().into_iter().map(|(z, _)| (z, parts.iter().map(|i| if *i == usize::from(first) { 255. } else { 0. }).collect())).collect();
                t.set_points(&p);
            }
        }
        z.set(&p, f.write());
    }
    std::fs::write(&a[2], mkw_formats::archive::yaz0_pack(&z.write(), 16)).unwrap();
}
