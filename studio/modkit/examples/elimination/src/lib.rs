//! Every twenty seconds whoever is last is out.
#![no_std]
use mkw::prelude::*;
use mkw::time::Timer;

#[derive(Default)]
struct Elimination { next: Timer, out: [bool; 12] }
impl Mod for Elimination {
    fn go(&mut self) {
        self.out = [false; 12];
        self.next = Timer::seconds(20.);
    }
    fn frame(&mut self) {
        if !race::started() { return; }
        if self.next.tick() {
            let last = racer::all().filter(|r| !self.out[r.index()] && !r.finished()).max_by_key(|r| r.place());
            if let Some(last) = last {
                log!("racer {} is out, in place {}", last.index(), last.place());
                self.out[last.index()] = true;
                last.finish();
            }
            self.next = Timer::seconds(20.);
        }
    }
    fn draw(&mut self) {
        if self.next.running() { draw::text(20., 100., 20., Color::RED, text!("ELIMINATION IN {:.0}", self.next.left()).as_str()); }
    }
}
export!(Elimination);
