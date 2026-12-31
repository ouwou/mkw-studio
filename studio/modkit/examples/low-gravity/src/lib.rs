//! A low gravity zone on the road: karts float, the light turns blue, a beam shows where it is.
//! The numbers in `tune!` become sliders in the studio: move them while you drive.
#![no_std]
use mkw::prelude::*;

tune! {
    /// Which checkpoint the zone is at.
    CHECKPOINT: u32 = 3, 0..=60;
    /// How far it reaches.
    REACH: f32 = 4000., 500. ..=20000.;
    /// How strongly karts fall inside: 1 is as always, 0 not at all.
    GRAVITY: f32 = 0.25, 0. ..=2.;
    LIGHT: Color = Color(0x8090_FFFF);
}

#[derive(Default)]
struct LowGravity { at: Option<(u32, Vec3)> }
impl Mod for LowGravity {
    fn race_end(&mut self) { self.at = None; }
    fn racing(&mut self) {
        // looked up again only when the slider has moved
        let n = CHECKPOINT.get();
        if self.at.is_none_or(|a| a.0 != n) { self.at = track::road(n as usize, 0.5).map(|p| (n, p.position)); }
        let Some((_, middle)) = self.at else { return };
        for who in racer::all().filter(|r| r.position().distance(middle) < REACH.get()) {
            who.gravity(GRAVITY.get());
            if who == racer::player() { light::tint(LIGHT.get()); }
        }
    }
    fn draw(&mut self) {
        let Some((_, middle)) = self.at else { return };
        draw::circle_on_ground(middle + Vec3::UP * 40., REACH.get(), 60., LIGHT.get());
        draw::beam(middle, 500., 8000., LIGHT.get().fade(0.6));
    }
}
export!(LowGravity);
