//! Makes the materials seen most slide, swap pictures and change colour, to try it in the game. `moving <in.szs> <out.szs>`
use mkw_formats::archive::Archive;
use mkw_models::{anim::*, brres::*, tex::Image};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut z = Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let mut b = Brres::parse(z.get("course_model.brres").unwrap()).unwrap();
    let m = Model::load(&b, None, &|_| None).unwrap();
    let mut l: Vec<usize> = (0..m.materials.len()).filter(|i| { let x = &m.materials[*i]; m.anims.slide_of(&x.name).is_none() && x.layers.first().is_some_and(|l| l.map == 0 && m.images.contains_key(&l.texture)) }).collect();
    l.sort_by_key(|i| std::cmp::Reverse(m.draws.iter().filter(|d| d.material == *i).map(|d| d.count).sum::<u32>()));
    let square = Image { w: 64, h: 64, rgba: (0..64 * 64).flat_map(|i| if (i % 64 / 16 + i / 64 / 16) % 2 == 0 { [255, 0, 200, 255] } else { [255, 255, 0, 255] }).collect() };
    b.put("Textures(NW4R)", "checker", Some(&new_picture("checker", &square, 14).unwrap())).unwrap();
    let mut n = m.anims.clone();
    for (k, i) in l.iter().take(24).enumerate() {
        let (x, t) = (&m.materials[*i], &m.materials[*i].layers[0]);
        let s = t.srt;
        println!("{k} {} {}", x.name, t.texture);
        n.put_slide(&m.name, &x.name, 0, vec![SlideTrack { material: x.name.clone(), layer: 0, curves: [s.scale.x, s.scale.y, s.rot, s.trans.x, s.trans.y].map(Curve::Fixed) }], &[(0, [0., 0.25, 0.])], None).unwrap();
        n.put_swap(&m.name, &x.name, vec![SwapTrack { material: x.name.clone(), layer: 0, steps: vec![(0., t.texture.clone(), String::new()), (120., "checker".into(), String::new()), (240., t.texture.clone(), String::new())] }], 240).unwrap();
    }
    n.save(&m.anims, &mut b).unwrap();
    println!("{} slides {} swaps", n.slides.len(), n.swaps.len());
    z.set("course_model.brres", b.bytes);
    std::fs::write(&a[2], z.write_szs()).unwrap();
}
