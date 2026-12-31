//! An effect for the studio's new items: a black hole opens ahead of whoever used the item. Everyone it's meant for and
//! near enough is torn off the road, swings around it, and is let go.
//! On the page of the item choose "From a mod", call it "Black hole", and pick "Everyone else". The value is how hard
//! it pulls: 200 is a good one, and below 100 karts at full speed get away.
#![no_std]
use mkw::prelude::*;

tune! {
    /// Seconds it stays open.
    LASTS: f32 = 4., 1. ..=15.;
    /// How far away it still catches someone.
    REACH: f32 = 20000., 2000. ..=60000.;
}

#[derive(Default)]
struct BlackHole { holes: [Tween; 12], pulls: [Option<Pull>; 12] }
#[derive(Clone, Copy)]
struct Pull { to: Racer, by: f32 }
fn middle(from: Racer) -> Vec3 { from.position() + from.forward() * 2900. + Vec3::UP * 800. }

impl Mod for BlackHole {
    fn effect(&mut self, which: Effect, who: Racer, from: Racer, value: i32) {
        if !which.is("Black hole") { return; }
        self.holes[from] = Tween::seconds(LASTS.get());
        let far = who.position().distance(middle(from));
        log!("{who:?}: {far:.0} away from the hole of {from:?}");
        if who != from && far < REACH.get() { self.pulls[who] = Some(Pull { to: from, by: value as f32 }); }
    }
    fn racing(&mut self) {
        for who in racer::all() {
            let Some(pull) = self.pulls[who] else { continue };
            let hole = self.holes[pull.to];
            if hole.done() { self.pulls[who] = None; continue; }
            // each has a place of its own on the way around, so that nobody ends up inside another
            let turn = who.index() as f32 * PI / 6. - hole.value() * LASTS.get() * 5.4;
            let side = pull.to.forward().cross(Vec3::UP).normalize();
            let to = middle(pull.to) + side * (turn.cos() * 1000.) + Vec3::UP * (turn.sin() * 680.);
            who.set_position(who.position().approach(to, pull.by));
            who.gravity(0.);
        }
    }
    fn draw(&mut self) {
        for from in racer::all() {
            let hole = self.holes[from];
            if hole.done() { continue; }
            let Some(at) = camera::screen(middle(from)) else { continue };
            // opens and closes
            let age = hole.value();
            let r = 420. * at.scale * (age.min(1. - age) * 12.).min(1.);
            let place = |angle: f32, far: f32| vec2(at.x + angle.cos() * far, at.y + angle.sin() * far * 0.8);
            for arm in 0..5 {
                let start = arm as f32 * 2. * PI / 5. + time::now() * 7.;
                for i in 0..14u8 {
                    let (a, b) = (i as f32 / 14., (i + 1) as f32 / 14.);
                    let shade = Color::rgba(150 - 5 * i, 60, 255, 230 - 15 * i);
                    draw::line(place(start + a * 2.4, r * (0.8 + a)), place(start + b * 2.4, r * (0.8 + b)), r * 0.36 * (1. - a) + 1., shade);
                }
            }
            for (part, c) in [(1.08, Color::rgb(190, 120, 255)), (0.98, Color::BLACK)] {
                let edge: Vec<Vec2> = (0..24).map(|n| place(n as f32 * PI / 12., r * part)).collect();
                draw::shape(&edge, c);
            }
        }
    }
    fn race_end(&mut self) { *self = Self::default(); }
}
export!(BlackHole);
