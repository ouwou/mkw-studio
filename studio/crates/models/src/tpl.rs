//! Loose pictures (.tpl), used by the menus.
use crate::tex::{Image, decode, encode, palette, size};
type Res<T> = Result<T, String>;
fn n(b: &[u8], at: usize) -> Res<usize> { b.get(at..at + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize).ok_or_else(|| "The picture file is cut short.".into()) }
struct Place { w: usize, h: usize, fmt: u32, at: usize, colours: Option<(usize, usize, u32)> }
fn place(b: &[u8], i: usize) -> Res<Place> {
    if n(b, 0)? != 0x0020_AF30 { return Err("This isn't a picture file (TPL).".into()); }
    if i >= n(b, 4)? { return Err("There's no such picture in this file.".into()); }
    let row = n(b, 8)? + i * 8;
    let (h, p) = (n(b, row)?, n(b, row + 4)?);
    let colours = if p > 0 { Some((n(b, p + 8)?, n(b, p)? >> 16, n(b, p + 4)? as u32)) } else { None };
    Ok(Place { h: n(b, h)? >> 16, w: n(b, h)? & 0xFFFF, fmt: n(b, h + 4)? as u32, at: n(b, h + 8)?, colours })
}
pub fn count(b: &[u8]) -> usize { if n(b, 0) == Ok(0x0020_AF30) { n(b, 4).unwrap_or(0).min(64) } else { 0 } }
pub fn get(b: &[u8], i: usize) -> Res<Image> {
    let p = place(b, i)?;
    let pal = p.colours.and_then(|(at, c, f)| b.get(at..at + c * 2).map(|x| palette(f, x))).unwrap_or_default();
    decode(p.fmt, p.w, p.h, b.get(p.at..).ok_or("The picture file is cut short.")?, &pal)
}
/// Puts another picture of the same size in its place.
pub fn set(b: &mut Vec<u8>, i: usize, img: &Image) -> Res<()> {
    let p = place(b, i)?;
    if (img.w as usize, img.h as usize) != (p.w, p.h) { return Err(format!("The picture must be {} x {}.", p.w, p.h)); }
    // colours from a list can't take any picture, so the file is made anew without one
    if matches!(p.fmt, 8..=10) && count(b) == 1 { *b = make(img, 5)?; return Ok(()); }
    let d = encode(p.fmt, img)?;
    let to = b.get_mut(p.at..p.at + size(p.fmt, p.w, p.h)).ok_or("The picture file is cut short.")?;
    to.copy_from_slice(d.get(..to.len()).ok_or("The picture came out too small.")?);
    Ok(())
}
/// A new file with one picture.
pub fn make(img: &Image, fmt: u32) -> Res<Vec<u8>> {
    let mut o: Vec<u8> = [0x0020_AF30u32, 1, 12, 0x14, 0, img.h << 16 | img.w, fmt, 0x40, 0, 0, 1, 1].iter().flat_map(|v| v.to_be_bytes()).collect();
    o.resize(0x40, 0); o.extend(encode(fmt, img)?); Ok(o)
}
