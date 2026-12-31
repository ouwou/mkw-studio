//! Everything a Mario Kart Wii mod can reach, from Rust.
//!
//! Write a type, give it the [`Mod`] trait and name it with [`export!`]. Everything here works on the American,
//! European and Japanese game. What the safe functions can't do, [`raw`] can.
//!
//! Three rules hold everywhere:
//! - Lengths are in the game's units (a kart is about 100 long), times in seconds, angles in radians, y is up.
//! - Nothing here fails: outside a race, or for a racer who isn't there, a question gets a harmless answer and an order does nothing.
//! - What is called "for this frame" ends by itself: say it again every frame for as long as it should last.
#![no_std]
#![allow(static_mut_refs)]

extern crate alloc;

#[doc(hidden)]
pub mod abi;
pub mod camera;
pub mod draw;
mod events;
mod font;
pub mod ground;
#[doc(hidden)]
pub mod heap;
mod held;
#[doc(hidden)]
pub mod host;
pub mod input;
pub mod items;
pub mod light;
pub mod math;
pub mod mem;
mod mem_fns;
mod names;
#[doc(hidden)]
pub mod tiny;
pub mod objects;
#[doc(hidden)]
pub mod places;
pub mod race;
pub mod racer;
pub mod raw;
pub mod rng;
pub mod save;
pub mod sound;
mod sounds;
pub mod task;
pub mod time;
pub mod track;
pub mod tune;

/// `Vec`, `String`, `Box` and `format!`, on the mods' own heap.
pub use alloc::{boxed, format, string, vec};
pub use events::{Effect, Hit, Keep, Mod};
pub use math::{Vec2, Vec3};
pub use names::{Character, Course, Item, Kind, Song, Sound, Surface, Vehicle};

/// What a mod normally wants in scope.
pub mod prelude {
    pub use crate::draw::{self, Color, Picture};
    pub use crate::input::{Button, Flick, Input};
    pub use crate::items::Thing;
    pub use crate::math::{Float, Lerp, PI, Vec2, Vec3, vec2, vec3};
    pub use crate::objects::Object;
    pub use crate::racer::{Damage, Power, Racer};
    pub use crate::rng::Rng;
    pub use crate::task::{after, every};
    pub use crate::time::{Ease, Timer, Tween};
    pub use crate::{Character, Course, Effect, Hit, Item, Keep, Kind, Mod, Song, Sound, Surface, Vehicle};
    pub use crate::{announce, export, keep, log, picture, text, tune, watch};
    pub use crate::{boxed::Box, format, string::String, vec, vec::Vec};
    pub use crate::{camera, ground, items, light, objects, race, racer, rng, save, sound, task, time, track};
}

/// Writes a line to the studio's log, like `println!`.
#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::host::log(::core::format_args!($($t)*)) };
}
/// Words with values in them, for [`draw::text`](crate::draw::text) and [`draw::label`](crate::draw::label): `text!("lap {lap}")`.
#[macro_export]
macro_rules! text {
    ($($t:tt)*) => { ::core::format_args!($($t)*) };
}
/// Shows values on the screen and in the studio for this frame, with what you wrote as their name:
/// `watch!(me.speed(), self.score)`. Can be called from anywhere, also outside `draw`.
#[macro_export]
macro_rules! watch {
    ($($e:expr),+ $(,)?) => { $( $crate::host::watch(::core::stringify!($e), &$e); )+ };
}
/// Big words in the middle of the screen for two and a half seconds: `announce!("{who} is out!")`. Newer ones take the place
/// of older ones. Can be called from anywhere, also outside `draw`.
#[macro_export]
macro_rules! announce {
    ($($t:tt)*) => { $crate::draw::announce(::core::format_args!($($t)*)) };
}
/// A struct whose values stay when the mod's code is swapped while the game runs, and that [`save`] can write down. Only
/// plain values: it has to be `Copy`. Fields may have a value to start with: `keep! { struct Laps { seen: u32, power: f32 = 1.5 } }`.
#[macro_export]
macro_rules! keep {
    ($(#[$m:meta])* $v:vis struct $name:ident { $($(#[$fm:meta])* $fv:vis $f:ident : $t:ty $(= $d:expr)?),* $(,)? }) => {
        $(#[$m])* #[derive(Clone, Copy)] $v struct $name { $($(#[$fm])* $fv $f: $t),* }
        impl ::core::default::Default for $name {
            fn default() -> Self { Self { $($f: $crate::__or_default!($($d)?)),* } }
        }
        impl $crate::Keep for $name {
            const LAYOUT: u32 = $crate::host::fingerprint(::core::stringify!($($f: $t),*), ::core::mem::size_of::<$name>());
        }
    };
}
#[doc(hidden)]
#[macro_export]
macro_rules! __or_default {
    () => { ::core::default::Default::default() };
    ($d:expr) => { $d };
}
/// Numbers to turn while the game runs: the studio shows a slider for each, and what you set there works at once, without
/// compiling. The name, its type, the value to start with, and how far it goes; read it with `.get()`.
///
/// ```ignore
/// tune! {
///     /// How strongly karts fall inside the zone.
///     GRAVITY: f32 = 0.25, 0. ..=1.;
///     KARTS: u32 = 3, 0..=12;
///     FOG: bool = true;
///     SKY: Color = Color::BLUE;
/// }
/// ```
#[macro_export]
macro_rules! tune {
    ($($(#[doc = $doc:literal])* $v:vis $n:ident : $t:ident = $d:expr $(, $r:expr)?;)*) => { $(
        $(#[doc = $doc])*
        #[used]
        #[unsafe(link_section = ".tunes")]
        $v static $n: $crate::tune::Tune<$t> = {
            const START: $t = $d;
            $crate::tune::Tune::new(::core::env!("CARGO_PKG_NAME"), ::core::stringify!($n), ::core::concat!($($doc),*), $crate::tune::Number::$t(START), $crate::__range!($t $(, $r)?))
        };
    )* };
}
#[doc(hidden)]
#[macro_export]
macro_rules! __range {
    ($t:ident) => { ::core::option::Option::None };
    ($t:ident, $r:expr) => {{ const R: ::core::ops::RangeInclusive<$t> = $r; ::core::option::Option::Some(($crate::tune::Number::$t(*R.start()), $crate::tune::Number::$t(*R.end()))) }};
}
/// Any sound of the game by its name there: `sound!("SE_RC_LAP").play()`. The studio's sounds page lists them. A name there
/// is none of doesn't compile.
#[macro_export]
macro_rules! sound {
    ($n:expr) => { const { match $crate::Sound::named($n) { Some(s) => s, None => ::core::panic!("the game has no sound of this name") } } };
}
/// A picture of your own: `picture!("coin")` is `pictures/coin.png` in the mod's folder. The studio turns it into what the
/// console draws when it builds the mod.
#[macro_export]
macro_rules! picture {
    ($n:literal) => {{
        static DOTS: $crate::draw::Aligned<{ ::core::include_bytes!(::core::concat!(::core::env!("CARGO_MANIFEST_DIR"), "/../.modkit/pictures/", ::core::env!("CARGO_PKG_NAME"), "/", $n, ".bin")).len() }> = $crate::draw::Aligned(*::core::include_bytes!(::core::concat!(::core::env!("CARGO_MANIFEST_DIR"), "/../.modkit/pictures/", ::core::env!("CARGO_PKG_NAME"), "/", $n, ".bin")));
        $crate::draw::Picture::made(&DOTS.0)
    }};
}
/// Names the mod of this crate: `export!(Laps);`. A type made with [`keep!`] keeps its values when the code is swapped; any
/// other starts fresh then.
#[macro_export]
macro_rules! export {
    ($t:ty) => {
        #[doc(hidden)]
        pub fn mkw_entry() -> $crate::host::Entry {
            $crate::host::a_mod::<$t>();
            #[allow(unused_imports)]
            use $crate::host::{Fresh as _, Kept as _};
            (&$crate::host::Which::<$t>(::core::marker::PhantomData)).entry(::core::env!("CARGO_PKG_NAME"))
        }
    };
    ($t:ty, keep) => { ::core::compile_error!("write export!(Type); alone: a type made with keep! is kept by itself"); };
}
