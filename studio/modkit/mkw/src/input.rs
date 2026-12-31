//! What the players press.
use crate::mem;

/// The buttons that steer a kart, whatever the controller calls them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button { Accelerate = 1, Brake = 2, Item = 4, Drift = 8, LookBack = 0x20 }
/// A flick of a remote or a press of the cross, for tricks and wheelies.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Flick { #[default] None = 0, Up = 1, Down = 2, Left = 3, Right = 4 }

/// One racer's controls in this frame.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Input {
    buttons: u16,
    before: u16,
    /// Sideways, -1 left to 1 right.
    pub x: f32,
    /// -1 towards the player to 1 away from them.
    pub y: f32,
    pub flick: Flick,
}
impl Input {
    pub fn held(self, b: Button) -> bool { self.buttons & b as u16 != 0 }
    /// Went down in this frame.
    pub fn pressed(self, b: Button) -> bool { self.held(b) && self.before & b as u16 == 0 }
    /// Went up in this frame.
    pub fn released(self, b: Button) -> bool { !self.held(b) && self.before & b as u16 != 0 }
    /// Holds a button down or lets go of it. For [`Mod::controls`](crate::Mod::controls).
    pub fn set(&mut self, b: Button, down: bool) { if down { self.buttons |= b as u16; } else { self.buttons &= !(b as u16); } }
    /// Lets go of everything.
    pub fn clear(&mut self) { *self = Input { before: self.before, ..Default::default() }; }
}
pub(crate) fn of(holder: u32) -> Input {
    let (now, then) = (holder + 0x28, holder + 0x40);
    let flick = match mem::read::<u8>(now + 0x12) { Some(1) => Flick::Up, Some(2) => Flick::Down, Some(3) => Flick::Left, Some(4) => Flick::Right, _ => Flick::None };
    Input { buttons: mem::read(now + 4).unwrap_or(0), before: mem::read(then + 4).unwrap_or(0), x: mem::read(now + 8).unwrap_or(0.), y: mem::read(now + 12).unwrap_or(0.), flick }
}
pub(crate) fn put(holder: u32, i: Input) {
    let now = holder + 0x28;
    let axis = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
    // the game also has the stick in fifteen steps
    let step = |v: f32| (axis(v) * 7. + 7.5) as u8;
    unsafe {
        mem::write(now + 4, i.buttons);
        mem::write(now + 8, axis(i.x));
        mem::write(now + 12, axis(i.y));
        mem::write(now + 0x10, step(i.x));
        mem::write(now + 0x11, step(i.y));
        mem::write(now + 0x12, i.flick as u8);
        mem::write(now + 0x13, i.flick as u8);
    }
}
