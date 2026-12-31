//! Asking the track's solid ground what is where.
use crate::{math::Vec3, mem, places, raw};

/// What was found: the kind of surface (0 road, 1 slippery road, 6 boost panel, 8 off-road of the course file's
/// numbering) and its variant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit { pub kind: u32, pub variant: u32, /** Where the ball was when it touched. */ pub at: Vec3 }
/// Every kind of surface.
pub const ALL: u32 = 0xFFFF_FFFF;
/// The kinds a kart drives on or bumps into, without invisible triggers.
pub const SOLID: u32 = 0xFFFF | 1 << 0x13 | 1 << 0x16 | 1 << 0x17 | 1 << 0x1E | 1 << 0x1F;

/// Whether a ball of `radius` at `at` touches a surface whose kind is in `kinds` (bit n for kind n).
pub fn touch(at: Vec3, radius: f32, kinds: u32) -> Option<Hit> {
    let manager = mem::pointer(places::course_manager())?;
    if !at.is_finite() || !(radius > 0.) { return None; }
    let mut info = [0u32; 64];
    let mut found = 0u32;
    let f: extern "C" fn(u32, *const Vec3, *const Vec3, u32, *mut u32, *mut u32, u32, f32) -> u32 = unsafe { raw::function(places::course_collide()) };
    if f(manager, &at, &at, kinds, info.as_mut_ptr(), &mut found, 0, radius) & 0xFF == 0 || found == 0 { return None; }
    let kind = found.trailing_zeros();
    Some(Hit { kind, variant: 0, at })
}
/// The first surface under `from`, looking no further than `reach` down. [`Hit::at`] is the point on the ground.
pub fn below(from: Vec3, reach: f32) -> Option<Hit> {
    const BALL: f32 = 60.;
    let mut gone = 0.;
    while gone <= reach.min(20_000.) {
        if let Some(mut h) = touch(from - Vec3::UP * gone, BALL, SOLID) {
            // the ball first touches somewhere in the last step; narrow it down
            let (mut free, mut hit) = ((gone - BALL).max(0.), gone);
            for _ in 0..6 {
                let middle = (free + hit) * 0.5;
                if touch(from - Vec3::UP * middle, BALL, SOLID).is_some() { hit = middle; } else { free = middle; }
            }
            h.at = from - Vec3::UP * (hit + BALL);
            return Some(h);
        }
        gone += BALL;
    }
    None
}
/// Whether the straight way from `a` to `b` runs into something solid. Looks every `step` units.
pub fn blocked(a: Vec3, b: Vec3, step: f32) -> Option<Hit> {
    let way = b - a;
    let n = (way.length() / step.max(20.)).min(1000.) as u32 + 1;
    (0..=n).find_map(|i| touch(a + way * (i as f32 / n as f32), step.max(20.) * 0.6, SOLID))
}
