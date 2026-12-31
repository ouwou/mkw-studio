//! Moves the first object of one kind back and forth across the road.
#![no_std]
use mkw::prelude::*;

/// Every track has item boxes; `Kind` knows all the others too.
const WHAT: Kind = Kind::ITEM_BOX;
tune! {
    /// From one end to the other.
    FAR: f32 = 900., 0. ..=5000.;
}

#[derive(Default)]
struct Slider { found: Option<(Object, Vec3)>, swing: Tween }
impl Mod for Slider {
    fn race_start(&mut self) {
        self.found = objects::of(WHAT).next().map(|o| (o, o.position()));
        self.swing = Tween::seconds(4.).ease(Ease::Swing).looping();
    }
    fn race_end(&mut self) { self.found = None; }
    fn racing(&mut self) {
        let Some((object, home)) = self.found else { return };
        let way = Vec3::new(FAR.get() / 2., 0., 0.);
        object.set_position(self.swing.between(home - way, home + way));
    }
}
export!(Slider);
