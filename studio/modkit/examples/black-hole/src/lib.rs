//! An effect for the studio's new items: a black hole opens ahead of whoever used the item. Everyone it's meant for and
//! near enough is torn off the road, swings around it, and is let go.
//! On the page of the item choose "From a mod", call it "Black hole", and pick "Everyone else". The value is how hard
//! it pulls: 200 is a good one, and below 100 karts at full speed get away.
#![no_std]
use mkw::{math::{PI, cos, sin}, prelude::*};

const LASTS: u32 = 240;
const REACH: f32 = 20_000.;

#[derive(Default)]
struct BlackHole { pulls: [Pull; 12], holes: [u32; 12] }
#[derive(Default, Clone, Copy)]
struct Pull { frames: u32, to: usize, by: f32 }
fn middle(from: Racer) -> Vec3 { from.position() + from.forward() * 2900. + Vec3::UP * 800. }

impl Mod for BlackHole {
    fn effect(&mut self, which: Effect, who: Racer, from: Racer, value: i32) {
        if !which.is("Black hole") { return; }
        self.holes[from.index()] = LASTS;
        let far = who.position().distance(middle(from));
        log!("racer {}: {} away from the hole of racer {}", who.index(), far as i32, from.index());
        if who != from && far < REACH { self.pulls[who.index()] = Pull { frames: LASTS, to: from.index(), by: value as f32 }; }
    }
    fn frame(&mut self) {
        for h in &mut self.holes { *h = h.saturating_sub(1); }
        for who in racer::all() {
            let p = &mut self.pulls[who.index()];
            if p.frames == 0 { continue; }
            p.frames -= 1;
            let Some(from) = racer::get(p.to) else { continue };
            // each has a place of its own on the way around, so that nobody ends up inside another
            let turn = who.index() as f32 * PI / 6. + p.frames as f32 * 0.09;
            let side = from.forward().cross(Vec3::UP).normalize();
            let to = middle(from) + side * (cos(turn) * 1000.) + Vec3::UP * (sin(turn) * 680.);
            let way = to - who.position();
            who.set_position(if way.length() > p.by { who.position() + way.normalize() * p.by } else { to });
            who.gravity(0.);
        }
    }
    fn draw(&mut self) {
        for from in racer::all() {
            let left = self.holes[from.index()];
            if left == 0 { continue; }
            let Some((x, y, size)) = camera::screen(middle(from)) else { continue };
            // opens and closes
            let r = 420. * size * (left.min(LASTS - left).min(20) as f32 / 20.);
            let at = |angle: f32, far: f32| (x + cos(angle) * far, y + sin(angle) * far * 0.8);
            for arm in 0..5 {
                let start = arm as f32 * 2. * PI / 5. - left as f32 * 0.12;
                for i in 0..14u8 {
                    let (a, b) = (i as f32 / 14., (i + 1) as f32 / 14.);
                    let shade = Color::rgba(150 - 5 * i, 60, 255, 230 - 15 * i);
                    draw::line(at(start + a * 2.4, r * (0.8 + a)), at(start + b * 2.4, r * (0.8 + b)), r * 0.36 * (1. - a) + 1., shade);
                }
            }
            for (part, c) in [(1.08, Color::rgba(190, 120, 255, 255)), (0.98, Color::BLACK)] {
                for i in 0..12 {
                    let step = |n: usize| at(n as f32 * PI / 12., r * part);
                    draw::shape([(x, y), step(2 * i), step(2 * i + 1), step(2 * i + 2)], c);
                }
            }
        }
    }
    fn race_end(&mut self) { *self = Self::default(); }
}
export!(BlackHole);
