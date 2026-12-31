//! The race that's going on.
use crate::{Course, mem, places};

fn info() -> Option<u32> { mem::pointer(places::race_info()) }
/// The live race settings: a copy of what the menus chose.
fn scenario() -> Option<u32> { mem::pointer(places::race_data()).map(|d| d + 0x20) }

/// What kind of race it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { GrandPrix, Versus, TimeTrial, Battle, Mission, Online, OnlineBattle, Other }
/// How fast the karts are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Class { Cc50, Cc100, Cc150 }

/// Whether a race or a battle is loaded, from the countdown to leaving it.
pub fn active() -> bool {
    let Some(i) = info() else { return false };
    mem::pointer(i + 0xC).is_some() && crate::racer::get(0).is_some()
}
/// Whether the start signal has been given.
pub fn started() -> bool { active() && frames() >= 240 }
/// Whether the game is paused.
pub fn paused() -> bool { active() && mem::pointer(places::sound_player()).and_then(|p| mem::read::<u8>(p + 0x14)) == Some(1) }
/// Frames since the race was loaded. The start signal is at frame 240.
pub fn frames() -> u32 { info().and_then(|i| mem::read(i + 0x20)).unwrap_or(0) }
/// Seconds since the start signal; below zero during the countdown.
pub fn time() -> f32 { if active() { (frames() as f32 - 240.) / 60. } else { 0. } }
/// How many laps the race has.
pub fn laps() -> u32 { scenario().and_then(|s| mem::read::<u8>(s + 0xB6D)).unwrap_or(3) as u32 }
/// Sets how many laps the race has. Call from `race_start`.
pub fn set_laps(laps: u32) { if let Some(s) = scenario() { unsafe { mem::write(s + 0xB6D, laps.clamp(1, 255) as u8); } } }
/// The course or arena. A track of your own has the number of the course it stands in for.
pub fn course() -> Course { Course(scenario().and_then(|s| mem::read(s + 0xB48)).unwrap_or(0)) }
pub fn class() -> Class { match scenario().and_then(|s| mem::read::<u32>(s + 0xB4C)) { Some(0) => Class::Cc50, Some(1) => Class::Cc100, _ => Class::Cc150 } }
/// Whether left and right are swapped.
pub fn mirrored() -> bool { scenario().and_then(|s| mem::read::<u32>(s + 0xB70)).unwrap_or(0) & 1 != 0 }
pub fn mode() -> Mode {
    match scenario().and_then(|s| mem::read::<u32>(s + 0xB50)) { Some(0) => Mode::GrandPrix, Some(1) => Mode::Versus, Some(2 | 5) => Mode::TimeTrial, Some(3) => Mode::Battle, Some(4) => Mode::Mission, Some(7 | 8) => Mode::Online, Some(9 | 10) => Mode::OnlineBattle, _ => Mode::Other }
}
#[doc(hidden)]
pub fn player_settings(racer: usize) -> Option<u32> { scenario().filter(|_| racer < 12).map(|s| s + 8 + 0xF0 * racer as u32) }
