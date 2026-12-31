//! Drawing on top of the game's picture, from [`Mod::draw`](crate::Mod::draw): words, pictures, shapes, and things that stand
//! in the world.
//!
//! The screen is 480 high and [`width`] wide (854 on a wide screen, 640 otherwise), with 0, 0 at the top left. Words and
//! pictures are described in one line and drawn at its end:
//!
//! ```ignore
//! draw::text(20., 20., text!("lap {lap}")).size(30.).color(Color::YELLOW);
//! draw::picture(400., 20., picture!("coin")).size(32., 32.);
//! draw::sprite(place, 200., picture!("coin")).squeeze(self.turn.cos());
//! draw::label(who.position() + Vec3::UP * 250., who);
//! ```
use crate::{camera, font, math::{Lerp, PI, Vec2, Vec3, cos, sin, vec2}, mem, places};
use alloc::{format, string::String, vec::Vec};
use core::{fmt::Display, ptr::write_volatile};

/// A colour as `0xRRGGBBAA`; AA is how solid it is.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(transparent)]
pub struct Color(pub u32);
impl Color {
    pub const WHITE: Color = Color(0xFFFF_FFFF);
    pub const BLACK: Color = Color(0x0000_00FF);
    pub const GREY: Color = Color(0x9A_A0_A8_FF);
    pub const RED: Color = Color(0xE5_48_4D_FF);
    pub const ORANGE: Color = Color(0xF7_8B_2D_FF);
    pub const YELLOW: Color = Color(0xFF_C5_3D_FF);
    pub const GREEN: Color = Color(0x46_C8_6E_FF);
    pub const CYAN: Color = Color(0x3F_C9_D8_FF);
    pub const BLUE: Color = Color(0x4D_8D_F6_FF);
    pub const PURPLE: Color = Color(0x9B_6C_F2_FF);
    pub const PINK: Color = Color(0xF0_6A_B4_FF);
    /// A see-through black, to put words on.
    pub const SHADE: Color = Color(0x0000_00B0);
    pub const CLEAR: Color = Color(0);
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color { Color::rgba(r, g, b, 255) }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color { Color((r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | a as u32) }
    /// Around the rainbow: 0 red, a third green, two thirds blue, 1 red again.
    pub fn hue(h: f32) -> Color {
        let part = |shift: f32| { let k = crate::math::Float::fract(h + shift) * 6.; (((k - 3.).abs() - 1.).clamp(0., 1.) * 255.) as u8 };
        Color::rgb(part(0.), part(2. / 3.), part(1. / 3.))
    }
    /// How solid it is, from 0 to 1.
    pub fn alpha(self) -> f32 { (self.0 & 0xFF) as f32 / 255. }
    /// The same colour, more or less solid: 0.5 is half as solid as it was.
    pub fn fade(self, by: f32) -> Color { Color(self.0 & !0xFF | ((self.0 & 0xFF) as f32 * by.clamp(0., 1.)) as u32) }
}
impl Lerp for Color {
    fn lerp(self, to: Color, t: f32) -> Color { Color((0..4).fold(0, |o, i| { let c = |v: u32| (v >> (8 * i) & 0xFF) as f32; o | (c(self.0).lerp(c(to.0), t).clamp(0., 255.) as u32) << (8 * i) })) }
}
/// How wide the screen is: 854 or 640.
pub fn width() -> f32 {
    let wide = mem::pointer(places::system()).and_then(|s| mem::read::<u32>(s + 0x58));
    if wide == Some(0) { 640. } else { 854. }
}

#[doc(hidden)]
#[repr(C, align(32))]
pub struct Aligned<const N: usize>(pub [u8; N]);
/// Four by four dots, the way the console wants them.
#[repr(C, align(32))]
#[derive(Clone, PartialEq)]
struct Tile([u32; 16]);
/// The pictures of [`Picture::new`]. Gone together with the memory they are in.
static mut MADE: Vec<Picture> = Vec::new();
/// A picture ready to draw. [`picture!`](crate::picture) makes one from a PNG file.
#[derive(Clone, Copy)]
pub struct Picture { at: u32, wide: u16, high: u16, format: u8 }
impl Picture {
    // width, height and format, then the dots from byte 32 on
    #[doc(hidden)]
    pub fn made(file: &'static [u8]) -> Picture {
        let n = |i: usize| u16::from_be_bytes([file[i], file[i + 1]]);
        Picture { at: file.as_ptr() as u32 + 32, wide: n(0), high: n(2), format: n(4) as u8 }
    }
    /// A picture made while the game runs: `dot` is asked for the colour of every one of its dots. Best done once, in `load`;
    /// asking for the same picture again gives the one there is. One that moves is painted over with [`Picture::redraw`].
    pub fn new(wide: u32, high: u32, dot: impl FnMut(u32, u32) -> Color) -> Picture {
        let (wide, high) = (wide.clamp(1, 1024), high.clamp(1, 1024));
        let tiles = Self::paint(wide, high, dot);
        let made = unsafe { &mut *&raw mut MADE };
        let there = made.iter().find(|p| (p.wide as u32, p.high as u32) == (wide, high) && unsafe { core::slice::from_raw_parts(p.at as *const Tile, tiles.len()) } == &tiles[..]);
        if let Some(p) = there { return *p; }
        let l: &'static mut [Tile] = tiles.leak();
        crate::host::code_changed(l.as_ptr() as u32, size_of_val(l) as u32);
        let p = Picture { at: l.as_ptr() as u32, wide: wide as u16, high: high as u16, format: 6 };
        made.push(p);
        p
    }
    /// Paints a picture made with [`Picture::new`] over, for one that moves. Pictures from files stay as they are.
    pub fn redraw(self, dot: impl FnMut(u32, u32) -> Color) {
        if self.format != 6 { return; }
        let tiles = Self::paint(self.wide as u32, self.high as u32, dot);
        unsafe {
            core::ptr::copy_nonoverlapping(tiles.as_ptr(), self.at as *mut Tile, tiles.len());
            // the graphics chip still remembers the old one
            CHIP.picture = 0;
        }
        crate::host::code_changed(self.at, size_of_val(&tiles[..]) as u32);
    }
    fn paint(wide: u32, high: u32, mut dot: impl FnMut(u32, u32) -> Color) -> Vec<Tile> {
        let mut tiles = Vec::with_capacity((wide.div_ceil(4) * high.div_ceil(4)) as usize);
        for ty in 0..high.div_ceil(4) { for tx in 0..wide.div_ceil(4) {
            // sixteen times solid and red, then sixteen times green and blue
            let mut t = Tile([0; 16]);
            for k in 0..16 {
                let c = dot((tx * 4 + k % 4).min(wide - 1), (ty * 4 + k / 4).min(high - 1)).0;
                let (i, shift) = (k as usize / 2, 16 * (1 - k % 2));
                t.0[i] |= ((c & 0xFF) << 8 | c >> 24) << shift;
                t.0[i + 8] |= (c >> 8 & 0xFFFF) << shift;
            }
            tiles.push(t);
        } }
        tiles
    }
    pub fn width(self) -> f32 { self.wide as f32 }
    pub fn height(self) -> f32 { self.high as f32 }
}
fn letters() -> Picture { Picture { at: font::DOTS.0.as_ptr() as u32, wide: font::WIDE as u16, high: font::HIGH as u16, format: 0 } }

const PIPE: usize = 0xCC00_8000;
fn w8(v: u8) { unsafe { write_volatile(PIPE as *mut u8, v) } }
fn w16(v: u16) { unsafe { write_volatile(PIPE as *mut u16, v) } }
fn w32(v: u32) { unsafe { write_volatile(PIPE as *mut u32, v) } }
fn wf(v: f32) { unsafe { write_volatile(PIPE as *mut f32, v) } }
fn bp(reg: u32, v: u32) { w8(0x61); w32(reg << 24 | v & 0xFF_FFFF); }
fn cp(reg: u8, v: u32) { w8(8); w8(reg); w32(v); }
fn xf(reg: u16, v: &[u32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); for x in v { w32(*x); } }
fn xff(reg: u16, v: &[f32]) { w8(0x10); w16(v.len() as u16 - 1); w16(reg); for x in v { wf(*x); } }

/// What the graphics chip is set up for: nothing when it isn't the time to draw.
#[derive(Clone, Copy)]
struct Chip { ready: bool, set: bool, /** Address of the picture, 1 for none. */ picture: u32, /** The camera's number and whether things in front cover it. */ world: Option<(u32, bool)> }
static mut CHIP: Chip = Chip { ready: false, set: false, picture: 0, world: None };
/// Between these two the mods may draw.
#[doc(hidden)]
pub fn begin_frame() { unsafe { CHIP = Chip { ready: true, set: false, picture: 0, world: None } } }
#[doc(hidden)]
pub fn end_frame() { unsafe { CHIP.ready = false } }

const FLAT: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
/// The part of the picture that is drawn to, in units of the screen.
fn window(x: f32, y: f32, w: f32, h: f32) {
    let (sx, sy) = (608. / width(), 456. / 480.);
    let (x, y, w, h) = (x * sx, y * sy, w * sx, h * sy);
    xff(0x101A, &[w / 2., -h / 2., 16777215., x + w / 2. + 342., y + h / 2. + 342., 16777215.]);
    let (l, t, r, b) = (342 + x as u32, 342 + y as u32, 342 + (x + w) as u32 - 1, 342 + (y + h) as u32 - 1);
    bp(0x20, l << 12 | t);
    bp(0x21, r << 12 | b);
}
/// On to the flat screen.
fn screen() {
    window(0., 0., width(), 480.);
    xff(0x1020, &[2. / width(), -1., -2. / 480., 1., -1., 0.]);
    xf(0x1026, &[1]);
    xff(0, &FLAT);
    bp(0x40, 0);
}
/// Into the world as a camera sees it.
fn world(v: &camera::View, covered: bool) {
    window(v.x, v.y, v.w, v.h);
    let half = v.angle * PI / 360.;
    let c = cos(half) / sin(half);
    xff(0x1020, &[c * v.h / v.w * v.stretch, 0., c, 0., -v.near / (v.far - v.near), -v.far * v.near / (v.far - v.near)]);
    xf(0x1026, &[0]);
    xff(0, &v.matrix);
    bp(0x40, if covered { 1 | 3 << 1 } else { 0 });
}
/// Gets the chip ready for a shape. False when nothing may be drawn now.
fn ready(picture: Option<Picture>, at: Option<(&camera::View, bool)>) -> bool {
    let chip = unsafe { &mut *&raw mut CHIP };
    if !chip.ready { return false; }
    if !chip.set {
        chip.set = true;
        bp(0x59, 171 << 10 | 171);
        screen();
        xff(0xF0, &FLAT);
        xf(0x1018, &[60 << 6, 0]);
        cp(0x30, 60 << 6);
        cp(0x40, 0);
        // colours come from the corners, unlit
        xf(0x1008, &[1 | 1 << 4]);
        xf(0x1009, &[1]);
        xf(0x100E, &[1]);
        xf(0x1010, &[1]);
        xf(0x1012, &[0]);
        xf(0x103F, &[1]);
        xf(0x1040, &[5 << 7]);
        // a corner: place, colour, place in the picture
        cp(0x50, 1 << 9 | 1 << 13);
        cp(0x60, 1);
        cp(0x77, 1 | 4 << 1 | 1 << 13 | 5 << 14 | 1 << 21 | 4 << 22 | 1 << 30);
        cp(0x87, 1 << 31);
        cp(0x97, 0);
        bp(0x00, 1 | 1 << 4);
        bp(0x10, 0);
        bp(0xF3, 7 << 16 | 7 << 19);
        bp(0x41, 1 | 1 << 3 | 5 << 5 | 4 << 8);
        bp(0x42, 0);
        bp(0xF1, 0);
    }
    let want = at.map(|(v, covered)| (v.number, covered));
    if want != chip.world {
        chip.world = want;
        match at { Some((v, covered)) => world(v, covered), None => screen() }
    }
    let address = picture.map_or(1, |p| p.at);
    if address != chip.picture {
        chip.picture = address;
        match picture {
            None => {
                bp(0x28, 0);
                bp(0xC0, 15 << 12 | 15 << 8 | 15 << 4 | 10 | 1 << 19);
                bp(0xC1, 7 << 13 | 7 << 10 | 7 << 7 | 5 << 4 | 1 << 19);
            }
            Some(p) => {
                let (w, h) = (p.wide as u32, p.high as u32);
                bp(0x28, 1 << 6);
                bp(0x80, 1 << 4 | 4 << 5);
                bp(0x84, 0);
                bp(0x88, (w - 1) | (h - 1) << 10 | (p.format as u32) << 20);
                bp(0x8C, 3 << 15 | 3 << 18);
                bp(0x90, 0x4000 | 3 << 15 | 3 << 18);
                bp(0x94, (p.at & 0x3FFF_FFFF) >> 5);
                bp(0x30, w - 1);
                bp(0x31, h - 1);
                // letters only bring their shape, pictures bring colour too
                bp(0xC0, if p.format == 0 { 10 | 15 << 4 | 15 << 8 } else { 15 | 10 << 4 | 8 << 8 } | 15 << 12 | 1 << 19);
                bp(0xC1, 7 << 4 | 5 << 7 | 4 << 10 | 7 << 13 | 1 << 19);
                bp(0x66, 0x1000);
                bp(0x66, 0x1100);
            }
        }
    }
    true
}
fn corner(p: Vec3, c: Color, u: f32, v: f32) { wf(p.x); wf(p.y); wf(p.z); w32(c.0); wf(u); wf(v); }
fn flat(x: f32, y: f32) -> Vec3 { Vec3::new(x, y, 0.) }
const QUADS: u8 = 0x87;
const STRIP: u8 = 0x9F;
const FAN: u8 = 0xA7;
fn begin(kind: u8, corners: usize) { w8(kind); w16(corners as u16); }

/// Any shape whose edge never bends inwards, corner after corner. At least three.
pub fn shape<P: Into<Vec2> + Copy>(corners: &[P], c: Color) {
    if corners.len() < 3 || corners.len() > 0xFFFF || !ready(None, None) { return; }
    begin(FAN, corners.len());
    for p in corners { let p: Vec2 = (*p).into(); corner(flat(p.x, p.y), c, 0., 0.); }
}
pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) { gradient(x, y, w, h, c, c); }
/// A rectangle that goes from one colour at the top to another at the bottom.
pub fn gradient(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color) {
    if !ready(None, None) { return; }
    begin(QUADS, 4);
    for (x, y, c) in [(x, y, top), (x + w, y, top), (x + w, y + h, bottom), (x, y + h, bottom)] { corner(flat(x, y), c, 0., 0.); }
}
/// A rectangle with round corners.
pub fn panel(x: f32, y: f32, w: f32, h: f32, round: f32, c: Color) {
    let r = round.min(w / 2.).min(h / 2.).max(0.);
    if !ready(None, None) { return; }
    begin(FAN, 28);
    for (k, (cx, cy)) in [(x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r), (x + w - r, y + r)].into_iter().enumerate() {
        for i in 0..7 { let p = vec2(cx, cy) + Vec2::facing(PI / 2. * (k as f32 + i as f32 / 6.)) * r; corner(flat(p.x, p.y), c, 0., 0.); }
    }
}
/// Only the edge of a rectangle.
pub fn frame(x: f32, y: f32, w: f32, h: f32, thick: f32, c: Color) {
    rect(x, y, w, thick, c);
    rect(x, y + h - thick, w, thick, c);
    rect(x, y + thick, thick, h - 2. * thick, c);
    rect(x + w - thick, y + thick, thick, h - 2. * thick, c);
}
/// A bar that is full at 1 and empty at 0.
pub fn bar(x: f32, y: f32, w: f32, h: f32, full: f32, c: Color) {
    panel(x, y, w, h, h / 2., Color::SHADE);
    let full = if full > 0. { full.min(1.) } else { return };
    panel(x + 2., y + 2., ((w - 4.) * full).max(h - 4.), h - 4., h / 2., c);
}
/// A line of the given thickness.
pub fn line(a: impl Into<Vec2>, b: impl Into<Vec2>, thick: f32, c: Color) {
    let (a, b) = (a.into(), b.into());
    let way = (b - a).normalize() * (thick / 2.);
    if way == Vec2::ZERO { return; }
    let side = vec2(-way.y, way.x);
    shape(&[a + side, b + side, b - side, a - side], c);
}
/// A filled circle.
pub fn circle(at: impl Into<Vec2>, radius: f32, c: Color) { pie(at, radius, 1., c); }
/// The part `full` of a circle, clockwise from the top: 0.25 is a quarter.
pub fn pie(at: impl Into<Vec2>, radius: f32, full: f32, c: Color) {
    let (at, full) = (at.into(), full.clamp(0., 1.));
    if !(full > 0.) || !ready(None, None) { return; }
    let n = steps(radius);
    begin(FAN, n + 2);
    corner(flat(at.x, at.y), c, 0., 0.);
    for i in 0..=n { let p = at + Vec2::facing(PI * (2. * full * i as f32 / n as f32 - 0.5)) * radius; corner(flat(p.x, p.y), c, 0., 0.); }
}
/// The part `full` of a ring, clockwise from the top; `radius` is its outer edge.
pub fn ring(at: impl Into<Vec2>, radius: f32, thick: f32, full: f32, c: Color) {
    let (at, full) = (at.into(), full.clamp(0., 1.));
    if !(full > 0.) || !ready(None, None) { return; }
    let n = steps(radius);
    begin(STRIP, 2 * n + 2);
    for i in 0..=n { let way = Vec2::facing(PI * (2. * full * i as f32 / n as f32 - 0.5)); for r in [radius, radius - thick] { let p = at + way * r; corner(flat(p.x, p.y), c, 0., 0.); } }
}
fn steps(radius: f32) -> usize { (radius as usize / 2 + 12).min(96) }

/// Words about to be drawn: at the end of the line that made them, or when this is dropped.
pub struct Text { what: String, place: Place, size: f32, color: Color, align: f32, down: f32, plain: bool, covered: bool }
#[derive(Clone, Copy)]
enum Place { Screen(f32, f32), World(Vec3) }
/// Words with their top left corner at `x`, `y`: `"Hello"`, a number, or [`text!`](crate::text)`("lap {lap}")`. A `\n` begins a new line.
pub fn text(x: f32, y: f32, what: impl Display) -> Text { Text { what: format!("{what}"), place: Place::Screen(x, y), size: 20., color: Color::WHITE, align: 0., down: 0., plain: false, covered: false } }
/// Words at a place in the world, always the same size and readable through everything. In split screen everyone sees them.
pub fn label(at: Vec3, what: impl Display) -> Text { let mut t = text(0., 0., what).center().middle(); t.place = Place::World(at); t }
impl Text {
    /// How large the letters are; 20 if not said.
    pub fn size(mut self, size: f32) -> Self { self.size = size; self }
    pub fn color(mut self, c: Color) -> Self { self.color = c; self }
    /// `x` is the middle instead of the left end.
    pub fn center(mut self) -> Self { self.align = 0.5; self }
    /// `x` is the right end.
    pub fn right(mut self) -> Self { self.align = 1.; self }
    /// `y` is the middle instead of the top.
    pub fn middle(mut self) -> Self { self.down = 0.5; self }
    /// Without the dark edge.
    pub fn plain(mut self) -> Self { self.plain = true; self }
    /// Hidden by what is in front of it, for a [`label`].
    pub fn covered(mut self) -> Self { self.covered = true; self }
    /// How wide it will be.
    pub fn width(&self) -> f32 { self.what.split('\n').map(|l| wide(l, self.size)).fold(0., f32::max) }
    pub fn height(&self) -> f32 { self.what.split('\n').count() as f32 * self.size * font::LINE / font::SIZE }
    fn put(&self, x: f32, y: f32) {
        let k = self.size / font::SIZE;
        let y = y - self.down * self.height();
        for (n, l) in self.what.split('\n').enumerate() {
            let x = x - self.align * wide(l, self.size);
            let y = y + n as f32 * font::LINE * k;
            // the edge: the same letters in black, a little off to all sides
            let edge = Color(self.color.0 & 0xFF);
            let d = (self.size * 0.045).max(0.8);
            if !self.plain { for (dx, dy) in [(-d, -d), (d, -d), (-d, d), (d, d), (0., d * 2.)] { letter_row(l, x + dx, y + dy, k, edge.fade(0.75)); } }
            letter_row(l, x, y, k, self.color);
        }
    }
}
impl Drop for Text {
    fn drop(&mut self) {
        match self.place {
            Place::Screen(x, y) => self.put(x, y),
            Place::World(at) => camera::each_view(|v| if let Some(s) = v.spot(at) && (!self.covered || crate::ground::clear(v.position(), at)) { self.put(s.x, s.y); }),
        }
    }
}
fn glyph(c: char) -> Option<&'static (u16, u8, u8, u8, u8)> {
    let i = match c as usize { n @ 33..=126 => n - 33, n @ 0xA1..=0xFF => n - 0xA1 + 94, _ => return None };
    font::LETTERS.get(i)
}
fn advance(c: char) -> f32 { if c == ' ' { font::SPACE } else { glyph(c).or(glyph('?')).map_or(0., |g| g.4 as f32 / 4.) } }
fn wide(l: &str, size: f32) -> f32 { l.chars().map(advance).sum::<f32>() * size / font::SIZE }
fn letter_row(l: &str, x: f32, y: f32, k: f32, c: Color) {
    let shown = l.chars().filter(|c| *c != ' ').count().min(4000);
    if shown == 0 || !ready(Some(letters()), None) { return; }
    let mut at = x;
    begin(QUADS, 4 * shown);
    let mut left = shown;
    for ch in l.chars() {
        if ch != ' ' && left > 0 && let Some(g) = glyph(ch).or(glyph('?')) {
            left -= 1;
            let (px, py, w) = (g.0 as f32, g.1 as f32, g.2 as f32);
            let (l, r) = (at - g.3 as f32 * k, at + (w - g.3 as f32) * k);
            let (u, v) = ([px / font::WIDE as f32, (px + w) / font::WIDE as f32], [py / font::HIGH as f32, (py + font::LINE) / font::HIGH as f32]);
            for (x, y, s, t) in [(l, y, u[0], v[0]), (r, y, u[1], v[0]), (r, y + font::LINE * k, u[1], v[1]), (l, y + font::LINE * k, u[0], v[1])] { corner(flat(x, y), c, s, t); }
        }
        at += advance(ch) * k;
    }
}

/// A picture about to be drawn: at the end of the line that made it, or when this is dropped.
pub struct Shown { p: Picture, place: Place, w: f32, h: f32, color: Color, turn: f32, center: bool, covered: bool, part: [f32; 4] }
/// A picture with its top left corner at `x`, `y`, as large as it is.
pub fn picture(x: f32, y: f32, p: Picture) -> Shown { Shown { p, place: Place::Screen(x, y), w: p.width(), h: p.height(), color: Color::WHITE, turn: 0., center: false, covered: false, part: [0., 0., 1., 1.] } }
/// A picture standing in the world, `high` units high, with its middle at `at`, turned to whoever looks. What is in front hides it.
pub fn sprite(at: Vec3, high: f32, p: Picture) -> Shown { let mut s = picture(0., 0., p).size(high * p.width() / p.height(), high).center(); (s.place, s.covered) = (Place::World(at), true); s }
impl Shown {
    pub fn size(mut self, w: f32, h: f32) -> Self { (self.w, self.h) = (w, h); self }
    /// So many times as large.
    pub fn scale(mut self, by: f32) -> Self { self.w *= by; self.h *= by; self }
    /// Narrower, down to 0; below zero from behind. With the cosine of an angle that goes up, it spins like a coin.
    pub fn squeeze(mut self, by: f32) -> Self { self.w *= by; self.center = true; self }
    /// `x`, `y` is the middle.
    pub fn center(mut self) -> Self { self.center = true; self }
    /// Coloured: white changes nothing, `Color::WHITE.fade(0.5)` makes it half see-through.
    pub fn color(mut self, c: Color) -> Self { self.color = c; self }
    /// Turned clockwise around its middle.
    pub fn turn(mut self, angle: f32) -> Self { self.turn = angle; self }
    /// Only a part of it, for several pictures in one file: from the left and the top, how wide and high, each from 0 to 1.
    pub fn part(mut self, x: f32, y: f32, w: f32, h: f32) -> Self { self.part = [x, y, x + w, y + h]; self }
    /// Seen through everything, for a [`sprite`].
    pub fn on_top(mut self) -> Self { self.covered = false; self }
    fn corners(&self) -> [(f32, f32, f32, f32); 4] {
        let ([l, t, r, b], (s, c)) = (self.part, (sin(self.turn), cos(self.turn)));
        [(-0.5, -0.5, l, t), (0.5, -0.5, r, t), (0.5, 0.5, r, b), (-0.5, 0.5, l, b)].map(|(x, y, u, v)| { let (x, y) = (x * self.w, y * self.h); (x * c - y * s, x * s + y * c, u, v) })
    }
}
impl Drop for Shown {
    fn drop(&mut self) {
        match self.place {
            Place::Screen(x, y) => {
                if !ready(Some(self.p), None) { return; }
                let (x, y) = if self.center { (x, y) } else { (x + self.w / 2., y + self.h / 2.) };
                begin(QUADS, 4);
                for (dx, dy, u, v) in self.corners() { corner(flat(x + dx, y + dy), self.color, u, v); }
            }
            Place::World(at) => camera::each_view(|view| {
                if !at.is_finite() || !ready(Some(self.p), Some((view, self.covered))) { return; }
                begin(QUADS, 4);
                for (dx, dy, u, v) in self.corners() { corner(at + view.right() * dx - view.up() * dy, self.color, u, v); }
            }),
        }
    }
}

/// A flat shape in the world, corner after corner, seen from both sides. What is in front hides it.
pub fn surface(corners: &[Vec3], c: Color) {
    if corners.len() < 3 || corners.len() > 0xFFFF || corners.iter().any(|p| !p.is_finite()) { return; }
    camera::each_view(|v| {
        if !ready(None, Some((v, true))) { return; }
        begin(FAN, corners.len());
        for p in corners { corner(*p, c, 0., 0.); }
    });
}
/// A line from place to place in the world, `thick` units thick.
pub fn path(points: &[Vec3], thick: f32, c: Color) {
    if points.iter().any(|p| !p.is_finite()) { return; }
    camera::each_view(|v| for l in points.windows(2) {
        let side = (l[1] - l[0]).cross(v.position() - l[0]).normalize() * (thick / 2.);
        if side == Vec3::ZERO || !ready(None, Some((v, true))) { continue; }
        begin(QUADS, 4);
        for p in [l[0] + side, l[1] + side, l[1] - side, l[0] - side] { corner(p, c, 0., 0.); }
    });
}
/// A ring lying in the world around `at`; `radius` is its outer edge.
pub fn circle_on_ground(at: Vec3, radius: f32, thick: f32, c: Color) {
    if !at.is_finite() { return; }
    camera::each_view(|v| {
        if !ready(None, Some((v, true))) { return; }
        begin(STRIP, 66);
        for i in 0..=32 { for r in [radius, radius - thick] { corner(at + Vec3::facing(i as f32 * PI / 16.) * r, c, 0., 0.); } }
    });
}
/// A beam of light standing at a place in the world, fading out upwards, to mark it from afar.
pub fn beam(at: Vec3, wide: f32, high: f32, c: Color) {
    if !at.is_finite() { return; }
    camera::each_view(|v| {
        let side = (at - v.position()).cross(Vec3::UP).normalize() * (wide / 2.);
        if !ready(None, Some((v, true))) { return; }
        let top = Vec3::UP * high;
        begin(QUADS, 8);
        for (a, b, ca, cb) in [(-1., 0., Color(c.0 & !0xFF), c), (0., 1., c, Color(c.0 & !0xFF))] {
            corner(at + side * a, ca, 0., 0.);
            corner(at + side * b, cb, 0., 0.);
            corner(at + side * b + top, Color(c.0 & !0xFF), 0., 0.);
            corner(at + side * a + top, Color(c.0 & !0xFF), 0., 0.);
        }
    });
}

static mut SAID: Option<(String, u32)> = None;
#[doc(hidden)]
pub fn announce(what: core::fmt::Arguments) { unsafe { SAID = Some((format!("{what}"), crate::time::clock())) } }
/// Draws what [`announce!`](crate::announce) said.
pub(crate) fn announced() {
    let Some((what, from)) = (unsafe { &*&raw const SAID }) else { return };
    let gone = crate::time::clock().saturating_sub(*from) as f32 / 60.;
    if gone > 2.5 { unsafe { SAID = None } return; }
    let grow = crate::time::Ease::Over.at((gone / 0.25).min(1.));
    let mut t = text(width() / 2., 150., what).size(54. * grow.max(0.05)).color(Color::WHITE.fade((2.5 - gone) / 0.4)).center().middle();
    // long ones are made to fit
    let room = width() - 60.;
    if t.width() > room { t.size *= room / t.width(); }
}
