//! An evening: orange light, haze, a camera from higher up, and the music of another course.
#![no_std]
use mkw::prelude::*;

tune! {
    LIGHT: Color = Color(0xFFA0_60FF);
    HAZE: Color = Color(0xE070_40FF);
    /// Where the haze hides everything.
    SIGHT: f32 = 40000., 5000. ..=150000.;
    HIGHER: f32 = 600., 100. ..=3000.;
}

#[derive(Default)]
struct Sunset;
impl Mod for Sunset {
    fn go(&mut self) { sound::music(Song::of(Course::DRY_DRY_RUINS, false)); }
    fn frame(&mut self) {
        if !race::active() { return; }
        light::tint(LIGHT.get());
        light::fog(HAZE.get(), 2000., SIGHT.get());
        for me in racer::players().filter(|_| race::started()) {
            let way = me.forward();
            me.look(me.position() - way * 900. + Vec3::UP * HIGHER.get(), me.position() + way * 400.);
        }
    }
}
export!(Sunset);
