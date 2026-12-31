//! Logs laps and moves an object on lap 2.
//! The object goes into the first player's way; the counter is kept when the code is swapped.
#![no_std]
use mkw::prelude::*;

keep! {
    struct Laps {
        seen: u32,
        moved: bool,
    }
}

impl Mod for Laps {
    fn race_start(&mut self) {
        self.moved = false;
        log!("{} objects on this track", objects::count());
    }
    fn lap(&mut self, who: Racer, lap: u32) {
        self.seen += 1;
        log!("racer {} begins lap {} after {:.1} s", who.index(), lap, race::time());
        if who.index() == 0 && lap == 2 && !self.moved {
            let me = who.position();
            let ahead = me + who.forward() * 800.;
            if let Some(object) = objects::all().next() {
                let from = object.position();
                object.set_position(ahead);
                self.moved = true;
                log!("moved object {} from {:.0} {:.0} {:.0} to {:.0} {:.0} {:.0}", object.kind(), from.x, from.y, from.z, ahead.x, ahead.y, ahead.z);
            }
        }
    }
    fn draw(&mut self) {
        if race::active() {
            draw::text(20., 20., 16., Color::YELLOW, text!("LAPS SEEN {}", self.seen).as_str());
        }
    }
}
export!(Laps, keep);
