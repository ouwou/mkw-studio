//! A mini game: coins wait at every fifth checkpoint; drive through them for points. The best score stays.
#![no_std]
use mkw::prelude::*;

#[derive(Default)]
struct CoinHunt { coins: Vec<Vec3>, score: u32, best: u32 }
impl Mod for CoinHunt {
    fn race_start(&mut self) {
        // fields of the mod live on from race to race; only a swap or a restart of the game empties them
        self.score = 0;
        self.coins = track::kmp().map(|map| {
            map.checkpoints().step_by(5).filter_map(|c| map.respawns().nth(c.respawn as usize).map(|p| p.position)).collect()
        }).unwrap_or_default();
        self.coins.dedup_by(|a, b| a.distance(*b) < 100.);
        log!("{} coins on this track", self.coins.len());
    }
    fn frame(&mut self) {
        if !race::started() { return; }
        let me = racer::player().position();
        let before = self.coins.len();
        self.coins.retain(|coin| coin.distance(me) > 700.);
        let taken = (before - self.coins.len()) as u32;
        if taken > 0 {
            self.score += taken;
            self.best = self.best.max(self.score);
            sound::play(sound::id::BACK);
            log!("coin! {} points", self.score);
        }
    }
    fn draw(&mut self) {
        if race::active() { draw::text(20., 60., 20., Color::YELLOW, text!("COINS {}  BEST {}", self.score, self.best).as_str()); }
    }
}
export!(CoinHunt);
