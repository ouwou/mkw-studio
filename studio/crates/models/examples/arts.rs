//! Shows every picture the studio can paint, on one sheet. `arts <out.png>`
fn main() {
    let mut o = image::RgbaImage::new(256 * 6, 256 * 4);
    for (i, k) in mkw_models::art::KINDS.iter().enumerate() { let p = mkw_models::art::picture(k, 1).unwrap(); image::imageops::replace(&mut o, &image::RgbaImage::from_raw(p.w, p.h, p.rgba).unwrap(), (i as i64 % 6) * 256, (i as i64 / 6) * 256); }
    o.save(std::env::args().nth(1).unwrap()).unwrap();
}
