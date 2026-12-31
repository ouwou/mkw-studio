//! The karts and bikes in the race: up to twelve. Racer 0 is the first player on this console.
//!
//! A [`Racer`] is only a number, so it may be kept; every call looks the racer up again and does nothing when
//! there is no race. An array of twelve can be asked with it: `self.out[who] = true`.
use crate::{Character, Item, Surface, Vehicle, ground::Contact, input::Input, math::{Vec3, atan2}, mem, places, race, raw, track};
use core::fmt;

/// What can happen to a kart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Damage { Banana = 0, Goomba = 1, /** A shell or a fake item box. */ Shell = 2, Star = 3, Chomp = 4, Car = 5, Bullet = 6, Explosion = 7, Cataquack = 8, Fire = 9, /** Lightning. */ Shock = 10, Pow = 11, Thwomp = 12, Mega = 13, CarSquash = 14, Zapper = 15, SquashRespawn = 16, ThunderCloud = 17 }
impl Damage {
    #[doc(hidden)]
    pub const ALL: [Damage; 18] = { use Damage::*; [Banana, Goomba, Shell, Star, Chomp, Car, Bullet, Explosion, Cataquack, Fire, Shock, Pow, Thwomp, Mega, CarSquash, Zapper, SquashRespawn, ThunderCloud] };
}
/// What a kart can be under for a while: [`Racer::start`], [`Racer::has`], [`Racer::left`], [`Racer::stop`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power { Mushroom, Star, Mega, /** Flying as a Bullet Bill. */ Bullet, /** Small, as after lightning. */ Small, Ink, /** The boost for a good start. */ StartBoost }

impl fmt::Display for Damage { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Debug::fmt(self, f) } }
impl fmt::Display for Power { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Debug::fmt(self, f) } }

/// One of the twelve places in a race.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Racer(pub usize);
impl fmt::Display for Racer { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Display::fmt(&self.character(), f) } }
impl fmt::Debug for Racer { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{self} ({})", self.0) } }
impl<T> core::ops::Index<Racer> for [T; 12] { type Output = T; fn index(&self, r: Racer) -> &T { &self[r.0] } }
impl<T> core::ops::IndexMut<Racer> for [T; 12] { fn index_mut(&mut self, r: Racer) -> &mut T { &mut self[r.0] } }

/// The racers of the race that's going on.
pub fn all() -> impl Iterator<Item = Racer> { (0..12).filter_map(get) }
/// Racer number `index`, if there is one.
pub fn get(index: usize) -> Option<Racer> { (index < 12 && Racer(index).pointers().is_some() && Racer(index).info().is_some()).then_some(Racer(index)) }
/// The first player.
pub fn player() -> Racer { Racer(0) }
/// Everyone who plays on this console: one, or up to four in split screen.
pub fn players() -> impl Iterator<Item = Racer> { all().filter(|r| r.human()) }
/// Everyone from first to last place.
pub fn by_place() -> impl Iterator<Item = Racer> { (1..=12).filter_map(at_place) }
/// Who is in a place, 1 to 12.
pub fn at_place(place: u32) -> Option<Racer> { all().find(|r| r.place() == place) }
/// Who is closest to a place in the world, and how far away.
pub fn nearest(at: Vec3) -> Option<(Racer, f32)> { all().map(|r| (r, r.position().distance(at))).min_by(|a, b| a.1.total_cmp(&b.1)) }

/// # Who it is
impl Racer {
    pub fn index(self) -> usize { self.0 }
    /// Whether a person drives it on this console.
    pub fn human(self) -> bool { self.setting::<u32>(0x10) == Some(0) }
    pub fn character(self) -> Character { Character(self.setting(0xC).unwrap_or(0)) }
    pub fn vehicle(self) -> Vehicle { Vehicle(self.setting(8).unwrap_or(0)) }
    pub fn is_bike(self) -> bool { self.vehicle().0 >= 18 }
    /// 0 red, 1 blue; nothing when there are no teams.
    pub fn team(self) -> Option<u32> { self.setting(0xCC).filter(|t| *t < 2) }
    fn setting<T: mem::Plain>(self, offset: u32) -> Option<T> { race::player_settings(self.0).and_then(|s| mem::read(s + offset)) }
}

/// # Where it is and how it moves
impl Racer {
    pub fn position(self) -> Vec3 { self.physics().map_or(Vec3::ZERO, |p| mem::vec3(p + 0x68)) }
    /// Moves it somewhere else at once, going on as before. See [`Racer::teleport`] to put it down standing still.
    pub fn set_position(self, to: Vec3) { if let Some(p) = self.physics() { mem::set_vec3(p + 0x68, to); } }
    /// Puts it down somewhere, facing along `way` and standing still.
    pub fn teleport(self, to: Vec3, way: Vec3) {
        let Some(m) = self.movement().filter(|_| race::active() && to.is_finite() && way.is_finite()) else { return };
        // the game takes degrees here
        let angles = Vec3::new(0., atan2(way.x, way.z).to_degrees(), 0.);
        let set: extern "C" fn(u32, *const Vec3, *const Vec3) = unsafe { raw::function(places::set_physics()) };
        set(m, &to, &angles);
        self.set_speed(0.);
    }
    /// How far it moved in the last frame.
    pub fn velocity(self) -> Vec3 { self.physics().map_or(Vec3::ZERO, |p| mem::vec3(p + 0xD4)) }
    /// Pushes it: added to its movement, in units a frame. The push wears off, and gravity works against it.
    pub fn push(self, by: Vec3) { if let Some(p) = self.physics() { mem::set_vec3(p + 0x74, mem::vec3(p + 0x74) + by); } }
    /// Throws it upwards, as a ramp would.
    pub fn launch(self, up: f32) {
        if let Some(p) = self.physics().filter(|_| up.is_finite()) {
            unsafe { mem::write(p + 0x78, up); }
            self.set_position(self.position() + Vec3::UP * 30.);
        }
    }
    /// The way it's driving, 1 long.
    pub fn forward(self) -> Vec3 { self.movement().map_or(Vec3::ZERO, |m| mem::vec3(m + 0x5C)) }
    /// To its right, 1 long.
    pub fn right(self) -> Vec3 { self.forward().cross(self.up()).normalize() }
    /// Away from the ground it's on, 1 long.
    pub fn up(self) -> Vec3 { self.movement().map_or(Vec3::UP, |m| mem::vec3(m + 0x44)) }
    /// Speed along its own direction, in units a frame. About 80 is a kart at full speed in 150cc.
    pub fn speed(self) -> f32 { self.movement().and_then(|m| mem::read(m + 0x20)).unwrap_or(0.) }
    pub fn set_speed(self, v: f32) { if let Some(m) = self.movement().filter(|_| v.is_finite()) { unsafe { mem::write(m + 0x20, v.clamp(-150., 150.)); } } }
    /// The speed its kart is built for, in units a frame; the game works its other speeds out from this.
    pub fn top_speed(self) -> f32 { self.movement().and_then(|m| mem::read(m + 0x14)).unwrap_or(0.) }
    /// Makes the kart faster or slower until the race ends.
    pub fn set_top_speed(self, v: f32) { if let Some(m) = self.movement().filter(|_| v.is_finite()) { unsafe { mem::write(m + 0x14, v.clamp(0., 140.)); } } }
    /// For this frame: how strongly it falls while in the air, 1 as usual, 0.3 floaty, 0 not at all.
    pub fn gravity(self, scale: f32) {
        if !scale.is_finite() || self.on_ground() || !race::started() || race::paused() { return; }
        if let Some(p) = self.physics() {
            let falling: f32 = mem::read(p + 0x78).unwrap_or(0.);
            unsafe { mem::write(p + 0x78, falling + 1.3 * (1. - scale)); }
        }
    }
    /// What it stands on or what is within reach below it.
    pub fn ground(self) -> Option<Contact> { crate::ground::below(self.position() + Vec3::UP * 100., 600.) }
    /// Whether it's on ground of this kind.
    pub fn is_on(self, surface: Surface) -> bool { self.on_ground() && self.ground().is_some_and(|g| g.surface == surface) }
}

/// # What it's doing
impl Racer {
    fn bits(self, offset: u32) -> u32 { self.status().and_then(|s| mem::read(s + offset)).unwrap_or(0) }
    pub fn on_ground(self) -> bool { self.bits(4) & 0x4_0000 != 0 }
    /// Seconds since it left the ground; 0 on it.
    pub fn air_time(self) -> f32 { if self.on_ground() { 0. } else { self.bits(0x1C).min(36_000) as f32 / 60. } }
    pub fn boosting(self) -> bool { self.bits(4) & 0x10_0000 != 0 }
    pub fn drifting(self) -> bool { self.bits(4) & 8 != 0 }
    pub fn in_wheelie(self) -> bool { self.bits(4) & 0x2000_0000 != 0 }
    pub fn in_trick(self) -> bool { self.bits(8) & 0x40 != 0 }
    pub fn in_cannon(self) -> bool { self.bits(8) & 0x10 != 0 }
    /// Reeling from a hit.
    pub fn reeling(self) -> bool { self.bits(8) & 1 != 0 }
    /// Off the track, waiting to be put back.
    pub fn fallen(self) -> bool { self.bits(4) & 0x10 != 0 }
    /// What it is pressing.
    pub fn input(self) -> Input { self.pad().map_or_else(Default::default, crate::input::of) }
    pub(crate) fn pad(self) -> Option<u32> { self.info().and_then(|i| mem::pointer(i + 0x48)) }
}

/// # Powers and harm
impl Racer {
    /// Where the game counts the frames of a power down.
    fn timer(self, p: Power) -> Option<u32> {
        let o = match p { Power::Star => 0x18A, Power::Small => 0x18C, Power::Ink => 0x18E, Power::Mega => 0x194, Power::Mushroom => 0x110, Power::StartBoost => 0x10C, Power::Bullet => return None };
        Some(self.movement()? + o)
    }
    /// Gives it a power, for as long as the game's own item would.
    pub fn start(self, p: Power) {
        let Some(m) = self.movement().filter(|_| race::active()) else { return };
        match p {
            Power::Mushroom => { let f: extern "C" fn(u32) = unsafe { raw::function(places::activate_mushroom()) }; f(m) }
            Power::Star => { let f: extern "C" fn(u32) = unsafe { raw::function(places::activate_star()) }; f(m) }
            Power::Mega => { let f: extern "C" fn(u32) = unsafe { raw::function(places::activate_mega()) }; f(m) }
            Power::Ink => { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::apply_ink()) }; f(m, 1) }
            Power::StartBoost => { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::start_boost()) }; f(m, 70) }
            Power::Small => { let f: extern "C" fn(u32, u32, u32, u32) = unsafe { raw::function(places::shrink()) }; f(m, 480, 0, 1) }
            Power::Bullet => {
                // it flies along the points for items, from the one the racer is at
                let point = self.item_player().and_then(|i| mem::read::<u8>(i + 0x44)).unwrap_or(0);
                let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::activate_bullet()) };
                f(m, point as u32)
            }
        }
    }
    /// Gives it a power for so many seconds. A Bullet Bill flies as long as it always does.
    pub fn start_for(self, p: Power, seconds: f32) {
        self.start(p);
        if self.has(p) && let Some(t) = self.timer(p) { unsafe { mem::write(t, crate::time::frames(seconds).clamp(1, 32_000) as i16); } }
    }
    pub fn has(self, p: Power) -> bool {
        match p {
            Power::Star => self.bits(8) & 0x8000_0000 != 0,
            Power::Mega => self.bits(0xC) & 0x8000 != 0,
            Power::Small => self.bits(0xC) & 0x80 != 0,
            Power::Bullet => self.bits(0xC) & 0x800_0000 != 0,
            Power::Ink => self.bits(0xC) & 0x1000_0000 != 0,
            Power::Mushroom | Power::StartBoost => self.left(p) > 0.,
        }
    }
    /// Seconds until a power ends. 0 for a Bullet Bill, whose end depends on the road.
    pub fn left(self, p: Power) -> f32 { self.timer(p).and_then(mem::read::<i16>).unwrap_or(0).max(0) as f32 / 60. }
    /// Ends a power now, the way it always ends. A Bullet Bill can't be stopped.
    pub fn stop(self, p: Power) { if self.left(p) > 0. && let Some(t) = self.timer(p) { unsafe { mem::write(t, 1i16); } } }
    /// Hurts it: spins it out, throws it, squashes it. False when the game wouldn't (a star, already hit, ...).
    pub fn hurt(self, how: Damage) -> bool { crate::host::by_nobody(|| self.hurt_by(how, self)) }
    /// The same as someone's doing, who is told as [`Hit::by`](crate::Hit).
    pub fn hurt_by(self, how: Damage, by: Racer) -> bool {
        let Some(d) = self.pointers().and_then(|p| mem::pointer(p + 0x2C)).filter(|_| race::active()) else { return false };
        let mut applied = 0u32;
        let f: extern "C" fn(u32, u32, u32, u32, *mut u32, u32, u32) -> u32 = unsafe { raw::function(places::set_damage()) };
        f(d, how as u32, 0, 1, &mut applied, by.0 as u32, 0) & 0xFF != 0
    }
    /// Has Lakitu pick it up and put it back on the track.
    pub fn respawn(self) { if let Some(c) = self.pointers().and_then(|p| mem::pointer(p + 0x30)).filter(|_| race::active()) { let f: extern "C" fn(u32) = unsafe { raw::function(places::activate_oob()) }; f(c); } }
    /// For this frame: how large it is, 1 as usual. How it drives stays the same.
    pub fn resize(self, scale: f32) {
        if !(0.05..=20.).contains(&scale) || race::paused() { return; }
        if let Some(m) = self.movement() { mem::set_vec3(m + 0x164, Vec3::splat(scale)); }
    }
}

/// # Its item
impl Racer {
    fn item_player(self) -> Option<u32> {
        if self.0 >= 12 { return None; }
        let at = mem::pointer(mem::pointer(places::item_manager())? + 0x14)? + 0x248 * self.0 as u32;
        mem::valid(at, 0x248).then_some(at)
    }
    /// The item it holds and how many; nothing while empty-handed.
    pub fn item(self) -> Option<(Item, u32)> {
        let i = self.item_player()? + 0x88;
        let (kind, count) = (mem::read::<u32>(i + 4)?, mem::read::<u32>(i + 8)?);
        (count > 0 && kind != 20 && kind < 256).then_some((Item(kind), count))
    }
    /// Puts an item in its hand.
    pub fn give(self, item: Item, count: u32) {
        let kind = item.0;
        if let Some(i) = self.item_player().filter(|_| kind < 19 || (21..256).contains(&kind)) { unsafe { mem::write(i + 0x8C, kind); mem::write(i + 0x90, if kind < 19 { count.min(3) } else { count }); } }
    }
    /// Takes its item away.
    pub fn take(self) { if let Some(i) = self.item_player() { unsafe { mem::write(i + 0x8C, 20u32); mem::write(i + 0x90, 0u32); } } }
    /// Whether the items are spinning for it after an item box.
    pub fn drawing_item(self) -> bool { self.item_player().and_then(|i| mem::read::<u32>(i + 0x58)).unwrap_or(0) != 0 }
}

/// # How its race stands
impl Racer {
    /// The lap it's on, starting at 1.
    pub fn lap(self) -> u32 { self.info().and_then(|i| mem::read::<u16>(i + 0x24)).unwrap_or(0) as u32 }
    /// Makes the game count this lap as the one it's on.
    pub fn set_lap(self, lap: u32) {
        if let Some(i) = self.info() { let lap = lap.clamp(1, race::laps()); unsafe { mem::write(i + 0x24, lap as u16); mem::write(i + 0x26, lap as u8); } }
    }
    /// Its place, 1 to 12.
    pub fn place(self) -> u32 { self.info().and_then(|i| mem::read::<u8>(i + 0x20)).unwrap_or(0) as u32 }
    /// Who is one place ahead of it.
    pub fn ahead(self) -> Option<Racer> { at_place(self.place().checked_sub(1)?) }
    /// Who is one place behind it.
    pub fn behind(self) -> Option<Racer> { at_place(self.place() + 1) }
    /// How far through the race: 1.0 is the start of lap 1, 2.5 is halfway through lap 2.
    pub fn progress(self) -> f32 { self.info().and_then(|i| mem::read(i + 0xC)).unwrap_or(0.) }
    /// The checkpoint it last passed.
    pub fn checkpoint(self) -> usize { self.info().and_then(|i| mem::read::<u16>(i + 0xA)).unwrap_or(0) as usize }
    /// Driving against the race.
    pub fn wrong_way(self) -> bool { self.flags() & 4 != 0 }
    pub fn finished(self) -> bool { self.flags() & 2 != 0 }
    fn flags(self) -> u32 { self.info().and_then(|i| mem::read(i + 0x38)).unwrap_or(0) }
    /// Its points in a battle.
    pub fn score(self) -> u32 { self.info().and_then(|i| mem::read::<u16>(i + 0x22)).unwrap_or(0) as u32 }
    pub fn set_score(self, points: u32) { if let Some(i) = self.info() { unsafe { mem::write(i + 0x22, points.min(999) as u16); } } }
    /// Ends its race, as crossing the last line would, with the time the race has run.
    pub fn finish(self) {
        let Some(info) = self.info().filter(|_| race::started() && !self.finished()) else { return };
        let ms = (race::frames().saturating_sub(240) as u64 * 1001 / 60) as u32;
        // the game's way of writing a time: minutes, seconds, thousandths, and that it counts
        #[repr(C)]
        struct Time { table: u32, minutes: u16, seconds: u8, pad: u8, ms: u16, counts: u8 }
        let time = Time { table: 0, minutes: (ms / 60_000).min(99) as u16, seconds: (ms / 1000 % 60) as u8, pad: 0, ms: (ms % 1000) as u16, counts: 1 };
        let f: extern "C" fn(u32, *const Time, u32, u32) = unsafe { raw::function(places::end_race()) };
        f(info, &time, 0, 0);
    }
    /// A place on the road so many units ahead of it, along the checkpoints.
    pub fn road_ahead(self, distance: f32) -> Option<track::Point> { track::ahead(self.position(), self.checkpoint(), distance) }

    /// Puts it on the road just past checkpoint `n`, facing along it and standing still, and has the game count it as
    /// having got there: checkpoint, lap, progress and respawn point. False outside a race or for a number the
    /// track doesn't have.
    pub fn place_at_checkpoint(self, n: usize) -> bool {
        let (Some(info), Some(spot)) = (self.info().filter(|_| race::active()), track::road(n, 0.4)) else { return false };
        let Some(checkpoint) = track::checkpoints().nth(n) else { return false };
        self.teleport(spot.position + Vec3::UP * 10., spot.direction());

        let was = self.checkpoint();
        let lap = self.lap();
        // behind the line at the start it isn't on lap 1 yet, unless it's placed past the line
        let behind = lap == 0 && n >= was;
        let key = track::checkpoints().take(n + 1).filter_map(|c| c.key).last().unwrap_or(0);
        unsafe {
            // with no key point reached, the game can't count a lap while it's being told
            mem::write(info + 0x27, 0u8);
            mem::write(info + 0x28, 0u8);
            let update: extern "C" fn(u32, u32, u32, f32) -> u32 = raw::function(places::update_checkpoint());
            update(info, n as u32, 0, 0.);
            if !behind {
                let lap = lap.max(1) as u16;
                mem::write(info + 0x24, lap);
                mem::write(info + 0x26, lap as u8);
                mem::write(info + 0x27, key);
                mem::write(info + 0x28, key);
            }
            mem::write(info + 0x21, checkpoint.respawn as u8);
        }
        true
    }
}

/// # Inside the game, for [`mem`](crate::mem) and [`raw`](crate::raw)
impl Racer {
    /// The game's record of how this racer is doing.
    pub fn info(self) -> Option<u32> {
        if self.0 >= 12 { return None; }
        mem::chain(places::race_info(), &[0xC, self.0 as u32 * 4])
    }
    /// The game's table of pointers to the parts of this kart.
    pub fn pointers(self) -> Option<u32> {
        if self.0 >= 12 { return None; }
        mem::chain(places::karts(), &[0x20, self.0 as u32 * 4, 0])
    }
    /// The part that moves it around (speed, boosts, turning).
    pub fn movement(self) -> Option<u32> { mem::pointer(self.pointers()? + 0x28) }
    /// The part that knows what it's doing (in the air, boosting, hit).
    pub fn status(self) -> Option<u32> { mem::pointer(self.pointers()? + 4) }
    /// Its place in the physics world.
    pub fn physics(self) -> Option<u32> { mem::chain(self.pointers()? + 8, &[0x90, 4]) }
}
