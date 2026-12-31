//! A display of your own: a speed bar, the ground underfoot, and a name over everyone's head.
//! The heart is made here from numbers; a PNG in the mod's folder `pictures` is `picture!("name")`.
#![no_std]
use mkw::prelude::*;

const HEART: [&str; 7] = [
    " ## ## ",
    "#######",
    "#######",
    " ##### ",
    "  ###  ",
    "   #   ",
    "       ",
];

#[derive(Default)]
struct Hud { heart: Option<Picture>, shown: f32 }
impl Mod for Hud {
    fn load(&mut self) {
        self.heart = Some(Picture::new(7, 7, |x, y| if HEART[y as usize].as_bytes()[x as usize] == b'#' { Color::RED } else { Color::CLEAR }));
    }
    fn draw(&mut self) {
        if !race::active() { return; }
        let me = racer::player();
        // the middle is free of the game's own display
        let x = draw::width() / 2. - 105.;
        // follows the speed softly
        self.shown = self.shown.lerp(me.speed() / 110., 0.15);
        draw::bar(x, 446., 210., 18., self.shown, if me.boosting() { Color::YELLOW } else { Color::GREEN });
        if let Some(heart) = self.heart { draw::picture(x, 412., heart).size(28., 28.); }
        let ground = me.ground().filter(|_| me.on_ground());
        match ground {
            Some(ground) => draw::text(x + 36., 414., ground.surface),
            None => draw::text(x + 36., 414., "In the air"),
        };
        for who in racer::all().filter(|r| !r.human() && r.position().distance(me.position()) < 8000.) {
            draw::label(who.position() + Vec3::UP * 260., who).size(14.).covered();
        }
    }
}
export!(Hud);
