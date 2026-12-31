//! Asking the track what is where: roads, walls, and what else is solid.
use crate::{Surface, math::Vec3, mem, places, raw};

/// Where something touches the track, and what it touches there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub surface: Surface,
    /// For [`below`] the point on the ground; for the others where the ball or the line got to.
    pub at: Vec3,
    /// Away from the surface, 1 long: straight up on level ground.
    pub normal: Vec3,
}
/// Kinds of surface to look for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Surfaces(pub u32);
impl Surfaces {
    pub const ALL: Surfaces = Surfaces(0xFFFF_FFFF);
    /// What a kart drives on or bumps into, without invisible triggers.
    pub const SOLID: Surfaces = Surfaces(0xFFFF | 1 << 0x13 | 1 << 0x16 | 1 << 0x17 | 1 << 0x1E | 1 << 0x1F);
    /// Only this one, or together with more: `Surfaces::only(Surface::ICE).and(Surface::ROAD)`.
    pub const fn only(s: Surface) -> Surfaces { Surfaces(1 << (s.0 & 31)) }
    pub const fn and(self, s: Surface) -> Surfaces { Surfaces(self.0 | 1 << (s.0 & 31)) }
    pub const fn without(self, s: Surface) -> Surfaces { Surfaces(self.0 & !(1 << (s.0 & 31))) }
}

/// Whether a ball of `radius` at `at` touches one of `surfaces`.
pub fn touch(at: Vec3, radius: f32, surfaces: Surfaces) -> Option<Contact> {
    let manager = mem::pointer(places::course_manager())?;
    if !at.is_finite() || !(radius > 0.) { return None; }
    let mut info = [0f32; 32];
    let mut found = 0u32;
    let f: extern "C" fn(u32, *const Vec3, *const Vec3, u32, *mut f32, *mut u32, u32, f32) -> u32 = unsafe { raw::function(places::course_collide()) };
    if f(manager, &at, &at, surfaces.0, info.as_mut_ptr(), &mut found, 0, radius) & 0xFF == 0 || found == 0 { return None; }
    Some(Contact { surface: Surface(found.trailing_zeros()), at, normal: Vec3::new(info[6], info[7], info[8]).normalize() })
}
/// The first solid surface under `from`, looking no further than `reach` down.
pub fn below(from: Vec3, reach: f32) -> Option<Contact> {
    const BALL: f32 = 60.;
    let mut gone = 0.;
    while gone <= reach.min(20_000.) {
        if let Some(mut c) = touch(from - Vec3::UP * gone, BALL, Surfaces::SOLID) {
            // the ball first touches somewhere in the last step; narrow it down
            let (mut free, mut hit) = ((gone - BALL).max(0.), gone);
            for _ in 0..6 {
                let middle = (free + hit) * 0.5;
                if touch(from - Vec3::UP * middle, BALL, Surfaces::SOLID).is_some() { hit = middle; } else { free = middle; }
            }
            c.at = from - Vec3::UP * (hit + BALL);
            return Some(c);
        }
        gone += BALL;
    }
    None
}
/// The first solid thing on the straight way from `a` to `b`. Finds what is thicker than about 40; long ways take time, so
/// not many of them in one frame.
pub fn between(a: Vec3, b: Vec3) -> Option<Contact> {
    let way = b - a;
    let n = (way.length() / 50.).min(1000.) as u32 + 1;
    (0..=n).find_map(|i| touch(a + way * (i as f32 / n as f32), 30., Surfaces::SOLID))
}
/// Whether nothing solid is between two places: can one see the other?
pub fn clear(a: Vec3, b: Vec3) -> bool { between(a, b).is_none() }
