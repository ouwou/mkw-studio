//! The file the studio writes: track names, groups, fixed texts and the font.
//!
//! Header (big-endian words): "MKWS", version, tracks, groups, glyphs, offsets of tracks, groups, members, words, glyphs,
//! font picture, font width, font height, start screen (0 browser, 1 title, 2 race, 3 race with its flight), start track, options (7 words), way to play
//! (0 race, 1 time trial, 2 against the ghost, 3 watch the ghost), offset and size of the ghost, players at this console, then character and
//! vehicle of the second to fourth.
use crate::gfx::Tex;
pub const TRACK: u32 = 24;
pub const GROUP: u32 = 16;
pub const GLYPH: u32 = 16;
#[derive(Clone, Copy)]
pub struct Pack(pub u32);
pub fn r32(a: u32) -> u32 { unsafe { *(a as *const u32) } }
pub fn r16(a: u32) -> u16 { unsafe { *(a as *const u16) } }
pub fn r8(a: u32) -> u8 { unsafe { *(a as *const u8) } }
impl Pack {
    fn h(self, i: u32) -> u32 { r32(self.0 + 4 * i) }
    pub fn ok(self) -> bool { self.h(0) == 0x4D4B_5753 && self.h(1) == 2 }
    pub fn groups(self) -> u32 { self.h(3) }
    /// name, maker, tags (text addresses), slot, laps, flags, files, title
    pub fn track(self, i: u32) -> u32 { self.0 + self.h(5) + i * TRACK }
    pub fn name(self, i: u32) -> u32 { self.0 + r32(self.track(i)) }
    pub fn maker(self, i: u32) -> u32 { self.0 + r32(self.track(i) + 4) }
    pub fn tags(self, i: u32) -> u32 { self.0 + r32(self.track(i) + 8) }
    pub fn slot(self, i: u32) -> u32 { r8(self.track(i) + 12) as u32 }
    pub fn laps(self, i: u32) -> u32 { r8(self.track(i) + 13) as u32 }
    /// 1 has its own music, 2 also for the last lap, 4 has a picture, 8 is a coin battle, 16 starts with a flight over it
    pub fn flags(self, i: u32) -> u32 { r8(self.track(i) + 14) as u32 }
    /// The numbers its files are stored under.
    pub fn file(self, i: u32) -> u32 { r16(self.track(i) + 16) as u32 }
    pub fn song(self, i: u32) -> u32 { r16(self.track(i) + 18) as u32 }
    /// The name again, as the game's own texts are written.
    pub fn title(self, i: u32) -> u32 { self.0 + r32(self.track(i) + 20) }
    /// text, kind, first member, count
    pub fn group(self, i: u32) -> (u32, u32, u32, u32) { let g = self.0 + self.h(6) + i * GROUP; (self.0 + r32(g), r32(g + 4), r32(g + 8), r32(g + 12)) }
    pub fn member(self, i: u32) -> u32 { r16(self.0 + self.h(7) + 2 * i) as u32 }
    pub fn word(self, i: u32) -> u32 { self.0 + r32(self.0 + self.h(8) + 4 * i) }
    /// left, top, width, height in the font picture, then shift right, shift down, step (all in 1/64 of the letter height)
    pub fn glyph(self, i: u32) -> u32 { self.0 + self.h(9) + i * GLYPH }
    pub fn font(self) -> Tex { Tex { addr: self.0 + self.h(10), w: self.h(11), h: self.h(12), fmt: 0 } }
    pub fn start(self) -> (u32, u32) { (self.h(13), self.h(14)) }
    pub fn option(self, i: u32) -> u32 { self.h(15 + i) }
    pub fn players(self) -> u32 { self.h(25) }
    /// Character and vehicle of a further player, 0 being the second.
    pub fn friend(self, i: u32) -> (u32, u32) { (self.h(26 + 2 * i), self.h(27 + 2 * i)) }
    pub fn mode(self) -> u32 { self.h(22) }
    pub fn ghost(self) -> (u32, u32) { (self.0 + self.h(23), self.h(24)) }
}
