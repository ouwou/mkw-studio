//! A new item: the blooper becomes a banana rain on everyone ahead.
#![no_std]
use mkw::prelude::*;
use mkw::items::{self, thing};

#[derive(Default)]
struct BananaRain;
impl Mod for BananaRain {
    fn item_used(&mut self, who: Racer, kind: u32) {
        if kind != item::BLOOPER { return; }
        log!("banana rain from racer {}", who.index());
        for other in racer::all().filter(|r| r.place() < who.place()) {
            let ahead = other.position() + other.forward() * 900. + Vec3::UP * 400.;
            items::spawn(thing::BANANA, who.index(), ahead);
        }
    }
}
export!(BananaRain);
