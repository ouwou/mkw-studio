//! Everything a Mario Kart Wii mod can reach, from Rust.
//!
//! Write a type, give it the [`Mod`] trait and name it with [`export!`]. Everything here works on the American,
//! European and Japanese game. What the safe functions can't do, [`raw`] can.
#![no_std]
#![allow(static_mut_refs)]

#[doc(hidden)]
pub mod abi;
pub mod camera;
pub mod collision;
pub mod draw;
mod held;
pub mod items;
pub mod light;
pub mod sound;
pub mod time;
pub mod track;
mod font;
#[doc(hidden)]
pub mod heap;
pub mod input;
pub mod math;
mod mem_fns;
extern crate alloc;
/// `Vec`, `String`, `Box` and `format!`, on the mods' own heap.
pub use alloc::{boxed, format, string, vec};
pub mod mem;
pub mod objects;
#[doc(hidden)]
pub mod places;
pub mod race;
pub mod racer;
pub mod raw;
pub mod rng;
mod events;
#[doc(hidden)]
pub mod host;

pub use events::{Keep, Mod};
pub use math::Vec3;

/// What a mod normally wants in scope.
pub mod prelude {
    pub use crate::{camera, collision, items, light, sound, time, track};
    pub use crate::draw::{self, Color};
    pub use crate::racer::{item, Damage};
    pub use crate::{vec::Vec, format};
    pub use crate::input::{self, Button};
    pub use crate::math::Vec3;
    pub use crate::objects::{self, Object};
    pub use crate::race;
    pub use crate::racer::{self, Racer};
    pub use crate::events::Effect;
    pub use crate::{Keep, Mod, export, keep, log, text};
}

/// Writes a line to the studio's log, like `println!`.
#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::host::log(::core::format_args!($($t)*)) };
}
/// Writes into a short text on the stack, for [`draw::text`](crate::draw::text): `text!("lap {}", 2).as_str()`.
#[macro_export]
macro_rules! text {
    ($($t:tt)*) => { $crate::host::Text::new(::core::format_args!($($t)*)) };
}
/// A struct that a mod keeps when its code is swapped while the game runs. Only plain values: it has to be `Copy`.
#[macro_export]
macro_rules! keep {
    ($(#[$m:meta])* $v:vis struct $name:ident { $($body:tt)* }) => {
        $(#[$m])* #[derive(Clone, Copy, Default)] $v struct $name { $($body)* }
        impl $crate::Keep for $name {
            const LAYOUT: u32 = $crate::host::fingerprint(::core::stringify!($($body)*), ::core::mem::size_of::<$name>());
        }
    };
}
/// Names the mod of this crate. `export!(Laps)` starts it fresh each time; `export!(Laps, keep)` keeps its
/// values across hot reloads, for a type made with [`keep!`].
#[macro_export]
macro_rules! export {
    ($t:ty) => {
        #[doc(hidden)]
        pub fn mkw_entry() -> $crate::host::Entry { $crate::host::entry::<$t>(env!("CARGO_PKG_NAME")) }
    };
    ($t:ty, keep) => {
        #[doc(hidden)]
        pub fn mkw_entry() -> $crate::host::Entry { $crate::host::entry_keeping::<$t>(env!("CARGO_PKG_NAME")) }
    };
}
