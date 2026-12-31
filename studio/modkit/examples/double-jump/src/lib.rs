//! Jump again in the air: press the drift button once more after a hop, a ramp or a fall.
#![no_std]
use mkw::prelude::*;

tune! {
    POWER: f32 = 45., 10. ..=150.;
    JUMPS: u32 = 1, 0..=10;
}

#[derive(Default)]
struct DoubleJump { used: [u32; 12] }
impl Mod for DoubleJump {
    fn racing(&mut self) {
        for who in racer::players() {
            if who.on_ground() { self.used[who] = 0; continue; }
            if who.air_time() < 0.1 || self.used[who] >= JUMPS.get() || !who.input().pressed(Button::Drift) { continue; }
            self.used[who] += 1;
            who.launch(POWER.get());
            sound::play(Sound::PLACE_UP);
        }
    }
}
export!(DoubleJump);
