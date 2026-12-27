fn main() {
    use mkw_models::{anim::*, brres::*, tex::Image};
    let z = mkw_formats::archive::Archive::parse(&std::fs::read(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    for f in [0, 1, 2, 3, 4, 5, 6, 14] { for (w, h) in [(64, 64), (128, 32), (24, 20)] {
        let mut b = Brres::parse(z.get("course_model.brres").unwrap()).unwrap();
        let i = Image { w, h, rgba: (0..w * h).flat_map(|i| { let g = (i % w * 255 / w) as u8; [g, g, g, 255] }).collect() };
        b.put("Textures(NW4R)", "new", Some(&new_picture("new", &i, f).unwrap())).unwrap();
        let t = b.textures().into_iter().find(|t| t.name == "new").unwrap();
        match b.image(&t, "") { Ok(x) => println!("{f} {w}x{h}: off by {}", x.rgba.iter().zip(&i.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap()), Err(e) => println!("{f} {w}x{h}: {e} {t:?}") }
    } }
}
