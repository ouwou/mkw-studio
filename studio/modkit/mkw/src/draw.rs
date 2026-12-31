//! Text and flat shapes on top of the game's picture. Only call these from [`Mod::draw`](crate::Mod::draw).
//!
//! The screen is 480 high and [`width`] wide (854 on a wide screen, 640 otherwise), with 0, 0 at the top left.
use crate::{font::FONT, mem, places};
use core::ptr::write_volatile;

/// A colour as `0xRRGGBBAA`.
#[derive(Clone, Copy, PartialEq)]
pub struct Color(pub u32);
impl Color {
    pub const WHITE: Color = Color(0xFFFF_FFFF);
    pub const BLACK: Color = Color(0x0000_00FF);
    pub const RED: Color = Color(0xE5_48_4D_FF);
    pub const GREEN: Color = Color(0x46_C8_6E_FF);
    pub const BLUE: Color = Color(0x4D_8D_F6_FF);
    pub const YELLOW: Color = Color(0xFF_C5_3D_FF);
    pub const SHADE: Color = Color(0x0000_00B0);
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color { Color((r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | a as u32) }
}
pub fn width() -> f32 {
    let wide = mem::pointer(places::system()).and_then(|s| mem::read::<u32>(s + 0x58));
    if wide == Some(0) { 640. } else { 854. }
}

const PIPE: usize = 0xCC00_8000;
fn w8(v: u8) { unsafe { write_volatile(PIPE as *mut u8, v) } }
fn w16(v: u16) { unsafe { write_volatile(PIPE as *mut u16, v) } }
fn w32(v: u32) { unsafe { write_volatile(PIPE as *mut u32, v) } }
fn wf(v: f32) { unsafe { write_volatile(PIPE as *mut f32, v) } }
fn bp(reg: u32, v: u32) { w8(0x61); w32(reg << 24 | v & 0xFF_FFFF); }
fn cp(reg: u8, v: u32) { w8(8); w8(reg); w32(v); }
fn xf(reg: u16, v: &[u32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); for x in v { w32(*x); } }
fn xff(reg: u16, v: &[f32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); for x in v { wf(*x); } }

static mut READY: bool = false;
#[doc(hidden)]
pub fn new_frame() { unsafe { READY = false } }
/// Whether anything was drawn since [`new_frame`].
#[doc(hidden)]
pub fn used() -> bool { unsafe { READY } }
/// Sets the graphics chip up for flat coloured shapes, once a frame.
fn begin() {
    if unsafe { READY } { return; }
    unsafe { READY = true }
    let wide = width();
    xff(0x101A, &[304., -228., 16777215., 304. + 342., 228. + 342., 16777215.]);
    bp(0x20, 342 << 12 | 342);
    bp(0x21, (342 + 607) << 12 | (342 + 455));
    bp(0x59, 171 << 10 | 171);
    xff(0x1020, &[2. / wide, -1., -2. / 480., 1., -1., 0.]);
    xf(0x1026, &[1]);
    xff(0, &[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]);
    xf(0x1018, &[60 << 6, 0]);
    cp(0x30, 60 << 6);
    cp(0x40, 0);
    // one colour from the corners, unlit, no picture
    xf(0x1008, &[1]);
    xf(0x1009, &[1]);
    xf(0x100E, &[1]);
    xf(0x1010, &[1]);
    xf(0x103F, &[0]);
    cp(0x50, 1 << 9 | 1 << 13);
    cp(0x60, 0);
    cp(0x77, 4 << 1 | 1 << 13 | 5 << 14 | 1 << 30);
    cp(0x87, 1 << 31);
    cp(0x97, 0);
    bp(0x00, 1 << 4);
    bp(0x10, 0);
    bp(0x28, 0);
    bp(0xC0, 15 << 12 | 15 << 8 | 15 << 4 | 10 | 1 << 19);
    bp(0xC1, 7 << 13 | 7 << 10 | 7 << 7 | 5 << 4 | 1 << 19);
    bp(0xF3, 7 << 16 | 7 << 19);
    bp(0x40, 0);
    bp(0x41, 1 | 1 << 3 | 5 << 5 | 4 << 8);
    bp(0x42, 0);
    bp(0xF1, 0);
}
fn corner(x: f32, y: f32, c: Color) { wf(x); wf(y); w32(c.0); }
/// Any four corners, going around.
pub fn shape(p: [(f32, f32); 4], c: Color) {
    begin();
    w8(0x87);
    w16(4);
    for (x, y) in p { corner(x, y, c); }
}
pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) { shape([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], c); }
/// A line of the given thickness.
pub fn line(a: (f32, f32), b: (f32, f32), thick: f32, c: Color) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = crate::math::sqrt(dx * dx + dy * dy);
    if n <= 0. { return; }
    let (x, y) = (-dy / n * thick / 2., dx / n * thick / 2.);
    shape([(a.0 + x, a.1 + y), (b.0 + x, b.1 + y), (b.0 - x, b.1 - y), (a.0 - x, a.1 - y)], c);
}
/// How wide `text` will be when written `size` high.
pub fn text_width(text: &str, size: f32) -> f32 { text.chars().count() as f32 * size * 5. / 7. }
/// Writes a line of text, `size` high, with a dark edge. Answers with where it ended.
pub fn text(x: f32, y: f32, size: f32, c: Color, text: &str) -> f32 {
    let dot = size / 7.;
    let mut at = x;
    for ch in text.chars() {
        let glyph = FONT[if (' '..'\u{80}').contains(&ch) { ch as usize - 32 } else { '?' as usize - 32 }];
        for (colour, shift) in [(Color(c.0 & 0xFF), dot * 0.6), (c, 0.)] {
            for row in 0..7 {
                let bits = glyph >> (4 * (6 - row)) & 15;
                for col in 0..4 {
                    if bits & (8 >> col) != 0 { rect(at + col as f32 * dot + shift, y + row as f32 * dot + shift, dot, dot, colour); }
                }
            }
        }
        at += 5. * dot;
    }
    at
}
/// A picture of your own: `pixels` are `0xRRGGBBAA`, row by row, `wide` to a row. Each pixel is drawn as a square
/// `scale` big, so keep pictures small. See-through pixels are left out.
pub fn picture(x: f32, y: f32, scale: f32, wide: usize, pixels: &[u32]) {
    if wide == 0 { return; }
    for (row, line) in pixels.chunks(wide).enumerate() {
        let mut from = 0;
        while from < line.len() {
            let mut to = from + 1;
            while to < line.len() && line[to] == line[from] { to += 1; }
            if line[from] & 0xFF != 0 { rect(x + from as f32 * scale, y + row as f32 * scale, (to - from) as f32 * scale, scale, Color(line[from])); }
            from = to;
        }
    }
}
