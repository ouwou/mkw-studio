//! The things placed on the track: pipes, trees, item boxes, goombas, and so on.
use crate::{math::Vec3, mem, places};

/// An object of the race. Only good during the race it was found in: don't keep one across races.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Object(pub u32);

fn list() -> (u32, u32) {
    let Some(m) = mem::pointer(places::object_manager()) else { return (0, 0) };
    (mem::pointer(m + 0x1C).unwrap_or(0), mem::read::<u16>(m + 0x18).unwrap_or(0) as u32)
}
/// Every object of the race. Empty outside one.
pub fn all() -> impl Iterator<Item = Object> {
    let (array, count) = list();
    (0..if array == 0 { 0 } else { count.min(2048) }).filter_map(move |i| mem::pointer(array + 4 * i).map(Object))
}
/// The objects of one kind, by their number in the track file (101 is an item box).
pub fn of_kind(id: u32) -> impl Iterator<Item = Object> { all().filter(move |o| o.kind() == id) }
/// The object of row `row` of the track file's object list: the one of that row's number standing closest to where
/// the row puts it. Look it up in `race_start`, before it has moved.
pub fn row(row: usize) -> Option<Object> {
    let want = crate::track::kmp()?.objects().nth(row)?;
    of_kind(want.id as u32).min_by(|a, b| (a.position() - want.position).length().total_cmp(&(b.position() - want.position).length()))
}
/// How many there are.
pub fn count() -> usize { all().count() }

// bits that tell the game which parts of an object's place have changed
const MOVED: u16 = 1;
const TURNED: u16 = 2;
const RESIZED: u16 = 8;

impl Object {
    fn method(self, slot: u32) -> Option<u32> { mem::chain(self.0, &[slot]) }
    /// Shows or hides it. A hidden object can still be bumped into; see [`Object::set_solid`].
    pub fn set_visible(self, on: bool) { if let Some(f) = self.method(0x68) { let f: extern "C" fn(u32, u32) = unsafe { crate::raw::function(f) }; f(self.0, on as u32); } }
    /// Whether karts and items can bump into it.
    pub fn set_solid(self, on: bool) { if let Some(f) = self.method(if on { 0x94 } else { 0x90 }) { let f: extern "C" fn(u32) = unsafe { crate::raw::function(f) }; f(self.0); } }
    /// Its number in the track file's object list.
    pub fn kind(self) -> u32 { mem::read::<u16>(self.0 + 0x88).unwrap_or(0) as u32 }
    fn vec(self, o: u32) -> Vec3 { Vec3::new(mem::read(self.0 + o).unwrap_or(0.), mem::read(self.0 + o + 4).unwrap_or(0.), mem::read(self.0 + o + 8).unwrap_or(0.)) }
    fn set(self, o: u32, v: Vec3, changed: u16) {
        if !v.is_finite() || !mem::valid(self.0, 0xA8) { return; }
        unsafe {
            mem::write(self.0 + o, v.x); mem::write(self.0 + o + 4, v.y); mem::write(self.0 + o + 8, v.z);
            mem::write(self.0 + 0x2C, mem::read::<u16>(self.0 + 0x2C).unwrap_or(0) | changed);
        }
    }
    pub fn position(self) -> Vec3 { self.vec(0x30) }
    /// Moves it. Objects that follow a route of their own go back to it in the next frame.
    pub fn set_position(self, to: Vec3) { self.set(0x30, to, MOVED); }
    pub fn scale(self) -> Vec3 { self.vec(0x3C) }
    pub fn set_scale(self, to: Vec3) { self.set(0x3C, to, RESIZED); }
    /// Turns around x, y and z, in radians.
    pub fn rotation(self) -> Vec3 { self.vec(0x48) }
    pub fn set_rotation(self, to: Vec3) { self.set(0x48, to, TURNED); }
}
