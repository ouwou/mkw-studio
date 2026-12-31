//! Timers and tweens. They count frames, 60 a second, so they stand still when the game does.
use crate::math::{Vec3, sin, PI};

/// Counts down. Call [`Timer::tick`] once a frame.
#[derive(Clone, Copy, Default)]
pub struct Timer { left: u32 }
impl Timer {
    pub fn seconds(s: f32) -> Self { Timer { left: (s * 60.) as u32 } }
    /// True on the one frame it runs out.
    pub fn tick(&mut self) -> bool { if self.left == 0 { return false; } self.left -= 1; self.left == 0 }
    pub fn running(self) -> bool { self.left > 0 }
    pub fn left(self) -> f32 { self.left as f32 / 60. }
}
/// How a tween moves: evenly, starting and ending softly, or swinging there and back.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Ease { #[default] Linear, Smooth, Swing }
/// Goes from 0 to 1 over a time.
#[derive(Clone, Copy, Default)]
pub struct Tween { frame: u32, frames: u32, pub ease: Ease, pub again: bool }
impl Tween {
    pub fn seconds(s: f32) -> Self { Tween { frames: ((s * 60.) as u32).max(1), ..Default::default() } }
    pub fn ease(mut self, e: Ease) -> Self { self.ease = e; self }
    /// Starts over when done.
    pub fn looping(mut self) -> Self { self.again = true; self }
    /// Moves on a frame and gives how far it is.
    pub fn tick(&mut self) -> f32 {
        self.frame += 1;
        if self.frame > self.frames { self.frame = if self.again { 1 } else { self.frames }; }
        self.value()
    }
    pub fn value(self) -> f32 {
        let t = self.frame as f32 / self.frames.max(1) as f32;
        match self.ease { Ease::Linear => t, Ease::Smooth => t * t * (3. - 2. * t), Ease::Swing => 0.5 - 0.5 * sin(2. * PI * t + PI / 2.) }
    }
    pub fn done(self) -> bool { !self.again && self.frame >= self.frames }
    pub fn between(self, a: Vec3, b: Vec3) -> Vec3 { a.lerp(b, self.value()) }
}
