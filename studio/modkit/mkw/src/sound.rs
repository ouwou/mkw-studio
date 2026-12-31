//! The game's sounds and music.
use crate::{Course, Song, Sound, mem, places, race, raw};

impl Sound {
    /// Any sound by its name inside the game, like `SE_RC_LAP`; the studio's sounds page lists them. Nothing if there's none
    /// of that name. In code write [`sound!`](crate::sound!) instead, which notices a wrong name while compiling.
    pub const fn named(name: &str) -> Option<Sound> {
        let name = name.as_bytes();
        let (mut hash, mut i) = (0x811C_9DC5u32, 0);
        while i < name.len() { hash = (hash ^ name[i] as u32).wrapping_mul(0x0100_0193); i += 1; }
        let mut n = 0;
        while n < crate::sounds::HASHES.len() {
            if crate::sounds::HASHES[n] == hash { return Some(Sound(n as u32)); }
            n += 1;
        }
        None
    }
    pub fn play(self) { play(self) }
    /// Stops it, fading away over so many seconds.
    pub fn stop(self, fade: f32) { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::stop_sound()) }; f(self.0, crate::time::frames(fade)); }
}
impl Song {
    /// The song of a course or arena; `fast` is how it sounds on the last lap.
    pub fn of(course: Course, fast: bool) -> Song { Song(crate::names::SONGS.get(course.0 as usize).map_or(0x75, |n| *n as u32) + fast as u32) }
}
/// Plays a sound effect.
pub fn play(sound: Sound) { let f: extern "C" fn(u32, u32, u32) -> u32 = unsafe { raw::function(places::play_sound()) }; f(sound.0, 0, 0); }
/// Plays a song in place of what's playing: `sound::music(Song::of(Course::RAINBOW_ROAD, false))`.
pub fn music(song: Song) {
    let Some(p) = mem::pointer(places::music_player()).filter(|_| race::active()) else { return };
    let f: extern "C" fn(u32, u32, u32) = unsafe { raw::function(places::music_play()) };
    f(p, song.0, 0);
}
/// Stops the music.
pub fn stop_music() {
    let Some(p) = mem::pointer(places::music_player()).filter(|_| race::active()) else { return };
    let f: extern "C" fn(u32) = unsafe { raw::function(places::music_stop()) };
    f(p);
}
