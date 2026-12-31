//! Moves the first object of one kind back and forth across the road.
#![no_std]
use mkw::prelude::*;
use mkw::time::{Ease, Tween};

/// The kind of object to move: 101 is an item box, which every track has.
const KIND: u32 = 101;
const FAR: f32 = 900.;

#[derive(Default)]
struct Slider { found: Option<(Object, Vec3)>, swing: Tween }
impl Mod for Slider {
    fn race_start(&mut self) {
        self.found = objects::of_kind(KIND).next().map(|o| (o, o.position()));
        self.swing = Tween::seconds(4.).ease(Ease::Swing).looping();
    }
    fn race_end(&mut self) { self.found = None; }
    fn frame(&mut self) {
        let Some((object, home)) = self.found else { return };
        let t = self.swing.tick();
        object.set_position(home + Vec3::new(FAR * (t - 0.5), 0., 0.));
    }
}
export!(Slider);
