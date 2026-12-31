//! Every twenty seconds whoever is last is out.
#![no_std]
use mkw::prelude::*;

tune! {
    /// Seconds between two of them.
    EVERY: f32 = 20., 5. ..=60.;
}

#[derive(Default)]
struct Elimination { next: Timer, out: [bool; 12] }
impl Mod for Elimination {
    fn go(&mut self) {
        self.out = [false; 12];
        self.next = Timer::seconds(EVERY.get());
    }
    fn racing(&mut self) {
        if !self.next.rings() { return; }
        let mut left: Vec<Racer> = racer::by_place().filter(|r| !self.out[*r] && !r.finished()).collect();
        if let Some(last) = left.pop() && !left.is_empty() {
            self.out[last] = true;
            last.finish();
            sound::play(Sound::TIME_UP);
            announce!("{last} is out!");
        }
        if left.len() > 1 { self.next = Timer::seconds(EVERY.get()); }
    }
    fn draw(&mut self) {
        if !self.next.running() { return; }
        let part = self.next.left() / EVERY.get();
        draw::ring((62., 170.), 26., 6., part, if part < 0.25 { Color::RED } else { Color::WHITE });
        draw::text(62., 170., text!("{:.0}", self.next.left())).center().middle();
    }
    fn race_end(&mut self) { self.next.stop(); }
}
export!(Elimination);
