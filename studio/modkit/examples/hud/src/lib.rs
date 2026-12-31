//! A heads-up display of your own: speed bar, ground underfoot and a small picture.
#![no_std]
use mkw::prelude::*;

// 0xRRGGBBAA, 8 to a row; 0 is see-through
const HEART: [u32; 40] = {
    const O: u32 = 0;
    const R: u32 = 0xE5484DFF;
    [O, R, R, O, O, R, R, O,
     R, R, R, R, R, R, R, R,
     O, R, R, R, R, R, R, O,
     O, O, R, R, R, R, O, O,
     O, O, O, R, R, O, O, O]
};

#[derive(Default)]
struct Hud;
impl Mod for Hud {
    fn draw(&mut self) {
        if !race::active() { return; }
        let me = racer::player();
        let x = draw::width() - 220.;
        draw::rect(x, 380., 200., 16., Color::SHADE);
        draw::rect(x, 380., (me.speed() / 110.).clamp(0., 1.) * 200., 16., if me.boosting() { Color::YELLOW } else { Color::GREEN });
        draw::picture(x, 340., 4., 8, &HEART);
        match me.ground() {
            Some(ground) => draw::text(x + 40., 345., 16., Color::WHITE, text!("GROUND {}", ground.kind).as_str()),
            None => draw::text(x + 40., 345., 16., Color::WHITE, "IN THE AIR"),
        };
    }
}
export!(Hud);
