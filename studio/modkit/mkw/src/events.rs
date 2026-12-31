//! What a mod can react to, and how the events are found by looking at the race once a frame.
use crate::{mem, race, racer::{self, Racer}};

/// A mod. Give it only the events it needs. They're looked for once a frame, after the game has moved everything.
pub trait Mod: Default + 'static {
    /// The mod's code has just been put into the game, maybe in the middle of a race.
    fn load(&mut self) {}
    /// Before the code is taken out or replaced: undo what would be left behind.
    fn unload(&mut self) {}
    /// Every frame, in menus too.
    fn frame(&mut self) {}
    /// A race or battle has been loaded (or the mod was loaded into one).
    fn race_start(&mut self) {}
    /// The start signal.
    fn go(&mut self) {}
    /// The race was left.
    fn race_end(&mut self) {}
    /// A racer begins lap `lap` (2 and up).
    fn lap(&mut self, _who: Racer, _lap: u32) {}
    fn checkpoint(&mut self, _who: Racer, _checkpoint: u32) {}
    fn finish(&mut self, _who: Racer) {}
    fn place_changed(&mut self, _who: Racer, _from: u32, _to: u32) {}
    /// A racer got an item, or how many it has went up.
    fn item(&mut self, _who: Racer, _kind: u32, _count: u32) {}
    /// A racer used or lost one of its items.
    fn item_used(&mut self, _who: Racer, _kind: u32) {}
    /// One of a distribution's new items has an effect of a mod's own: its name there is `which`, it's meant for `who`, and
    /// `from` used the item. Called once for each racer it's meant for.
    fn effect(&mut self, _which: Effect, _who: Racer, _from: Racer, _value: i32) {}
    /// A racer was just hit by an item or a thing on the track.
    fn hit(&mut self, _who: Racer) {}
    /// A racer started boosting.
    fn boost(&mut self, _who: Racer) {}
    /// Draw on the screen with [`draw`](crate::draw). Every frame, after everything else.
    fn draw(&mut self) {}
}
/// The name of an effect as the studio's page of new items has it. Capitals and spaces around it don't matter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Effect(pub u32);
impl Effect {
    pub const fn named(name: &str) -> Self {
        let b = name.trim_ascii().as_bytes();
        let mut h = 0x811C_9DC5u32;
        let mut i = 0;
        while i < b.len() { h = (h ^ b[i].to_ascii_lowercase() as u32).wrapping_mul(0x0100_0193); i += 1; }
        Self((h ^ h >> 24) & 0xFF_FFFF)
    }
    /// `if which.is("Black hole") { … }`
    pub const fn is(self, name: &str) -> bool { self.0 == Self::named(name).0 }
}
/// A value that survives a hot reload. Made with [`keep!`](crate::keep).
pub trait Keep: Copy + Default + 'static {
    /// Changes when the fields do, so old values aren't read into new fields.
    const LAYOUT: u32;
}

#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Event { RaceStart, Go, RaceEnd, Lap(Racer, u32), Checkpoint(Racer, u32), Finish(Racer), Place(Racer, u32, u32), Item(Racer, u32, u32), ItemUsed(Racer, u32), Hit(Racer), Boost(Racer), Effect(Effect, Racer, Racer, i32) }

#[derive(Clone, Copy, Default)]
struct Seen { there: bool, lap: u32, checkpoint: u32, place: u32, finished: bool, item: (u32, u32), hit: bool, boost: bool }
pub struct Watch { racing: bool, went: bool, frames: u32, seen: [Seen; 12], letters: Option<u32> }
impl Watch {
    pub const fn new() -> Self { Self { racing: false, went: false, frames: 0, seen: [Seen { there: false, lap: 0, checkpoint: 0, place: 0, finished: false, item: (0, 0), hit: false, boost: false }; 12], letters: None } }
    pub fn look(&mut self, mut tell: impl FnMut(Event)) {
        let active = race::active();
        // the frame counter going back means a new race began between two frames
        let again = active && race::frames() < self.frames;
        if self.racing && (!active || again) { *self = Watch::new(); tell(Event::RaceEnd); }
        if !active { return; }
        self.frames = race::frames();
        self.effects(&mut tell);
        if !self.racing { self.racing = true; self.went = race::started(); tell(Event::RaceStart); }
        if !self.went && race::started() { self.went = true; tell(Event::Go); }
        for i in 0..12 {
            let Some(r) = racer::get(i) else { continue };
            let item = r.item().unwrap_or((0, 0));
            let now = Seen { there: true, lap: r.lap(), checkpoint: r.checkpoint(), place: r.place(), finished: r.finished(), item, hit: r.hit(), boost: r.boosting() };
            let was = self.seen[i];
            self.seen[i] = now;
            if !was.there { continue; }
            // the highest lap so far is kept, so driving back over the line doesn't count twice
            self.seen[i].lap = was.lap.max(now.lap);
            if now.lap > was.lap && now.lap >= 2 && now.lap <= race::laps() { tell(Event::Lap(r, now.lap)); }
            if now.checkpoint != was.checkpoint { tell(Event::Checkpoint(r, now.checkpoint)); }
            if now.finished && !was.finished { tell(Event::Finish(r)); }
            if now.place != was.place && self.went { tell(Event::Place(r, was.place, now.place)); }
            if now.item.1 > 0 && (now.item.0 != was.item.0 || now.item.1 > was.item.1) { tell(Event::Item(r, now.item.0, now.item.1)); }
            else if was.item.1 > now.item.1 { tell(Event::ItemUsed(r, was.item.0)); }
            if now.hit && !was.hit { tell(Event::Hit(r)); }
            if now.boost && !was.boost { tell(Event::Boost(r)); }
        }
    }
    /// Reads the letters the studio's engine wrote since the last frame.
    fn effects(&mut self, tell: &mut impl FnMut(Event)) {
        const ENGINE: u32 = 0x935D_8000;
        if mem::read::<u32>(ENGINE) != Some(0x4D4B_5745) { return; }
        let Some(at) = mem::read::<u32>(ENGINE + 20).filter(|a| *a != 0) else { return };
        let Some(n) = mem::read::<u32>(at) else { return };
        let old = self.letters.replace(n).unwrap_or(n);
        for k in n.saturating_sub(16).max(old)..n {
            let (Some(a), Some(b)) = (mem::read::<u32>(at + 4 + k % 16 * 8), mem::read::<u32>(at + 8 + k % 16 * 8)) else { return };
            if let (Some(who), Some(from)) = (racer::get((a & 0xFF) as usize), racer::get((b >> 16) as usize)) { tell(Event::Effect(Effect(a >> 8), who, from, b as u16 as i16 as i32)); }
        }
    }
}
