//! The race that's going on.
use crate::{mem, places};

fn info() -> Option<u32> { mem::pointer(places::race_info()) }
/// The live race settings: a copy of what the menus chose.
fn scenario() -> Option<u32> { mem::pointer(places::race_data()).map(|d| d + 0x20) }

/// Whether a race or a battle is loaded, from the countdown to leaving it.
pub fn active() -> bool {
    let Some(i) = info() else { return false };
    mem::pointer(i + 0xC).is_some() && crate::racer::get(0).is_some()
}
/// Frames since the race was loaded. The start signal is at frame 240.
pub fn frames() -> u32 { info().and_then(|i| mem::read(i + 0x20)).unwrap_or(0) }
/// Seconds since the start signal; below zero during the countdown.
pub fn time() -> f32 { if active() { (frames() as f32 - 240.) / 60. } else { 0. } }
/// Whether the start signal has been given.
pub fn started() -> bool { active() && frames() >= 240 }
/// How many laps the race has.
pub fn laps() -> u32 { scenario().and_then(|s| mem::read::<u8>(s + 0xB6D)).unwrap_or(3) as u32 }
/// The course's number: 0 to 31 are the courses, 32 to 41 the arenas.
pub fn course() -> u32 { scenario().and_then(|s| mem::read(s + 0xB48)).unwrap_or(0) }
/// 0 is 50cc, 1 is 100cc, 2 is 150cc and mirror.
pub fn engine_class() -> u32 { scenario().and_then(|s| mem::read(s + 0xB4C)).unwrap_or(2) }
/// The game's number for the kind of race (1 versus race, 2 time trial, 3 battle, ...).
pub fn mode() -> u32 { scenario().and_then(|s| mem::read(s + 0xB50)).unwrap_or(0) }
/// Sets how many laps the race has. Call from `race_start`.
pub fn set_laps(laps: u32) { if let Some(s) = scenario() { unsafe { mem::write(s + 0xB6D, laps.clamp(1, 255) as u8); } } }
#[doc(hidden)]
pub fn player_settings(racer: usize) -> Option<u32> { scenario().map(|s| s + 8 + 0xF0 * racer as u32) }
