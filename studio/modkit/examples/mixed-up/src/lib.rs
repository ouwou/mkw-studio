//! Every now and then left is right and right is left, for everyone.
//! `controls` sees what each racer presses before the kart follows it, and may change it.
#![no_std]
use mkw::prelude::*;

tune! {
    /// Seconds between two times, and how long each lasts.
    CALM: f32 = 15., 2. ..=60.;
    MIXED: f32 = 6., 1. ..=30.;
}

#[derive(Default)]
struct MixedUp { until: Timer, next: Timer }
impl Mod for MixedUp {
    fn go(&mut self) { self.next = Timer::seconds(CALM.get()); }
    fn racing(&mut self) {
        if !self.next.rings() { return; }
        self.until = Timer::seconds(MIXED.get());
        self.next = Timer::seconds(MIXED.get() + CALM.get());
        announce!("Mixed up!");
        sound::play(Sound::ALARM);
    }
    fn controls(&mut self, _who: Racer, input: &mut Input) {
        if self.until.running() { input.x = -input.x; }
    }
    fn draw(&mut self) {
        if self.until.running() { draw::bar(draw::width() / 2. - 100., 440., 200., 14., self.until.left() / MIXED.get(), Color::PURPLE); }
    }
    fn race_end(&mut self) { *self = Self::default(); }
}
export!(MixedUp);
