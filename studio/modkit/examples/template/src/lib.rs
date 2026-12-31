//! An empty mod that shows the speed.
//! Every function here is optional: keep the ones you need, or add others from `Mod` (lap, hit, item, trick, allow_hit
//! and so on). `log!` writes to the studio, `watch!(value)` shows a value on the screen, `tune!` makes sliders.
#![no_std]
use mkw::prelude::*;

#[derive(Default)]
struct MyMod;

impl Mod for MyMod {
    fn race_start(&mut self) {
        log!("{} laps on {}, and you are {}", race::laps(), race::course(), racer::player());
    }
    fn draw(&mut self) {
        if race::started() {
            draw::text(draw::width() / 2., 440., text!("{:.0} km/h", racer::player().speed())).size(24.).center();
        }
    }
}
export!(MyMod);
