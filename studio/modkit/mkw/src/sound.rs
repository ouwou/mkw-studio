//! The game's sounds and music, by their numbers in its sound archive.
use crate::{mem, places, race, raw};

/// Plays a sound effect.
pub fn play(id: u32) { let f: extern "C" fn(u32, u32, u32) -> u32 = unsafe { raw::function(places::play_sound()) }; f(id, 0, 0); }
/// Stops it, fading over `frames` frames.
pub fn stop(id: u32, frames: u32) { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::stop_sound()) }; f(id, frames); }
/// Plays a piece of music in place of what's playing.
pub fn music(id: u32) {
    let Some(p) = mem::pointer(places::music_player()).filter(|_| race::active()) else { return };
    let f: extern "C" fn(u32, u32, u32) = unsafe { raw::function(places::music_play()) };
    f(p, id, 0);
}
/// Stops the music.
pub fn stop_music() {
    let Some(p) = mem::pointer(places::music_player()).filter(|_| race::active()) else { return };
    let f: extern "C" fn(u32) = unsafe { raw::function(places::music_stop()) };
    f(p);
}
/// Numbers of a few sounds.
pub mod id {
    pub const BACK: u32 = 0x6;
    pub const FINAL_LAP: u32 = 0x74;
    pub const GOOD_FINISH: u32 = 0x69;
    pub const STAR: u32 = 0x10E;
}
