//! What a mod can react to, and how the events are found by looking at the race once a frame.
use crate::{race, racer::{self, Racer}};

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
    /// A racer was just hit by an item or a thing on the track.
    fn hit(&mut self, _who: Racer) {}
    /// A racer started boosting.
    fn boost(&mut self, _who: Racer) {}
    /// Draw on the screen with [`draw`](crate::draw). Every frame, after everything else.
    fn draw(&mut self) {}
}
/// A value that survives a hot reload. Made with [`keep!`](crate::keep).
pub trait Keep: Copy + Default + 'static {
    /// Changes when the fields do, so old values aren't read into new fields.
    const LAYOUT: u32;
}

#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Event { RaceStart, Go, RaceEnd, Lap(Racer, u32), Checkpoint(Racer, u32), Finish(Racer), Place(Racer, u32, u32), Item(Racer, u32, u32), ItemUsed(Racer, u32), Hit(Racer), Boost(Racer) }

#[derive(Clone, Copy, Default)]
struct Seen { there: bool, lap: u32, checkpoint: u32, place: u32, finished: bool, item: (u32, u32), hit: bool, boost: bool }
pub struct Watch { racing: bool, went: bool, frames: u32, seen: [Seen; 12] }
impl Watch {
    pub const fn new() -> Self { Self { racing: false, went: false, frames: 0, seen: [Seen { there: false, lap: 0, checkpoint: 0, place: 0, finished: false, item: (0, 0), hit: false, boost: false }; 12] } }
    pub fn look(&mut self, mut tell: impl FnMut(Event)) {
        let active = race::active();
        // the frame counter going back means a new race began between two frames
        let again = active && race::frames() < self.frames;
        if self.racing && (!active || again) { *self = Watch::new(); tell(Event::RaceEnd); }
        if !active { return; }
        self.frames = race::frames();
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
}
