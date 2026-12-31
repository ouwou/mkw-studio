//! What a mod can react to and decide, and how the events are found by looking at the race once a frame.
use crate::{Item, input::Input, mem, race, racer::{self, Damage, Racer}};

/// A mod. Write only the functions it needs.
///
/// Each frame, after the game has moved everything: first the events of that frame, then `frame`, `racing`, the mod's
/// [`task`](crate::task)s, and `draw`. Those that answer something (`allow_hit`, `choose_item`, `controls`) are asked in the
/// middle of the game's own work, just before it goes on with the answer.
#[diagnostic::on_unimplemented(message = "`{Self}` isn't a mod yet", label = "needs `impl Mod for {Self} {{ }}`", note = "a mod also has to be `Default`: write `#[derive(Default)]` above it, or make it with `keep!`")]
pub trait Mod: Default + 'static {
    /// The mod's code has just been put into the game, maybe in the middle of a race.
    fn load(&mut self) {}
    /// Before the code is taken out or replaced: undo what would be left behind.
    fn unload(&mut self) {}
    /// Every frame, in menus and while paused too.
    fn frame(&mut self) {}
    /// Every frame of the race itself: from the start signal on, and not while the game is paused.
    fn racing(&mut self) {}
    /// Draw with [`draw`](crate::draw), every frame. In a race it lies over the world and under the game's own display and its
    /// pause menu.
    fn draw(&mut self) {}
    /// Draw over everything, also the game's own display and menus. Nothing here is hidden by what stands in the world.
    fn overlay(&mut self) {}

    /// A race or battle has been loaded (or the mod was loaded into one).
    fn race_start(&mut self) {}
    /// The start signal (or the mod was loaded into a race under way, right after `race_start`).
    fn go(&mut self) {}
    /// The race was left.
    fn race_end(&mut self) {}

    /// A racer begins lap `lap` (2 and up).
    fn lap(&mut self, _who: Racer, _lap: u32) {}
    /// A racer passed a checkpoint.
    fn checkpoint(&mut self, _who: Racer, _checkpoint: usize) {}
    /// A racer crossed the line for the last time.
    fn finish(&mut self, _who: Racer) {}
    /// A racer is in another place now.
    fn place_changed(&mut self, _who: Racer, _from: u32, _to: u32) {}

    /// A racer got an item, or how many it has went up.
    fn item(&mut self, _who: Racer, _item: Item, _count: u32) {}
    /// A racer used or lost one of its items.
    fn item_used(&mut self, _who: Racer, _item: Item) {}
    /// One of a distribution's new items has an effect of a mod's own: its name there is `which`, it's meant for `who`, and
    /// `from` used the item. Called once for each racer it's meant for.
    fn effect(&mut self, _which: Effect, _who: Racer, _from: Racer, _value: i32) {}

    /// A racer was just hit: by what, and by whose if it was someone's item.
    fn hit(&mut self, _who: Racer, _hit: Hit) {}
    /// A racer started boosting.
    fn boost(&mut self, _who: Racer) {}
    /// A racer started a trick.
    fn trick(&mut self, _who: Racer) {}
    /// A racer is back on the ground after so many seconds in the air. Short hops aren't told.
    fn land(&mut self, _who: Racer, _air: f32) {}
    /// A racer fell off the track, and is about to be put back.
    fn fall(&mut self, _who: Racer) {}

    /// Someone is about to be hit. Answer `false` and it doesn't happen. Not asked about what this mod itself does with
    /// [`Racer::hurt`].
    fn allow_hit(&mut self, _who: Racer, _hit: Hit) -> bool { crate::host::no_answer(crate::host::ALLOW_HIT); true }
    /// A racer is about to get `item` in hand, from an item box for example. Answer with what it gets instead.
    fn choose_item(&mut self, _who: Racer, item: Item) -> Item { crate::host::no_answer(crate::host::CHOOSE_ITEM); item }
    /// What a racer presses in this frame, before the kart follows it. Change it to steer for it: `input.x = -input.x`.
    /// Computer drivers are asked for too.
    fn controls(&mut self, _who: Racer, _input: &mut Input) { crate::host::no_answer(crate::host::CONTROLS); }
}
/// How someone was hit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hit {
    pub how: Damage,
    /// Whose item it was, as far as the game says. Nothing for things of the track and for explosions.
    pub by: Option<Racer>,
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
/// Plain values that can be kept across a swap of the code and [saved](crate::save). Made with [`keep!`](crate::keep).
#[diagnostic::on_unimplemented(message = "`{Self}` can't be kept or saved", label = "make it with `keep! {{ struct {Self} {{ … }} }}`", note = "numbers, `bool`, `Vec3`, and arrays of those can be too; `Vec` and `String` can't")]
pub trait Keep: Copy + 'static {
    /// Changes when the fields do, so old values aren't read into new fields.
    const LAYOUT: u32;
}
macro_rules! keep_plain { ($($t:ty)*) => { $(impl Keep for $t { const LAYOUT: u32 = crate::host::fingerprint(stringify!($t), size_of::<$t>()); })* } }
keep_plain!(bool u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 usize isize crate::Vec2 crate::Vec3 crate::draw::Color Item crate::Character crate::Vehicle crate::Course crate::Kind crate::time::Timer crate::time::Tween crate::rng::Rng);
impl<T: Keep, const N: usize> Keep for [T; N] { const LAYOUT: u32 = T::LAYOUT.wrapping_mul(0x0100_0193) ^ N as u32; }
impl<T: Keep> Keep for Option<T> { const LAYOUT: u32 = T::LAYOUT.wrapping_mul(0x0100_0193) ^ 0x4F50; }

#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Event { RaceStart, Go, RaceEnd, Lap(Racer, u32), Checkpoint(Racer, usize), Finish(Racer), Place(Racer, u32, u32), Item(Racer, Item, u32), ItemUsed(Racer, Item), Hit(Racer, Hit), Boost(Racer), Trick(Racer), Land(Racer, f32), Fall(Racer), Effect(Effect, Racer, Racer, i32) }

#[derive(Clone, Copy)]
struct Seen { there: bool, lap: u32, checkpoint: usize, place: u32, finished: bool, item: Option<(Item, u32)>, hit: bool, boost: bool, trick: bool, air: f32, fell: bool }
const UNSEEN: Seen = Seen { there: false, lap: 0, checkpoint: 0, place: 0, finished: false, item: None, hit: false, boost: false, trick: false, air: 0., fell: false };
#[doc(hidden)]
pub struct Watch { racing: bool, went: bool, waited: u32, frames: u32, seen: [Seen; 12], letters: Option<u32> }
#[doc(hidden)]
impl Watch {
    pub const fn new() -> Self { Self { racing: false, went: false, waited: 0, frames: 0, seen: [UNSEEN; 12], letters: None } }
    pub fn look(&mut self, mut tell: impl FnMut(Event)) {
        let active = race::active();
        // the frame counter going back means a new race began between two frames
        let again = active && race::frames() < self.frames;
        if self.racing && (!active || again) { *self = Watch::new(); tell(Event::RaceEnd); }
        if !active { return; }
        self.frames = race::frames();
        self.effects(&mut tell);
        // for its first moments a race has racers, but they aren't anywhere yet
        if !self.racing && self.waited < 60 && racer::player().position() == crate::Vec3::ZERO { self.waited += 1; return; }
        if !self.racing { self.racing = true; tell(Event::RaceStart); }
        if !self.went && race::started() { self.went = true; tell(Event::Go); }
        for i in 0..12 {
            let Some(r) = racer::get(i) else { continue };
            let now = Seen { there: true, lap: r.lap(), checkpoint: r.checkpoint(), place: r.place(), finished: r.finished(), item: r.item(), hit: r.reeling(), boost: r.boosting(), trick: r.in_trick(), air: r.air_time(), fell: r.fallen() };
            let was = self.seen[i];
            self.seen[i] = now;
            if !was.there { continue; }
            // the highest lap so far is kept, so driving back over the line doesn't count twice
            self.seen[i].lap = was.lap.max(now.lap);
            if now.lap > was.lap && now.lap >= 2 && now.lap <= race::laps() { tell(Event::Lap(r, now.lap)); }
            if now.checkpoint != was.checkpoint { tell(Event::Checkpoint(r, now.checkpoint)); }
            if now.finished && !was.finished { tell(Event::Finish(r)); }
            if now.place != was.place && self.went { tell(Event::Place(r, was.place, now.place)); }
            match (was.item, now.item) {
                (w, Some((kind, n))) if w.is_none_or(|w| w.0 != kind || w.1 < n) => tell(Event::Item(r, kind, n)),
                (Some((kind, n)), now) if now.is_none_or(|x| x.1 < n) => tell(Event::ItemUsed(r, kind)),
                _ => {}
            }
            if now.hit && !was.hit { tell(Event::Hit(r, crate::host::last_hit(r))); }
            if now.boost && !was.boost { tell(Event::Boost(r)); }
            if now.trick && !was.trick { tell(Event::Trick(r)); }
            if was.air >= 0.33 && now.air < was.air && !now.fell { tell(Event::Land(r, was.air)); }
            if now.fell && !was.fell { tell(Event::Fall(r)); }
        }
    }
    /// Whether the mods have been told of the race that is on.
    pub fn in_race(&self) -> bool { self.racing && race::active() && race::frames() >= self.frames }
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
