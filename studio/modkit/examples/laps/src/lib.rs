//! Announces every lap, and puts an object of the track in your way on lap 2.
//! `keep!` makes a mod whose values stay when you change its code during a race.
#![no_std]
use mkw::prelude::*;

keep! {
    struct Laps {
        seen: u32,
        moved: bool,
        ahead: f32 = 1500.,
    }
}

impl Mod for Laps {
    fn race_start(&mut self) {
        self.moved = false;
        log!("{} objects on this track", objects::count());
    }
    fn lap(&mut self, who: Racer, lap: u32) {
        self.seen += 1;
        log!("{who} begins lap {lap} after {:.1} s", race::time());
        if !who.human() { return; }
        announce!("Lap {lap}");
        if lap == 2 && !self.moved && let Some(road) = who.road_ahead(self.ahead) && let Some(object) = objects::all().next() {
            object.set_position(road.position);
            self.moved = true;
            log!("{} moved to {:.0?}", object.kind(), road.position);
        }
    }
    fn draw(&mut self) {
        if race::active() { draw::text(150., 24., text!("Laps seen: {}", self.seen)).color(Color::YELLOW); }
    }
}
export!(Laps);
