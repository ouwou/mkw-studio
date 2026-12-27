//! shot <track.szs> <out.png> [eye x y z] [look x y z]
use std::sync::Arc;
use glam::{Mat4, Vec3};
use mkw_formats::{archive::Archive, kmp::*};
use mkw_models::{brres::*, render::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let ar = Archive::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let k = Kmp::parse(ar.get("course.kmp").unwrap()).unwrap();
    let mut r = Renderer::headless().unwrap();
    println!("gpu {:?}", t.elapsed());
    let mut items = vec![];
    let one = Inst { m: Mat4::IDENTITY, mark: [0.; 4] };
    for (n, sky) in [("vrcorn_model.brres", true), ("course_model.brres", false), ("course_d_model.brres", false)] {
        let Some(b) = ar.get(n) else { continue };
        match Brres::parse(b).and_then(|b| Model::load(&b, None, &|_| None)) {
            Ok(m) => { println!("{n}: {} verts {} draws {} mats {:?}..{:?} missing {:?} anim {}", m.verts.len(), m.draws.len(), m.materials.len(), m.min, m.max, m.missing, !m.anims.slides.is_empty()); items.push(Item { model: r.add(Arc::new(m)), at: vec![one], sky }); }
            Err(e) => println!("{n}: {e}"),
        }
    }
    let mut by = std::collections::BTreeMap::<String, Vec<Inst>>::new();
    for g in k.rows(b"GOBJ") {
        let Some(o) = mkw_formats::objects::get(get_u16(g, 0)) else { continue };
        let Some(f) = o.files.iter().find(|f| f.ends_with(".brres") && ar.get(f).is_some()) else { continue };
        let (p, q, s) = (get_vec(g, 4), get_vec(g, 16), get_vec(g, 28));
        by.entry(f.clone()).or_default().push(Inst { m: Mat4::from_translation(p.into()) * Mat4::from_rotation_z(q[2].to_radians()) * Mat4::from_rotation_y(q[1].to_radians()) * Mat4::from_rotation_x(q[0].to_radians()) * Mat4::from_scale(s.into()), mark: [0.; 4] });
    }
    for (f, at) in by { match Brres::parse(ar.get(&f).unwrap()).and_then(|b| Model::load(&b, None, &|_| None)) { Ok(m) => { println!("  {f} x{} missing {:?}", at.len(), m.missing); items.push(Item { model: r.add(Arc::new(m)), at, sky: false }) } Err(e) => println!("  {f}: {e}") } }
    println!("loaded {:?}", t.elapsed());
    let st = &k.rows(b"KTPT")[0];
    let yaw = get_f32(st, 16).to_radians();
    let f = Vec3::new(yaw.sin(), 0., yaw.cos());
    let s: Vec3 = get_vec(st, 0).into();
    let n: Vec<f32> = a[3..].iter().filter_map(|x| x.parse().ok()).collect();
    let (eye, to) = if n.len() == 6 { (Vec3::from_slice(&n), Vec3::from_slice(&n[3..])) } else { (s - f * 1800. + Vec3::Y * 900., s + f * 3000.) };
    let (w, h) = (1280, 720);
    let look = Mat4::look_at_rh(eye, to, Vec3::Y);
    let clip = Mat4::perspective_infinite_reverse_rh(1.1, w as f32 / h as f32, 20.) * look;
    let (tx, _) = r.draw(0, [w, h], &View { clip, look, eye, style: Style::Rendered, cut: 1e9, back: [0.4, 0.6, 0.8, 1.] }, &items, &[], &[], 1.);
    let i = r.read(&tx).unwrap();
    image::save_buffer(&a[2], &i.rgba, w, h, image::ColorType::Rgba8).unwrap();
    println!("done {:?} start {s} {f}", t.elapsed());
}
