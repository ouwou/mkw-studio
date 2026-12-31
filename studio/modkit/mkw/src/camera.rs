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
