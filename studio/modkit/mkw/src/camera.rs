//! Where the players look from. Say it every frame for as long as the view should differ.
use crate::{held::{Held, hook_once}, math::{PI, Vec3, cos, sin}, mem, places, racer::{self, Racer}, raw::Regs};

static mut LOOK: [Held<(Vec3, Vec3)>; 12] = [Held::new(); 12];
static mut WIDEN: [Held<f32>; 12] = [Held::new(); 12];
static mut SHAKE: [Held<f32>; 12] = [Held::new(); 12];
static mut HOOKED: bool = false;

fn of(who: Racer) -> Option<u32> { mem::pointer(who.pointers()? + 0x24) }
extern "C" fn before_matrix(r: *mut Regs, _: u32) {
    let camera = unsafe { (*r).r[3] };
    let Some(who) = racer::players().find(|p| of(*p) == Some(camera)) else { return };
    unsafe {
        if let Some((from, at)) = LOOK[who].get() { mem::set_vec3(camera + 0x64, from); mem::set_vec3(camera + 0x70, at); }
        if let Some(by) = SHAKE[who].get() {
            let mut r = crate::rng::Rng::new(crate::time::clock() ^ who.0 as u32);
            let off = Vec3::new(r.between(-by, by), r.between(-by, by), r.between(-by, by));
            for o in [0x64, 0x70] { mem::set_vec3(camera + o, mem::vec3(camera + o) + off); }
        }
        if let Some(by) = WIDEN[who].get() { mem::write(camera + 0x120, by); }
    }
}
fn hook() { unsafe { hook_once(&mut HOOKED, places::camera_matrix(), before_matrix) } }

/// For this frame: where player 1 looks from, and at what.
pub fn look(from: Vec3, at: Vec3) { racer::player().look(from, at) }
/// For this frame: widens player 1's view by so many radians.
pub fn widen(angle: f32) { racer::player().widen_view(angle) }
/// For this frame: shakes player 1's view, up to so many units; 20 is a good knock.
pub fn shake(units: f32) { racer::player().shake_view(units) }
impl Racer {
    /// For this frame: where this player looks from, and at what.
    pub fn look(self, from: Vec3, at: Vec3) { if self.0 < 12 && from.is_finite() && at.is_finite() { unsafe { LOOK[self].set((from, at)) } hook(); } }
    /// For this frame: widens this player's view by so many radians.
    pub fn widen_view(self, angle: f32) { if self.0 < 12 && angle.is_finite() { unsafe { WIDEN[self].set(angle.to_degrees().clamp(-40., 80.)) } hook(); } }
    /// For this frame: shakes this player's view, up to so many units.
    pub fn shake_view(self, units: f32) { if self.0 < 12 && units.is_finite() { unsafe { SHAKE[self].set(units.abs().min(5000.)) } hook(); } }
}
/// Where player 1's camera is now.
pub fn position() -> Vec3 { of(racer::player()).map_or(Vec3::ZERO, |c| mem::vec3(c + 0x64)) }
/// The way it looks, 1 long.
pub fn direction() -> Vec3 { of(racer::player()).map_or(Vec3::ZERO, |c| (mem::vec3(c + 0x70) - mem::vec3(c + 0x64)).normalize()) }
/// Where a place in the world is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f32, pub y: f32, /** How large something 1 unit long is there. */ pub scale: f32 }
/// Where a place in the world is on the screen of [`draw`](crate::draw), as player 1 sees it. Nothing when it's behind the camera.
pub fn screen(at: Vec3) -> Option<Spot> { views().next()?.spot(at) }

/// What one player sees: a part of the screen, and the way the world gets there.
#[derive(Clone, Copy)]
pub struct View { pub number: u32, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub matrix: [f32; 12], pub angle: f32, pub near: f32, pub far: f32, /** For a picture whose sides aren't those of its part of the screen. */ pub stretch: f32, from: Vec3 }
fn views() -> impl Iterator<Item = View> {
    let n = if crate::race::active() { racer::players().count() } else { 0 };
    let wide = crate::draw::width();
    racer::players().take(if n > 4 { 0 } else { n }).enumerate().filter_map(move |(i, who)| {
        let c = of(who)?;
        let (row, column) = match n { 1 | 2 => (i, 0), _ => (i / 2, i % 2) };
        let (w, h) = (if n > 2 { wide / 2. } else { wide }, if n > 1 { 240. } else { 480. });
        let f = mem::pointer(c + 0x8C)?;
        let get = |o: u32| mem::read::<f32>(f + o).unwrap_or(0.);
        let (fw, fh, angle, near, far) = (get(8), get(12), get(0x10), get(0x18), get(0x1C));
        if !(fw > 0.) || !(fh > 0.) || !(1. ..179.).contains(&angle) || !(near > 0.) || !(far > near) { return None; }
        Some(View { number: i as u32, x: column as f32 * w, y: row as f32 * h, w, h, matrix: core::array::from_fn(|k| mem::read(c + 4 + 4 * k as u32).unwrap_or(0.)), angle, near, far, stretch: fh / fw * w / h, from: mem::vec3(c + 0x64) })
    })
}
/// Calls `f` for the picture of each player who shares the screen: one, two, three or four.
pub fn each_view(f: impl FnMut(&View)) { views().collect::<crate::vec::Vec<_>>().iter().for_each(f) }
impl View {
    pub fn position(&self) -> Vec3 { self.from }
    pub fn right(&self) -> Vec3 { Vec3::new(self.matrix[0], self.matrix[1], self.matrix[2]) }
    pub fn up(&self) -> Vec3 { Vec3::new(self.matrix[4], self.matrix[5], self.matrix[6]) }
    pub fn spot(&self, at: Vec3) -> Option<Spot> {
        let m = &self.matrix;
        let along = |r: usize| m[4 * r] * at.x + m[4 * r + 1] * at.y + m[4 * r + 2] * at.z + m[4 * r + 3];
        let (x, y, far) = (along(0), along(1), -along(2));
        if !(far > 10.) { return None; }
        let half = self.angle * PI / 360.;
        let scale = self.h / 2. * cos(half) / (sin(half) * far);
        Some(Spot { x: self.x + self.w / 2. + x * scale * self.stretch, y: self.y + self.h / 2. - y * scale, scale })
    }
}
