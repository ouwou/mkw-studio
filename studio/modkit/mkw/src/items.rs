//! Items lying and flying on the track.
use crate::{math::Vec3, mem, places, race, raw};

/// The numbers of the things that can be on the track. They aren't the numbers of [`item`](crate::racer::item).
pub mod thing {
    pub const GREEN_SHELL: u32 = 0;
    pub const RED_SHELL: u32 = 1;
    pub const BANANA: u32 = 2;
    pub const MUSHROOM: u32 = 3;
    pub const STAR: u32 = 4;
    pub const BLUE_SHELL: u32 = 5;
    pub const LIGHTNING: u32 = 6;
    pub const FAKE_ITEM_BOX: u32 = 7;
    pub const MEGA_MUSHROOM: u32 = 8;
    pub const BOB_OMB: u32 = 9;
    pub const BLOOPER: u32 = 10;
    pub const POW_BLOCK: u32 = 11;
    pub const GOLDEN_MUSHROOM: u32 = 12;
    pub const BULLET_BILL: u32 = 13;
    pub const THUNDER_CLOUD: u32 = 14;
}
const KINDS: u32 = 15;

/// One thing on the track. Only good during the race it was found in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing(pub u32);
impl Thing {
    fn vec(self, o: u32) -> Vec3 { Vec3::new(mem::read(self.0 + o).unwrap_or(0.), mem::read(self.0 + o + 4).unwrap_or(0.), mem::read(self.0 + o + 8).unwrap_or(0.)) }
    fn set(self, o: u32, v: Vec3) { if v.is_finite() { unsafe { mem::write(self.0 + o, v.x); mem::write(self.0 + o + 4, v.y); mem::write(self.0 + o + 8, v.z); } } }
    pub fn position(self) -> Vec3 { self.vec(0x44) }
    pub fn set_position(self, to: Vec3) { self.set(0x44, to) }
    pub fn velocity(self) -> Vec3 { self.vec(0x50) }
    pub fn set_velocity(self, to: Vec3) { self.set(0x50, to) }
}
fn holder(kind: u32) -> Option<u32> {
    if kind >= KINDS || !race::active() { return None; }
    Some(mem::pointer(places::item_manager())? + 0x48 + 0x24 * kind)
}
/// How many of a kind are out, held and trailing ones included.
pub fn count(kind: u32) -> u32 { holder(kind).and_then(|h| mem::read(h + 0x10)).unwrap_or(0) }
/// The things of a kind that are out.
pub fn of(kind: u32) -> impl Iterator<Item = Thing> {
    let array = holder(kind).and_then(|h| mem::pointer(h + 4)).unwrap_or(0);
    (0..if array == 0 { 0 } else { count(kind).min(64) }).filter_map(move |i| mem::pointer(array + 4 * i).map(Thing))
}
/// Puts a new thing on the track at `at`, as if `racer` had let it go; bananas, bob-ombs and fake boxes are set on
/// the ground under `at`. Nothing when there are too many already.
pub fn spawn(kind: u32, racer: usize, at: Vec3) -> Option<Thing> {
    let h = holder(kind)?;
    if !at.is_finite() || racer >= 12 || count(kind) >= mem::read::<u32>(h + 8).unwrap_or(0) { return None; }
    let ground = matches!(kind, thing::BANANA | thing::BOB_OMB | thing::FAKE_ITEM_BOX).then(|| crate::collision::below(at + Vec3::UP * 60., 5000.)).flatten();
    let at = ground.map_or(at, |g| g.at);
    let mut made = [0u32; 4];
    let f: extern "C" fn(u32, u32, *mut u32, u32, *const Vec3, u32) = unsafe { raw::function(places::spawn_item()) };
    f(h, 1, made.as_mut_ptr(), racer as u32, &at, 0);
    let t = mem::valid(made[0], 0x100).then_some(Thing(made[0]))?;
    t.set_position(at);
    // what the game does for a thing it lets go of: from now on karts run into it
    let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::item_collision()) };
    f(t.0, 0);
    Some(t)
}
