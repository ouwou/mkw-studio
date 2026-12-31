//! An empty mod that shows the speed.
//! Every function here is optional: keep the ones you need, or add others from `Mod`
//! (lap, finish, item, hit, boost, race_end and so on). `log!` writes to the studio.
#![no_std]
use mkw::prelude::*;

#[derive(Default)]
struct MyMod;

impl Mod for MyMod {
    fn race_start(&mut self) {
        log!("A race with {} laps has been loaded", race::laps());
    }
    fn draw(&mut self) {
        if race::started() {
            draw::text(20., 440., 16., Color::WHITE, text!("speed {:.0}", racer::player().speed()).as_str());
        }
    }
}
export!(MyMod);
