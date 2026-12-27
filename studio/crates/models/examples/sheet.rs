//! Pictures of the "body" models in archives, side by side:  sheet out.png file.szs...
use mkw_formats::archive::Archive;
use mkw_models::{brres::{Brres, Model}, render::*};
use glam::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = a.len() - 1;
    let (w, h) = (300u32, 240u32);
    let cols = 6u32;
    let mut out = image::RgbaImage::new(w * cols, h * (n as u32).div_ceil(cols));
    let mut r = Renderer::headless().unwrap();
    for (k, f) in a[1..].iter().enumerate() {
        r.clear();
        let ar = Archive::parse(&std::fs::read(f).unwrap()).unwrap();
        let b = Brres::parse(ar.get("kart_model.brres").unwrap()).unwrap();
        let m = std::sync::Arc::new(Model::load(&b, Some("body"), &|_| None).unwrap());
        let (mid, big) = ((m.min + m.max) / 2., (m.max - m.min).length());
        let id = r.add(m);
        let back = vec3(0.6, 0.35, 0.7).normalize();
        let eye = mid + back * big * 1.1;
        let rt = (-back).cross(Vec3::Y).normalize();
        let look = Mat4::from_cols(rt.extend(0.), rt.cross(-back).extend(0.), back.extend(0.), Vec4::W).transpose();
        let v = View { clip: Mat4::perspective_infinite_reverse_rh(0.75, w as f32 / h as f32, 1.) * Mat4::look_to_rh(eye, -back, Vec3::Y), look, eye, style: Style::Rendered, cut: 1e9, back: [0.4, 0.45, 0.5, 1.] };
        let t = r.draw(0, [w, h], &v, &[Item { model: id, at: vec![Inst { m: Mat4::IDENTITY, mark: [0.; 4] }], sky: false }], &[], &[], 0.).0;
        let i = r.read(&t).unwrap();
        let mut i = image::RgbaImage::from_raw(i.w, i.h, i.rgba).unwrap();
        i.pixels_mut().for_each(|p| p.0[3] = 255);
        image::imageops::replace(&mut out, &i, (k as u32 % cols * w) as i64, (k as u32 / cols * h) as i64);
    }
    out.save(&a[0]).unwrap();
}
