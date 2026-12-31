//! Vectors and the functions the standard library would bring.
use core::ops::{Add, Div, Mul, Neg, Sub};

/// A place or a direction. y is up. A kart is about 100 long.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C)]
pub struct Vec3 { pub x: f32, pub y: f32, pub z: f32 }
impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0., 0., 0.);
    pub const UP: Vec3 = Vec3::new(0., 1., 0.);
    pub const fn new(x: f32, y: f32, z: f32) -> Self { Self { x, y, z } }
    pub const fn splat(v: f32) -> Self { Self::new(v, v, v) }
    pub fn dot(self, o: Self) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: Self) -> Self { Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x) }
    pub fn length(self) -> f32 { sqrt(self.dot(self)) }
    pub fn distance(self, o: Self) -> f32 { (self - o).length() }
    /// The same direction with length 1, or nothing moved for a zero vector.
    pub fn normalize(self) -> Self { let n = self.length(); if n > 1e-6 { self / n } else { Self::ZERO } }
    pub fn lerp(self, o: Self, t: f32) -> Self { self + (o - self) * t }
    /// A number that isn't a number would spread through the game's physics.
    pub fn is_finite(self) -> bool { self.x.is_finite() && self.y.is_finite() && self.z.is_finite() }
}
impl Add for Vec3 { type Output = Vec3; fn add(self, o: Vec3) -> Vec3 { Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl Sub for Vec3 { type Output = Vec3; fn sub(self, o: Vec3) -> Vec3 { Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Mul<f32> for Vec3 { type Output = Vec3; fn mul(self, s: f32) -> Vec3 { Vec3::new(self.x * s, self.y * s, self.z * s) } }
impl Div<f32> for Vec3 { type Output = Vec3; fn div(self, s: f32) -> Vec3 { self * (1. / s) } }
impl Neg for Vec3 { type Output = Vec3; fn neg(self) -> Vec3 { self * -1. } }

pub const PI: f32 = core::f32::consts::PI;
pub fn abs(x: f32) -> f32 { f32::from_bits(x.to_bits() & 0x7FFF_FFFF) }
pub fn sqrt(x: f32) -> f32 {
    if !(x > 0.) || !x.is_finite() { return if x == f32::INFINITY { x } else { 0. }; }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 { y = 0.5 * (y + x / y); }
    y
}
pub fn floor(x: f32) -> f32 {
    if abs(x) >= 8_388_608. || !x.is_finite() { return x; }
    let t = x as i32 as f32;
    if t > x { t - 1. } else { t }
}
/// Sine of an angle in radians, good to about 5 decimals.
pub fn sin(x: f32) -> f32 {
    if !x.is_finite() { return 0.; }
    let mut t = x - floor(x / (2. * PI) + 0.5) * 2. * PI;
    if t > PI / 2. { t = PI - t; } else if t < -PI / 2. { t = -PI - t; }
    let s = t * t;
    t * (1. + s * (-0.166_666_6 + s * (0.008_333_03 + s * (-0.000_198_07 + s * 0.000_002_6))))
}
pub fn cos(x: f32) -> f32 { sin(x + PI / 2.) }
/// The angle of the direction (x, y), in radians.
pub fn atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (abs(x), abs(y));
    if ax == 0. && ay == 0. { return 0.; }
    let z = if ax > ay { ay / ax } else { ax / ay };
    let s = z * z;
    let mut a = z * (0.999_866 + s * (-0.330_299 + s * (0.180_141 + s * (-0.085_13 + s * 0.020_845))));
    if ay > ax { a = PI / 2. - a; }
    if x < 0. { a = PI - a; }
    if y < 0. { -a } else { a }
}
