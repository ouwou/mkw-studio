//! Rules of your own: what items give, and who can be hurt by what.
//! `choose_item` and `allow_hit` are asked before it happens, and the game goes on with your answer.
#![no_std]
use mkw::prelude::*;

tune! {
    /// Whoever leads gets only this.
    LEADER_GETS: Item = Item::BANANA;
    /// A hit protects from the next ones for so many seconds.
    SAFE: f32 = 3., 0. ..=10.;
}

#[derive(Default)]
struct Rules { safe: [Timer; 12] }
impl Mod for Rules {
    fn choose_item(&mut self, who: Racer, item: Item) -> Item {
        if who.place() == 1 { return LEADER_GETS.get(); }
        // no blue shells, but a star for them
        if item == Item::BLUE_SHELL { Item::STAR } else { item }
    }
    fn allow_hit(&mut self, who: Racer, hit: Hit) -> bool {
        // one's own bananas and shells do nothing
        !self.safe[who].running() && hit.by != Some(who)
    }
    fn hit(&mut self, who: Racer, hit: Hit) {
        self.safe[who] = Timer::seconds(SAFE.get());
        match hit.by {
            Some(by) => log!("{who} was hit by {by}: {:?}", hit.how),
            None => log!("{who} was hit: {:?}", hit.how),
        }
    }
    fn draw(&mut self) {
        // a ring under everyone who is safe
        for who in racer::all().filter(|r| self.safe[*r].running()) { draw::circle_on_ground(who.position() + Vec3::UP * 20., 200., 30., Color::CYAN); }
    }
}
export!(Rules);
