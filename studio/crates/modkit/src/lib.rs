//! Building Rust mods for the game and loading them into it.
//!
//! 1. [`toolchain::find`]: is Rust there; if not, what to say.
//! 2. [`project`]: make and list mods in a folder.
//! 3. [`Builder::build`]: compile them; [`Built::boot`] gives the patches that start them with the game.
//! 4. [`Link`]: in a running game, swap new code in, read the log and crashes, stop and step the game.
mod api;
pub mod build;
mod crash;
mod elf;
mod link;
pub mod project;
pub mod test;
pub mod toolchain;
pub mod names;
mod tune;

pub use build::{AREA_SIZE, Built, Builder, Failed, Layout, Message, Patch, riivolution};
pub use api::list as api_list;
pub use crash::{Crash, Frame};
pub use tune::{Kind, Tune};
pub use link::{Command, Effect, Link, Memory, ModState, Status};
