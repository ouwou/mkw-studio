//! An evening: orange light, haze, a camera from higher up, and other music.
#![no_std]
use mkw::prelude::*;

#[derive(Default)]
struct Sunset;
impl Mod for Sunset {
    fn frame(&mut self) {
        if !race::active() { return; }
        light::tint(Color(0xFF_A0_60_FF));
        light::fog(Color(0xE0_70_40_FF), 2000., 40000.);
        let me = racer::player();
        let ahead = me.forward();
        camera::look(me.position() - ahead * 900. + Vec3::UP * 600., me.position() + ahead * 400.);
    }
}
export!(Sunset);
