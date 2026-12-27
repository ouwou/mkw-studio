//! course.kcl: what karts touch. Reading and repainting; geometry stays as it is.
use crate::archive::{Result, be32};

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [[f32; 3]; 3],
    pub n: [f32; 3],
    pub flag: u16,
}
fn v3(b: &[u8], at: usize) -> Option<[f32; 3]> {
    let x = b.get(at..at + 12)?;
    Some([0, 4, 8].map(|k| f32::from_be_bytes(x[k..k + 4].try_into().unwrap())))
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// One entry per stored triangle. Broken ones come back flattened to a point, so numbering stays the file's own.
pub fn parse(b: &[u8]) -> Result<Vec<Tri>> {
    let [pos, nrm, tri, tree] = [be32(b, 0)? as usize, be32(b, 4)? as usize, be32(b, 8)? as usize + 16, be32(b, 12)? as usize];
    if tree < tri || tree > b.len() || pos >= b.len() || nrm >= b.len() {
        return Err("This collision file is damaged.".into());
    }
    let read = |i: usize| -> Option<Tri> {
        let r = &b[tri + i * 16..tri + i * 16 + 16];
        let h = |k: usize| u16::from_be_bytes([r[k], r[k + 1]]) as usize;
        let len = f32::from_be_bytes(r[..4].try_into().unwrap());
        let n = |k| v3(b, nrm + h(k) * 12);
        let (p, d, a, bb, c) = (v3(b, pos + h(4) * 12)?, n(6)?, n(8)?, n(10)?, n(12)?);
        let (ca, cb) = (cross(a, d), cross(bb, d));
        let at = |x: [f32; 3]| { let k = len / dot(x, c); [p[0] + x[0] * k, p[1] + x[1] * k, p[2] + x[2] * k] };
        let t = Tri { p: [p, at(cb), at(ca)], n: d, flag: h(14) as u16 };
        t.p.iter().flatten().all(|x| x.is_finite() && x.abs() < 1e7).then_some(t)
    };
    Ok((0..(tree - tri) / 16).map(|i| read(i).unwrap_or(Tri { p: [[0.; 3]; 3], n: [0., 1., 0.], flag: 0 })).collect())
}
/// Changes what a triangle is made of.
pub fn set_flag(b: &mut [u8], i: usize, flag: u16) -> Result<()> {
    let at = be32(b, 8)? as usize + 16 + i * 16 + 14;
    b.get_mut(at..at + 2).ok_or("No such triangle.")?.copy_from_slice(&flag.to_be_bytes());
    Ok(())
}

/// Name, what it does, and the colour the studio draws it in.
pub const SURFACES: [(&str, &str, u32); 32] = [
    ("Road", "Normal ground.", 0x9aa3ad),
    ("Slippery road", "Sand or dirt: a little less grip, no slowdown.", 0xc9b183),
    ("Light off-road", "Slows karts a little.", 0xa3b86c),
    ("Off-road", "Slows karts, like grass.", 0x6fa04a),
    ("Heavy off-road", "Slows karts a lot.", 0x4c7a35),
    ("Ice", "Very little grip.", 0xa8dcf0),
    ("Boost panel", "Gives a speed boost, as a mushroom does.", 0xff9d2e),
    ("Boost ramp", "Boosts and throws karts into the air, where they can do a trick.", 0xffc22e),
    ("Jump pad", "Throws karts up to a set height. The variant picks how high.", 0xf6e05e),
    ("Item road", "Only items touch it.", 0x7fd6c2),
    ("Solid fall", "You can touch it, but you're put back on the track, as with lava.", 0xc7462e),
    ("Moving water", "Pushes karts along a route, slowly.", 0x3f8fe0),
    ("Wall", "Solid.", 0x7d6bb0),
    ("Invisible wall", "Solid, without sparks or sound.", 0x9e8fd0),
    ("Item wall", "Only items hit it.", 0x5fb3a3),
    ("Wall 2", "Solid, like Wall.", 0x6a5a99),
    ("Fall boundary", "Touching it counts as falling: you go back to a respawn point.", 0xe0403c),
    ("Cannon", "Launches karts. The variant is the number of the cannon target.", 0xe85fb0),
    ("Recalculate", "CPU drivers touching it work out their way again.", 0x8a8f55),
    ("Half-pipe ramp", "Karts can ride up and do tricks off the edge.", 0x55b5f0),
    ("Player wall", "Stops players; items and CPU drivers pass.", 0x8a78c4),
    ("Moving road", "Carries karts along, like a conveyor belt.", 0x3fc0b0),
    ("Sticky road", "Pulls karts down onto it, for loops and steep bends.", 0xb08f5a),
    ("Road 2", "Normal ground, like Road.", 0xaeb6c0),
    ("Sound trigger", "Invisible. Changes the music or echo when crossed.", 0xd070d8),
    ("Weak wall", "A wall you barely bounce off.", 0x948aa8),
    ("Effect trigger", "Invisible. Switches an effect, such as splashes or shade.", 0xb48cf0),
    ("Item switch", "Changes how items behave when crossed.", 0x6fd0a0),
    ("Half-pipe wall", "Invisible wall beside a half-pipe.", 0x7a90c8),
    ("Rotating road", "Spinning floor.", 0x40b8a0),
    ("Special wall", "A wall whose effect depends on the variant.", 0x8468a0),
    ("Invisible wall 2", "Solid, like Invisible wall.", 0xa79ad6),
];
