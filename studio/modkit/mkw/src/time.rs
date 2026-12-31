//! Timers and smooth movements. They go by the game's clock: it stands still while the game is paused or frozen, and goes
//! on when a mod's code is swapped. Nothing has to be counted by hand.
use crate::{abi::{self, ctl}, host, mem, race};
use crate::math::{Lerp, PI, sin};

/// Seconds since the game started, without pauses.
pub fn now() -> f32 { clock() as f32 / 60. }
pub(crate) fn frames(seconds: f32) -> u32 { if seconds > 0. { (seconds * 60. + 0.5) as u32 } else { 0 } }
fn word() -> u32 { host::base() + abi::CONTROL + 4 * ctl::CLOCK }
pub(crate) fn clock() -> u32 { mem::read(word()).unwrap_or(0) }
pub(crate) fn tick() { if !race::paused() { unsafe { mem::write(word(), clock() + 1); } } }

/// Runs out after a while, once or again and again.
///
/// ```ignore
/// self.next = Timer::every(20.);
/// if self.next.rings() { … }
/// ```
#[derive(Clone, Copy, Default, Debug)]
pub struct Timer { end: u32, again: u32, set: bool }
impl Timer {
    /// Rings once, so many seconds from now.
    pub fn seconds(s: f32) -> Self { Timer { end: clock() + frames(s), again: 0, set: true } }
    /// Rings every so many seconds, the first time after that long.
    pub fn every(s: f32) -> Self { let n = frames(s).max(1); Timer { end: clock() + n, again: n, set: true } }
    /// True once each time it runs out. A timer that was never set doesn't ring.
    pub fn rings(&mut self) -> bool {
        if !self.set || clock() < self.end { return false; }
        if self.again > 0 { self.end += self.again; } else { self.set = false; }
        true
    }
    /// Set and not run out yet.
    pub fn running(self) -> bool { self.set && clock() < self.end }
    /// Seconds until it rings.
    pub fn left(self) -> f32 { if self.running() { (self.end - clock()) as f32 / 60. } else { 0. } }
    pub fn stop(&mut self) { self.set = false; }
}
/// How a [`Tween`] moves: evenly, starting and ending softly, only starting or ending softly, a little too far and back,
/// falling and bouncing, or swinging there and back.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Ease { #[default] Linear, Smooth, In, Out, Over, Bounce, Swing }
impl Ease {
    /// Where the movement is at `t`, both from 0 to 1.
    pub fn at(self, t: f32) -> f32 {
        let u = 1. - t;
        match self {
            Ease::Linear => t,
            Ease::Smooth => t * t * (3. - 2. * t),
            Ease::In => t * t * t,
            Ease::Out => 1. - u * u * u,
            Ease::Over => 1. - u * u * (2.7 * u - 1.7),
            Ease::Bounce => {
                let b = |x: f32| 7.5625 * x * x;
                if t < 0.3636 { b(t) } else if t < 0.7273 { b(t - 0.5455) + 0.75 } else if t < 0.9091 { b(t - 0.8182) + 0.9375 } else { b(t - 0.9545) + 0.9844 }
            }
            Ease::Swing => 0.5 - 0.5 * sin(2. * PI * t + PI / 2.),
        }
    }
}
/// Goes from 0 to 1 over a time that starts when it's made: `Tween::seconds(4.).ease(Ease::Swing).looping()`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Tween { from: u32, frames: u32, ease: Ease, again: bool }
impl Tween {
    pub fn seconds(s: f32) -> Self { Tween { from: clock(), frames: frames(s).max(1), ..Default::default() } }
    pub fn ease(mut self, e: Ease) -> Self { self.ease = e; self }
    /// Starts over when done.
    pub fn looping(mut self) -> Self { self.again = true; self }
    /// How far it is now. One that was never set is done.
    pub fn value(self) -> f32 {
        if self.frames == 0 { return 1.; }
        let gone = clock().saturating_sub(self.from);
        self.ease.at(if self.again { gone % self.frames } else { gone.min(self.frames) } as f32 / self.frames as f32)
    }
    pub fn done(self) -> bool { !self.again && clock().saturating_sub(self.from) >= self.frames }
    /// Between two numbers, places or colours: `tween.between(from, to)`.
    pub fn between<T: Lerp>(self, a: T, b: T) -> T { a.lerp(b, self.value()) }
}
