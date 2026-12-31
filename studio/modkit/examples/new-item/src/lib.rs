//! Another use for an item: the blooper becomes a rain of bananas on everyone ahead.
#![no_std]
use mkw::prelude::*;

#[derive(Default)]
struct BananaRain;
impl Mod for BananaRain {
    fn item_used(&mut self, who: Racer, item: Item) {
        if item != Item::BLOOPER { return; }
        announce!("{who} makes it rain!");
        for other in racer::all().filter(|r| r.place() < who.place()) {
            // three times, half a second apart
            task::run(async move {
                for _ in 0..3 {
                    items::spawn(Item::BANANA, who, other.position() + other.forward() * 1200. + Vec3::UP * 400.);
                    task::wait(0.5).await;
                }
            });
        }
    }
}
export!(BananaRain);
