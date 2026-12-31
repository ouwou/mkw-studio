//! A mini game: coins spin over the road; drive through them for points. The best score stays, even after the game is off.
#![no_std]
use mkw::prelude::*;

tune! {
    /// How near one has to come.
    REACH: f32 = 400., 100. ..=2000.;
}

#[derive(Default)]
struct CoinHunt { coin: Option<Picture>, coins: Vec<Vec3>, score: u32, best: u32 }
impl Mod for CoinHunt {
    fn load(&mut self) {
        self.best = save::load("best").unwrap_or(0);
        self.coin = Some(Picture::new(32, 32, |x, y| {
            let far = vec2(x as f32 - 15.5, y as f32 - 15.5).length();
            let bar = (13..19).contains(&x) && (9..23).contains(&y);
            if far > 15.5 { Color::CLEAR } else if far > 12.5 || bar { Color::rgb(214, 140, 20) } else { Color::rgb(255, 214, 64) }
        }));
    }
    fn race_start(&mut self) {
        self.score = 0;
        self.coins = (0..track::checkpoints().count()).step_by(2).filter_map(|n| track::road(n, 0.5)).map(|p| p.position + Vec3::UP * 150.).collect();
        log!("{} coins on this track", self.coins.len());
    }
    fn race_end(&mut self) { self.coins.clear(); }
    fn racing(&mut self) {
        let before = self.coins.len();
        for me in racer::players() { self.coins.retain(|coin| coin.distance(me.position()) > REACH.get()); }
        let taken = (before - self.coins.len()) as u32;
        if taken == 0 { return; }
        self.score += taken;
        sound::play(Sound::POINT_RED);
        if self.coins.is_empty() { announce!("All of them!"); }
        if self.score > self.best {
            self.best = self.score;
            save::store("best", &self.best);
        }
    }
    fn draw(&mut self) {
        let Some(coin) = self.coin.filter(|_| race::active()) else { return };
        for (n, at) in self.coins.iter().enumerate() { draw::sprite(*at, 220., coin).squeeze((time::now() * 3. + n as f32).cos()); }
        draw::picture(28., 146., coin).size(26., 26.);
        draw::text(62., 146., text!("{}   best {}", self.score, self.best)).color(Color::YELLOW);
    }
}
export!(CoinHunt);
