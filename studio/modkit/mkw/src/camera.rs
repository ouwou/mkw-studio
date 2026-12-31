//! The camera behind the first player. Call these every frame for as long as the view should differ.
use crate::{held::{Held, hook_once}, math::Vec3, mem, places, racer, raw::Regs};

static mut LOOK: Held<(Vec3, Vec3)> = Held::new();
static mut WIDEN: Held<f32> = Held::new();
static mut HOOKED: bool = false;

fn own() -> Option<u32> { mem::pointer(racer::player().pointers()? + 0x24) }
extern "C" fn before_matrix(r: *mut Regs, _: u32) {
    let camera = unsafe { (*r).r[3] };
    if Some(camera) != own() { return; }
    unsafe {
        if let Some((from, at)) = LOOK.get() {
            for (i, v) in [from.x, from.y, from.z, at.x, at.y, at.z].into_iter().enumerate() { mem::write(camera + 0x64 + 4 * i as u32, v); }
        }
        if let Some(by) = WIDEN.get() { mem::write(camera + 0x120, by); }
    }
}
fn hook() { unsafe { hook_once(&mut HOOKED, places::camera_matrix(), before_matrix) } }
/// Where the camera is and where it looks, for this frame.
pub fn look(from: Vec3, at: Vec3) { if from.is_finite() && at.is_finite() { unsafe { LOOK.set((from, at)) } hook(); } }
/// Widens the view by this many degrees, for this frame.
pub fn widen(degrees: f32) { if degrees.is_finite() { unsafe { WIDEN.set(degrees.clamp(-40., 80.)) } hook(); } }
/// Where the camera is now.
pub fn position() -> Vec3 { own().map_or(Vec3::ZERO, |c| Vec3::new(mem::read(c + 0x64).unwrap_or(0.), mem::read(c + 0x68).unwrap_or(0.), mem::read(c + 0x6C).unwrap_or(0.))) }
/// Where a place in the world is on the screen of [`draw`](crate::draw), and how large something 1 long is there. Nothing
/// when it's behind the camera.
pub fn screen(at: Vec3) -> Option<(f32, f32, f32)> {
    let c = own()?;
    let m = |i: u32| mem::read::<f32>(c + 4 + 4 * i);
    let along = |r: u32| Some(m(4 * r)? * at.x + m(4 * r + 1)? * at.y + m(4 * r + 2)? * at.z + m(4 * r + 3)?);
    let (x, y, far) = (along(0)?, along(1)?, -along(2)?);
    let view = mem::pointer(c + 0x8C)?;
    let (w, h, angle) = (mem::read::<f32>(view + 8)?, mem::read::<f32>(view + 12)?, mem::read::<f32>(view + 16)?);
    if !(far > 10.) || !(w > 0.) || !(h > 0.) || !(1. ..179.).contains(&angle) { return None; }
    let half = angle * crate::math::PI / 360.;
    let size = 240. * crate::math::cos(half) / (crate::math::sin(half) * far);
    let mid = crate::draw::width() / 2.;
    Some((mid + x * size * mid / 240. * h / w, 240. - y * size, size))
}
