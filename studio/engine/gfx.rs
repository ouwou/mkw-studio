//! Draws flat and textured rectangles straight to the graphics chip at the end of a frame.
use core::ptr::write_volatile;

const PIPE: usize = 0xCC00_8000;
fn w8(v: u8) { unsafe { write_volatile(PIPE as *mut u8, v) } }
fn w16(v: u16) { unsafe { write_volatile(PIPE as *mut u16, v) } }
fn w32(v: u32) { unsafe { write_volatile(PIPE as *mut u32, v) } }
fn wf(v: f32) { unsafe { write_volatile(PIPE as *mut f32, v) } }
fn bp(reg: u32, v: u32) { w8(0x61); w32(reg << 24 | v & 0xFF_FFFF); }
fn cp(reg: u8, v: u32) { w8(8); w8(reg); w32(v); }
fn xf(reg: u16, v: &[u32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); v.iter().for_each(|x| w32(*x)); }
fn xff(reg: u16, v: &[f32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); v.iter().for_each(|x| wf(*x)); }

#[derive(Clone, Copy)]
pub struct Tex { pub addr: u32, pub w: u32, pub h: u32, pub fmt: u32 }
/// Rectangle in screen units: the screen is always 480 high.
#[derive(Clone, Copy)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

pub fn begin(wide: f32) {
    // the whole picture, 608 by 456
    xff(0x101A, &[304., -228., 16777215., 304. + 342., 228. + 342., 16777215.]);
    bp(0x20, 342 << 12 | 342);
    bp(0x21, (342 + 607) << 12 | (342 + 455));
    bp(0x59, 171 << 10 | 171);
    xff(0x1020, &[2. / wide, -1., -2. / 480., 1., -1., 0.]);
    xf(0x1026, &[1]);
    xff(0, &[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]);
    xff(0xF0, &[1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]);
    xf(0x1018, &[60 << 6, 0]);
    cp(0x30, 60 << 6);
    cp(0x40, 0);
    xf(0x1008, &[1 | 1 << 4]);
    xf(0x1009, &[1]);
    // colours come from the corners, unlit
    xf(0x100E, &[1]);
    xf(0x1010, &[1]);
    xf(0x1012, &[0]);
    xf(0x103F, &[1]);
    xf(0x1040, &[5 << 7]);
    cp(0x50, 1 << 9 | 1 << 13);
    cp(0x60, 1);
    cp(0x77, 4 << 1 | 1 << 13 | 5 << 14 | 1 << 21 | 4 << 22 | 1 << 30);
    cp(0x87, 1 << 31);
    cp(0x97, 0);
    bp(0x00, 1 | 1 << 4);
    bp(0x10, 0);
    bp(0x28, 1 << 6);
    // picture times colour
    bp(0xC1, 7 << 4 | 5 << 7 | 4 << 10 | 7 << 13 | 1 << 19);
    bp(0xF3, 7 << 16 | 7 << 19);
    bp(0x40, 0);
    bp(0x41, 1 | 1 << 3 | 5 << 5 | 4 << 8);
    bp(0x42, 0);
    bp(0xF1, 0);
}
pub fn bind(t: Tex) {
    bp(0x80, 1 << 4 | 4 << 5);
    bp(0x84, 0);
    bp(0x88, (t.w - 1) | (t.h - 1) << 10 | t.fmt << 20);
    bp(0x8C, 3 << 15 | 3 << 18);
    bp(0x90, 0x4000 | 3 << 15 | 3 << 18);
    bp(0x94, (t.addr & 0x3FFF_FFFF) >> 5);
    bp(0x30, t.w - 1);
    bp(0x31, t.h - 1);
    // letters only bring their shape, pictures bring colour too
    bp(0xC0, if t.fmt == 0 { 10 } else { 15 | 10 << 4 | 8 << 8 } | 15 << 12 | if t.fmt == 0 { 15 << 8 | 15 << 4 } else { 0 } | 1 << 19);
    bp(0x66, 0x1000);
    bp(0x66, 0x1100);
}
/// `c` is the colour at the top and at the bottom, `u` the part of the picture (left, top, right, bottom).
pub fn quad(r: R, c: [u32; 2], u: [f32; 4]) {
    w8(0x87);
    w16(4);
    for (x, y, s, t, c) in [(r.x, r.y, u[0], u[1], c[0]), (r.x + r.w, r.y, u[2], u[1], c[0]), (r.x + r.w, r.y + r.h, u[2], u[3], c[1]), (r.x, r.y + r.h, u[0], u[3], c[1])] { wf(x); wf(y); w32(c); wf(s); wf(t); }
}
/// Any four corners in one colour, for arrows.
pub fn shape(p: [(f32, f32); 4], c: u32, u: f32) {
    w8(0x87);
    w16(4);
    for (x, y) in p { wf(x); wf(y); w32(c); wf(u); wf(u); }
}
