//! Reads, writes and compares every screen, movement, control and letter of the game, and draws one: screens <Scene/UI> <szs> <layout> <out.png> [movement] [moment]
use std::{collections::HashMap, sync::Arc};
use mkw_formats::archive::Archive;
use mkw_models::{font::Font, layout::*, tpl};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (mut n, mut bad, mut same) = ([0; 5], 0, 0);
    let mut shelf = Shelf::default();
    for e in std::fs::read_dir(&a[0]).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned(); if !name.ends_with(".szs") || name.as_bytes()[name.len() - 6] == b'_' { continue; }
        let f = Archive::parse(&std::fs::read(e.path()).unwrap()).unwrap();
        for x in &f.entries { let Some(d) = &x.data else { continue };
            let r = match x.path.rsplit('.').next().unwrap() {
                "brlyt" => { n[0] += 1; Layout::parse(d).map(|l| { let w = l.write(); if w == *d { same += 1; } else if n[0] < 9 { println!("{} differs {} {}", x.path, w.len(), d.len()); } Layout::parse(&w).as_ref() == Ok(&l) }) }
                "brlan" => { n[1] += 1; Anim::parse(d).map(|l| Anim::parse(&l.write()).as_ref() == Ok(&l)) }
                "brctr" => { n[2] += 1; Control::parse(d).map(|l| l.write() == *d) }
                "brfnt" => { n[3] += 1; Font::parse(d).and_then(|l| { let b = l.write()?; println!("{} {} signs, {} to {} bytes, format {}", x.path, l.signs.len(), d.len(), b.len(), l.format); let k = Font::parse(&b)?; shelf.fonts.insert(x.path.clone(), Arc::new(l.clone())); Ok(k.signs == l.signs && k.glyphs.len() == l.glyphs.len() && k.glyphs.iter().zip(&l.glyphs).all(|(a, b)| (a.left, a.wide, a.step) == (b.left, b.wide, b.step) && a.image.rgba.iter().zip(&b.image.rgba).all(|(p, q)| p.abs_diff(*q) < 20))) }) }
                _ => continue };
            if r != Ok(true) { bad += 1; if bad < 20 { println!("{name} {}: {r:?}", x.path); } }
        }
        if a.get(1) == Some(&name) { shelf.pics = pics(&f); }
    }
    println!("{n:?} files, {bad} bad, {same} layouts identical");
    let Some(szs) = a.get(1) else { return };
    let f = Archive::parse(&std::fs::read(format!("{}/{szs}", a[0])).unwrap()).unwrap();
    let mut l = Layout::parse(f.get(&a[2]).unwrap()).unwrap();
    if let Some(m) = a.get(4) { Anim::parse(f.get(m).unwrap()).unwrap().pose(&mut l, a[5].parse().unwrap()); }
    for (p, d) in l.panes() { println!("{}{} {} {:?} {:?}", "  ".repeat(d), String::from_utf8_lossy(&p.kind), p.name(), p.size(), p.text()); }
    let mut c = Canvas::new(l.size(), 2., [40, 60, 90, 255]); let t = std::time::Instant::now(); c.draw(&l, &shelf, glam::Mat4::IDENTITY, 1., &|_| None); println!("drawn in {:?}", t.elapsed());
    image::save_buffer(&a[3], &c.image.rgba, c.image.w, c.image.h, image::ExtendedColorType::Rgba8).unwrap();
}
fn pics(f: &Archive) -> HashMap<String, Arc<mkw_models::tex::Image>> { f.entries.iter().filter(|x| x.path.ends_with(".tpl")).filter_map(|x| Some((x.path.rsplit('/').next()?.to_owned(), Arc::new(tpl::get(x.data.as_ref()?, 0).ok()?)))).collect() }
