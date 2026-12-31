//! A low gravity zone around one checkpoint: karts float, the light turns blue.
#![no_std]
use mkw::prelude::*;

/// The zone reaches this far around the respawn point of checkpoint `CHECKPOINT`.
const CHECKPOINT: usize = 0;
const REACH: f32 = 6000.;

#[derive(Default)]
struct LowGravity { centre: Option<Vec3> }
impl Mod for LowGravity {
    fn race_start(&mut self) {
        self.centre = track::kmp().and_then(|map| {
            let checkpoint = map.checkpoints().nth(CHECKPOINT)?;
            Some(map.respawns().nth(checkpoint.respawn as usize)?.position)
        });
    }
    fn frame(&mut self) {
        let Some(centre) = self.centre else { return };
        for r in racer::all() {
            if r.position().distance(centre) > REACH { continue; }
            r.gravity(0.25);
            if r == racer::player() { light::tint(Color(0x8090FFFF)); }
        }
    }
}
export!(LowGravity);
