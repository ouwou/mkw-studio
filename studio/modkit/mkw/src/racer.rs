//! The karts and bikes in the race: up to twelve. Racer 0 is the first player on this console.
//!
//! A [`Racer`] is only a number, so it may be kept; every call looks the racer up again and does nothing when
//! there is no race.
use crate::{math::Vec3, mem, places, race, raw};

/// What can happen to a kart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Damage { Banana = 0, Goomba = 1, Shell = 2, Star = 3, Chomp = 4, Car = 5, Bullet = 6, Explosion = 7, Cataquack = 8, Fire = 9, Shock = 10, Pow = 11, Thwomp = 12, Mega = 13, CarSquash = 14, Zapper = 15, SquashRespawn = 16, ThunderCloud = 17 }

/// One of the twelve places in a race.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Racer(pub usize);

/// The racers of the race that's going on.
pub fn all() -> impl Iterator<Item = Racer> { (0..12).filter_map(get) }
/// Racer number `index`, if there is one.
pub fn get(index: usize) -> Option<Racer> { (index < 12 && Racer(index).pointers().is_some() && Racer(index).info().is_some()).then_some(Racer(index)) }
/// The first player.
pub fn player() -> Racer { Racer(0) }

impl Racer {
    pub fn index(self) -> usize { self.0 }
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

    fn vec(at: u32) -> Vec3 { Vec3::new(mem::read(at).unwrap_or(0.), mem::read(at + 4).unwrap_or(0.), mem::read(at + 8).unwrap_or(0.)) }
    fn set_vec(at: u32, v: Vec3) {
        if !v.is_finite() { return; }
        unsafe { mem::write(at, v.x); mem::write(at + 4, v.y); mem::write(at + 8, v.z); }
    }
    pub fn position(self) -> Vec3 { self.physics().map_or(Vec3::ZERO, |p| Self::vec(p + 0x68)) }
    /// Moves it somewhere else, at once.
    pub fn set_position(self, to: Vec3) { if let Some(p) = self.physics() { Self::set_vec(p + 0x68, to); } }
    /// How far it moved in the last frame.
    pub fn velocity(self) -> Vec3 { self.physics().map_or(Vec3::ZERO, |p| Self::vec(p + 0xD4)) }
    /// The way it's driving.
    pub fn forward(self) -> Vec3 { self.movement().map_or(Vec3::ZERO, |m| Self::vec(m + 0x5C)) }
    /// Speed along its own direction, in units a frame. About 80 is a kart at full speed in 150cc.
    pub fn speed(self) -> f32 { self.movement().and_then(|m| mem::read(m + 0x20)).unwrap_or(0.) }
    pub fn set_speed(self, v: f32) { if let Some(m) = self.movement().filter(|_| v.is_finite()) { unsafe { mem::write(m + 0x20, v.clamp(-150., 150.)); } } }
    /// Pushes it upwards, as a ramp would.
    pub fn launch(self, up: f32) {
        if let Some(p) = self.physics().filter(|_| up.is_finite()) {
            unsafe { mem::write(p + 0x78, up); }
            self.set_position(self.position() + Vec3::UP * 30.);
        }
    }
    /// The lap it's on, starting at 1.
    pub fn lap(self) -> u32 { self.info().and_then(|i| mem::read::<u16>(i + 0x24)).unwrap_or(0) as u32 }
    /// Its place, 1 to 12.
    pub fn place(self) -> u32 { self.info().and_then(|i| mem::read::<u8>(i + 0x20)).unwrap_or(0) as u32 }
    /// How far through the race: 1.0 is the start of lap 1, 2.5 is halfway through lap 2.
    pub fn progress(self) -> f32 { self.info().and_then(|i| mem::read(i + 0xC)).unwrap_or(0.) }
    /// The checkpoint it last passed.
    pub fn checkpoint(self) -> u32 { self.info().and_then(|i| mem::read::<u16>(i + 0xA)).unwrap_or(0) as u32 }
    pub fn finished(self) -> bool { self.info().and_then(|i| mem::read::<u32>(i + 0x38)).is_some_and(|f| f & 2 != 0) }
    fn bits(self, offset: u32) -> u32 { self.status().and_then(|s| mem::read(s + offset)).unwrap_or(0) }
    pub fn on_ground(self) -> bool { self.bits(4) & 0x4_0000 != 0 }
    pub fn boosting(self) -> bool { self.bits(4) & 0x10_0000 != 0 }
    pub fn drifting(self) -> bool { self.bits(4) & 4 != 0 }
    pub fn wheelie(self) -> bool { self.bits(4) & 0x2000_0000 != 0 }
    /// Reeling from a hit.
    pub fn hit(self) -> bool { self.bits(8) & 1 != 0 }
    /// Whether a person drives it on this console.
    pub fn human(self) -> bool { crate::race::player_settings(self.0).and_then(|s| mem::read::<u32>(s + 0x10)) == Some(0) }
    /// The game's number for who is driving.
    pub fn character(self) -> u32 { crate::race::player_settings(self.0).and_then(|s| mem::read(s + 0xC)).unwrap_or(0) }
    /// The game's number for the kart or bike.
    pub fn vehicle(self) -> u32 { crate::race::player_settings(self.0).and_then(|s| mem::read(s + 8)).unwrap_or(0) }

    fn inventory(self) -> Option<u32> {
        if self.0 >= 12 { return None; }
        let manager = mem::pointer(places::item_manager())?;
        let players = mem::pointer(manager + 0x14)?;
        let at = players + 0x248 * self.0 as u32 + 0x88;
        mem::valid(at, 0x2C).then_some(at)
    }
    /// The item it holds (the game's number) and how many; nothing while empty-handed.
    pub fn item(self) -> Option<(u32, u32)> {
        let i = self.inventory()?;
        let (kind, count) = (mem::read::<u32>(i + 4)?, mem::read::<u32>(i + 8)?);
        (count > 0 && kind != 20 && kind < 256).then_some((kind, count))
    }
    /// Puts an item in its hand. See [`item`](crate::racer::item) for the numbers.
    pub fn give(self, kind: u32, count: u32) {
        if let Some(i) = self.inventory().filter(|_| kind < 19 || (21..256).contains(&kind)) { unsafe { mem::write(i + 4, kind); mem::write(i + 8, if kind < 19 { count.min(3) } else { count }); } }
    }
    /// Takes its item away.
    pub fn take(self) { if let Some(i) = self.inventory() { unsafe { mem::write(i + 4, 20u32); mem::write(i + 8, 0u32); } } }

    fn call_movement(self, f: u32) { if let Some(m) = self.movement().filter(|_| race::active()) { let f: extern "C" fn(u32) = unsafe { raw::function(f) }; f(m); } }
    /// The boost of a mushroom.
    pub fn mushroom(self) { self.call_movement(places::activate_mushroom()) }
    /// Makes it invincible and fast, as a star does.
    pub fn star(self) { self.call_movement(places::activate_star()) }
    /// Makes it giant, as a mega mushroom does.
    pub fn mega(self) { self.call_movement(places::activate_mega()) }
    /// Sprays ink on it, as a blooper does.
    pub fn ink(self) { if let Some(m) = self.movement().filter(|_| race::active()) { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::apply_ink()) }; f(m, 1); } }
    /// The boost for holding the throttle at the right moment of the countdown, for `frames` frames.
    pub fn start_boost(self, frames: u32) { if let Some(m) = self.movement().filter(|_| race::active()) { let f: extern "C" fn(u32, u32) = unsafe { raw::function(places::start_boost()) }; f(m, frames.min(600)); } }
    /// Hurts it: spins it out, throws it, squashes it. False when the game wouldn't (a star, already hit, ...).
    pub fn damage(self, kind: Damage) -> bool {
        let Some(d) = self.pointers().and_then(|p| mem::pointer(p + 0x2C)).filter(|_| race::active()) else { return false };
        let mut applied = 0u32;
        let f: extern "C" fn(u32, u32, u32, u32, *mut u32, u32, u32) -> u32 = unsafe { raw::function(places::set_damage()) };
        f(d, kind as u32, 0, 1, &mut applied, self.0 as u32, 0) & 0xFF != 0
    }
    /// Has Lakitu pick it up and put it back on the track.
    pub fn respawn(self) { if let Some(c) = self.pointers().and_then(|p| mem::pointer(p + 0x30)).filter(|_| race::active()) { let f: extern "C" fn(u32) = unsafe { raw::function(places::activate_oob()) }; f(c); } }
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
    /// The speed its kart is built for, in units a frame; the game works its other speeds out from this.
    pub fn top_speed(self) -> f32 { self.movement().and_then(|m| mem::read(m + 0x14)).unwrap_or(0.) }
    /// Makes the kart faster or slower until the race ends.
    pub fn set_top_speed(self, v: f32) { if let Some(m) = self.movement().filter(|_| v.is_finite()) { unsafe { mem::write(m + 0x14, v.clamp(0., 140.)); } } }
    /// Call every frame: how strongly it falls while in the air, 1 as usual, 0.3 floaty, 0 not at all.
    pub fn gravity(self, scale: f32) {
        if !scale.is_finite() || self.on_ground() || !race::started() { return; }
        if let Some(p) = self.physics() {
            let falling: f32 = mem::read(p + 0x78).unwrap_or(0.);
            unsafe { mem::write(p + 0x78, falling + 1.3 * (1. - scale)); }
        }
    }
    /// The kind of ground under it, if there is any within reach. See [`collision`](crate::collision).
    pub fn ground(self) -> Option<crate::collision::Hit> { crate::collision::below(self.position() + Vec3::UP * 100., 600.) }

    /// Puts it on the road just past checkpoint `n`, facing along it and standing still, and has the game count it as
    /// having got there: checkpoint, lap, progress and respawn point. False outside a race or for a number the
    /// track doesn't have.
    pub fn place_at_checkpoint(self, n: usize) -> bool {
        let (Some(map), Some(info), Some(movement)) = (crate::track::kmp(), self.info().filter(|_| race::active()), self.movement()) else { return false };
        let middle = |i: usize| map.checkpoints().nth(i).map(|c| (c.left + c.right) * 0.5);
        let (Some(checkpoint), Some(here), Some(ahead)) = (map.checkpoints().nth(n), middle(n), middle(map.after(n))) else { return false };
        let Some(respawn) = map.respawns().nth(checkpoint.respawn as usize).map(|p| p.position) else { return false };
        let spot = here.lerp(ahead, 0.4);
        // checkpoints have no height; the road is looked for around that of the respawn point
        let from = Vec3::new(spot.x, respawn.y + 800., spot.z);
        let at = crate::collision::below(from, 6000.).map_or(respawn, |g| g.at + Vec3::UP * 10.);
        let way = ahead - here;
        let angles = Vec3::new(0., crate::math::atan2(way.x, way.z) * 180. / crate::math::PI, 0.);
        let set: extern "C" fn(u32, *const Vec3, *const Vec3) = unsafe { raw::function(places::set_physics()) };
        set(movement, &at, &angles);
        self.set_speed(0.);

        let was = self.checkpoint() as usize;
        let lap = self.lap();
        // behind the line at the start it isn't on lap 1 yet, unless it's placed past the line
        let behind = lap == 0 && n >= was;
        let key = map.checkpoints().take(n + 1).filter(|c| c.kind != 255).last().map_or(0, |c| c.kind);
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

    /// What it is pressing.
    pub fn input(self) -> crate::input::Input { self.info().and_then(|i| mem::pointer(i + 0x48)).map_or_else(Default::default, crate::input::of) }
}

/// The game's numbers for items. A distribution's own new items follow from [`FIRST_NEW`](item::FIRST_NEW) on, in their order there.
pub mod item {
    pub const FIRST_NEW: u32 = 21;
    pub const GREEN_SHELL: u32 = 0;
    pub const RED_SHELL: u32 = 1;
    pub const BANANA: u32 = 2;
    pub const FAKE_ITEM_BOX: u32 = 3;
    pub const MUSHROOM: u32 = 4;
    pub const TRIPLE_MUSHROOM: u32 = 5;
    pub const BOB_OMB: u32 = 6;
    pub const BLUE_SHELL: u32 = 7;
    pub const LIGHTNING: u32 = 8;
    pub const STAR: u32 = 9;
    pub const GOLDEN_MUSHROOM: u32 = 10;
    pub const MEGA_MUSHROOM: u32 = 11;
    pub const BLOOPER: u32 = 12;
    pub const POW_BLOCK: u32 = 13;
    pub const THUNDER_CLOUD: u32 = 14;
    pub const BULLET_BILL: u32 = 15;
    pub const TRIPLE_GREEN_SHELL: u32 = 16;
    pub const TRIPLE_RED_SHELL: u32 = 17;
    pub const TRIPLE_BANANA: u32 = 18;
}
