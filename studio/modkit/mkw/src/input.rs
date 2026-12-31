//! What the players press.
use crate::mem;

/// The buttons that steer a kart, whatever the controller calls them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Button { Accelerate = 1, Brake = 2, Item = 4, Drift = 8, LookBack = 0x20 }

/// One racer's controls in this frame.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub buttons: u32,
    /// The buttons of the frame before.
    pub before: u32,
    /// Sideways, -1 left to 1 right.
    pub x: f32,
    /// -1 to 1.
    pub y: f32,
}
impl Input {
    pub fn held(self, b: Button) -> bool { self.buttons & b as u32 != 0 }
    /// Went down in this frame.
    pub fn pressed(self, b: Button) -> bool { self.held(b) && self.before & b as u32 == 0 }
}
pub(crate) fn of(holder: u32) -> Input {
    let (now, then) = (holder + 0x28, holder + 0x40);
    Input { buttons: mem::read::<u16>(now + 4).unwrap_or(0) as u32, before: mem::read::<u16>(then + 4).unwrap_or(0) as u32, x: mem::read(now + 8).unwrap_or(0.), y: mem::read(now + 12).unwrap_or(0.) }
}
/// The first player's controls.
pub fn player() -> Input { crate::racer::player().input() }
