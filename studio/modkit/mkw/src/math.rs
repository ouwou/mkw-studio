//! Vectors and the functions the standard library would bring. Angles are in radians.
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// A place or a direction. y is up. A kart is about 100 long.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C)]
pub struct Vec3 { pub x: f32, pub y: f32, pub z: f32 }
/// A place on the screen.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C)]
pub struct Vec2 { pub x: f32, pub y: f32 }
pub const fn vec3(x: f32, y: f32, z: f32) -> Vec3 { Vec3 { x, y, z } }
pub const fn vec2(x: f32, y: f32) -> Vec2 { Vec2 { x, y } }

impl Vec3 {
    pub const ZERO: Vec3 = vec3(0., 0., 0.);
    pub const UP: Vec3 = vec3(0., 1., 0.);
    pub const fn new(x: f32, y: f32, z: f32) -> Self { Self { x, y, z } }
    pub const fn splat(v: f32) -> Self { Self::new(v, v, v) }
    /// The level direction of an angle around y: 0 is along z.
    pub fn facing(angle: f32) -> Self { Self::new(sin(angle), 0., cos(angle)) }
    /// The angle around y this direction has, as [`Vec3::facing`] takes it.
    pub fn angle(self) -> f32 { atan2(self.x, self.z) }
    pub fn dot(self, o: Self) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: Self) -> Self { Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x) }
    pub fn length(self) -> f32 { sqrt(self.dot(self)) }
    pub fn distance(self, o: Self) -> f32 { (self - o).length() }
    /// The same direction with length 1; a zero vector stays one.
    pub fn normalize(self) -> Self { let n = self.length(); if n > 1e-6 { self / n } else { Self::ZERO } }
    /// No longer than this.
    pub fn at_most(self, length: f32) -> Self { let n = self.length(); if n > length && n > 0. { self * (length / n) } else { self } }
    /// Without its height.
    pub fn flat(self) -> Self { Self::new(self.x, 0., self.z) }
    /// The same with another height.
    pub fn with_y(self, y: f32) -> Self { Self::new(self.x, y, self.z) }
    /// Turned around `axis`, which is 1 long.
    pub fn rotate(self, axis: Self, angle: f32) -> Self { let (s, c) = (sin(angle), cos(angle)); self * c + axis.cross(self) * s + axis * (axis.dot(self) * (1. - c)) }
    /// Moves towards `to`, `step` at most.
    pub fn approach(self, to: Self, step: f32) -> Self { self + (to - self).at_most(step) }
    /// Whether it holds only real numbers. Anything else would spread through the game's physics.
    pub fn is_finite(self) -> bool { self.x.is_finite() && self.y.is_finite() && self.z.is_finite() }
}
impl Vec2 {
    pub const ZERO: Vec2 = vec2(0., 0.);
    pub const fn new(x: f32, y: f32) -> Self { Self { x, y } }
    /// The direction of an angle: 0 is to the right, a quarter turn is down.
    pub fn facing(angle: f32) -> Self { vec2(cos(angle), sin(angle)) }
    pub fn angle(self) -> f32 { atan2(self.y, self.x) }
    pub fn length(self) -> f32 { sqrt(self.x * self.x + self.y * self.y) }
    pub fn distance(self, o: Self) -> f32 { (self - o).length() }
    pub fn normalize(self) -> Self { let n = self.length(); if n > 1e-6 { self * (1. / n) } else { Self::ZERO } }
}
impl From<(f32, f32)> for Vec2 { fn from(p: (f32, f32)) -> Self { vec2(p.0, p.1) } }
impl From<(f32, f32, f32)> for Vec3 { fn from(p: (f32, f32, f32)) -> Self { vec3(p.0, p.1, p.2) } }
macro_rules! arithmetic { ($t:ident $($f:ident)*) => {
    impl Add for $t { type Output = $t; fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),* } } }
    impl Sub for $t { type Output = $t; fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),* } } }
    impl Mul<f32> for $t { type Output = $t; fn mul(self, s: f32) -> $t { $t { $($f: self.$f * s),* } } }
    impl Mul<$t> for f32 { type Output = $t; fn mul(self, v: $t) -> $t { v * self } }
    impl Div<f32> for $t { type Output = $t; fn div(self, s: f32) -> $t { self * (1. / s) } }
    impl Neg for $t { type Output = $t; fn neg(self) -> $t { self * -1. } }
    impl AddAssign for $t { fn add_assign(&mut self, o: $t) { *self = *self + o; } }
    impl SubAssign for $t { fn sub_assign(&mut self, o: $t) { *self = *self - o; } }
    impl Lerp for $t { fn lerp(self, o: $t, t: f32) -> $t { self + (o - self) * t } }
} }
arithmetic!(Vec3 x y z);
arithmetic!(Vec2 x y);

/// What there is something between: numbers, places, colours. `a.lerp(b, 0.5)` is halfway from `a` to `b`.
pub trait Lerp: Copy { fn lerp(self, to: Self, t: f32) -> Self; }
impl Lerp for f32 { fn lerp(self, to: f32, t: f32) -> f32 { self + (to - self) * t } }

/// What `f32` can do in ordinary Rust, and a few things more.
pub trait Float: Copy {
    fn sin(self) -> f32;
    fn cos(self) -> f32;
    fn sqrt(self) -> f32;
    fn floor(self) -> f32;
    fn ceil(self) -> f32;
    /// To the nearest whole number.
    fn round(self) -> f32;
    /// What is left after the whole number below it.
    fn fract(self) -> f32;
    /// Without what is behind the point.
    fn trunc(self) -> f32;
    fn powi(self, n: i32) -> f32;
    fn powf(self, n: f32) -> f32;
    fn exp(self) -> f32;
    fn ln(self) -> f32;
    fn tan(self) -> f32;
    fn asin(self) -> f32;
    fn acos(self) -> f32;
    fn atan(self) -> f32;
    /// The angle of the direction (x, self).
    fn atan2(self, x: f32) -> f32;
    fn sin_cos(self) -> (f32, f32);
    fn hypot(self, other: f32) -> f32;
    /// What is left of it after taking away `by` as often as it goes, never below zero: for going round and round.
    fn rem_euclid(self, by: f32) -> f32;
    /// Moves towards `to`, `step` at most.
    fn approach(self, to: f32, step: f32) -> f32;
    /// An angle between half a turn left and half a turn right.
    fn wrap_angle(self) -> f32;
}
impl Float for f32 {
    fn sin(self) -> f32 { sin(self) }
    fn cos(self) -> f32 { cos(self) }
    fn sqrt(self) -> f32 { sqrt(self) }
    fn floor(self) -> f32 { floor(self) }
    fn ceil(self) -> f32 { -floor(-self) }
    fn round(self) -> f32 { floor(self + 0.5) }
    fn fract(self) -> f32 { self - floor(self) }
    fn trunc(self) -> f32 { if self < 0. { -floor(-self) } else { floor(self) } }
    fn powf(self, n: f32) -> f32 {
        if n == 0. { return 1.; }
        if self == 0. { return if n > 0. { 0. } else { f32::INFINITY }; }
        // whole powers also of numbers below zero
        if floor(n) == n && n.abs() < 64. { return Float::powi(self, n as i32); }
        exp(n * ln(self))
    }
    fn exp(self) -> f32 { exp(self) }
    fn ln(self) -> f32 { ln(self) }
    fn tan(self) -> f32 { sin(self) / cos(self) }
    fn asin(self) -> f32 { atan2(self, sqrt(1. - self * self)) }
    fn acos(self) -> f32 { atan2(sqrt(1. - self * self), self) }
    fn atan(self) -> f32 { atan2(self, 1.) }
    fn atan2(self, x: f32) -> f32 { atan2(self, x) }
    fn sin_cos(self) -> (f32, f32) { (sin(self), cos(self)) }
    fn hypot(self, other: f32) -> f32 { sqrt(self * self + other * other) }
    fn rem_euclid(self, by: f32) -> f32 { let r = self % by; if r < 0. { r + by.abs() } else { r } }
    fn powi(self, n: i32) -> f32 {
        let (mut r, mut b, mut k) = (1., self, n.unsigned_abs());
        while k > 0 { if k & 1 != 0 { r *= b; } b *= b; k >>= 1; }
        if n < 0 { 1. / r } else { r }
    }
    fn approach(self, to: f32, step: f32) -> f32 { if to > self { (self + step).min(to) } else { (self - step).max(to) } }
    fn wrap_angle(self) -> f32 { self - floor(self / (2. * PI) + 0.5) * 2. * PI }
}
pub const PI: f32 = core::f32::consts::PI;
pub fn sqrt(x: f32) -> f32 {
    if !(x > 0.) || !x.is_finite() { return if x == f32::INFINITY { x } else { 0. }; }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 { y = 0.5 * (y + x / y); }
    y
}
fn exp(x: f32) -> f32 {
    if !(x > -87.) { return if x.is_nan() { x } else { 0. }; }
    if x > 88.7 { return f32::INFINITY; }
    let n = floor(x * core::f32::consts::LOG2_E + 0.5);
    // ln 2 in two parts, so nothing is lost for a large `x`
    let r = x - n * 0.693_359_4 + n * 2.121_944_4e-4;
    let p = 1. + r * (1. + r * (0.5 + r * (1. / 6. + r * (1. / 24. + r * (1. / 120. + r / 720.)))));
    // in two steps, as 2 to the 128th alone doesn't fit
    let half = n as i32 / 2;
    let two = |k: i32| f32::from_bits(((k + 127) as u32) << 23);
    p * two(half) * two(n as i32 - half)
}
fn ln(x: f32) -> f32 {
    if !(x > 0.) { return if x == 0. { f32::NEG_INFINITY } else { f32::NAN }; }
    if !x.is_finite() { return x; }
    // numbers too small to be stored the usual way are made larger first
    let (x, less) = if x < f32::MIN_POSITIVE { (x * 8_388_608., 23.) } else { (x, 0.) };
    let b = x.to_bits();
    let (mut e, mut m) = ((b >> 23) as i32 - 127, f32::from_bits(b & 0x7F_FFFF | 0x3F80_0000));
    if m > core::f32::consts::SQRT_2 { m *= 0.5; e += 1; }
    let s = (m - 1.) / (m + 1.);
    let q = s * s;
    2. * s * (1. + q * (1. / 3. + q * (0.2 + q * (1. / 7. + q / 9.)))) + (e as f32 - less) * core::f32::consts::LN_2
}
fn floor(x: f32) -> f32 {
    if x.abs() >= 8_388_608. || !x.is_finite() { return x; }
    let t = x as i32 as f32;
    if t > x { t - 1. } else { t }
}
/// Good to about 5 decimals.
pub fn sin(x: f32) -> f32 {
    if !x.is_finite() { return 0.; }
    let mut t = x.wrap_angle();
    if t > PI / 2. { t = PI - t; } else if t < -PI / 2. { t = -PI - t; }
    let s = t * t;
    t * (1. + s * (-0.166_666_6 + s * (0.008_333_03 + s * (-0.000_198_07 + s * 0.000_002_6))))
}
pub fn cos(x: f32) -> f32 { sin(x + PI / 2.) }
/// The angle of the direction (x, y).
pub fn atan2(y: f32, x: f32) -> f32 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0. && ay == 0. { return 0.; }
    let z = if ax > ay { ay / ax } else { ax / ay };
    let s = z * z;
    let mut a = z * (0.999_866 + s * (-0.330_299 + s * (0.180_141 + s * (-0.085_13 + s * 0.020_845))));
    if ay > ax { a = PI / 2. - a; }
    if x < 0. { a = PI - a; }
    if y < 0. { -a } else { a }
}
