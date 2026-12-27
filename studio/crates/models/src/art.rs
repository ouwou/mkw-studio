//! Pictures the studio paints itself, so a new track looks like something before anyone draws a texture. All of them repeat without a seam.
use crate::tex::Image;

pub const KINDS: [&str; 22] = ["asphalt", "concrete", "dirt", "sand", "grass", "snow", "ice", "rock", "lava", "water", "wood", "brick", "metal", "kerb", "checker", "boost", "rainbow", "leaves", "bark", "windows", "banner", "tiles"];

fn hash(x: i32, y: i32, s: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); (h ^ h >> 15) as f32 / u32::MAX as f32 }
/// Soft noise that repeats after `n` cells, from 0 to 1.
fn soft(x: f32, y: f32, n: i32, s: u32) -> f32 {
    let (x, y) = (x * n as f32, y * n as f32); let (i, j) = (x.floor(), y.floor()); let f = |t: f32| t * t * (3. - 2. * t); let (u, v) = (f(x - i), f(y - j));
    let g = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(n), (j as i32 + b).rem_euclid(n), s);
    (g(0, 0) * (1. - u) + g(1, 0) * u) * (1. - v) + (g(0, 1) * (1. - u) + g(1, 1) * u) * v
}
fn cloud(x: f32, y: f32, n: i32, s: u32) -> f32 { (0..4).map(|k| soft(x, y, n << k, s + k as u32) / (2 << k) as f32).sum::<f32>() / 0.9375 }
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { let t = t.clamp(0., 1.); std::array::from_fn(|k| a[k] * (1. - t) + b[k] * t) }
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32] }
fn hue(h: f32) -> [f32; 3] { std::array::from_fn(|k| ((h * 6. + [0., 4., 2.][k]).rem_euclid(6.) - 3.).abs().sub_one().clamp(0., 1.) * 255.) }
trait SubOne { fn sub_one(self) -> f32; }
impl SubOne for f32 { fn sub_one(self) -> f32 { self - 1. } }

/// One of [`KINDS`]. Each seed gives a slightly different one.
pub fn picture(kind: &str, seed: u32) -> Option<Image> {
    let n = 256u32;
    KINDS.contains(&kind).then(|| {
        let mut rgba = Vec::with_capacity((n * n * 4) as usize);
        for py in 0..n { for px in 0..n {
            let (x, y) = ((px as f32 + 0.5) / n as f32, (py as f32 + 0.5) / n as f32);
            let grain = hash(px as i32, py as i32, seed);
            let big = cloud(x, y, 4, seed + 9);
            let mut a = 255.;
            let c = match kind {
                "asphalt" => mix(mix(hex(0x55585e), hex(0x6d7077), big), hex(0x8b8d92), if grain > 0.93 { 0.5 } else { grain * 0.12 }),
                "concrete" => { let line = (x * 2.).fract().min((y * 2.).fract()) < 0.012; let c = mix(hex(0xa9a69d), hex(0xc4c1b7), big + grain * 0.1); if line { mix(c, hex(0x7c7a73), 0.8) } else { c } }
                "dirt" => mix(mix(hex(0x8a6238), hex(0xb08752), big), hex(0x6c4a28), if cloud(x, y, 16, seed) > 0.66 { 0.55 } else { grain * 0.15 }),
                "sand" => { let w = ((y * 14. + cloud(x, y, 4, seed) * 3.) * std::f32::consts::TAU).sin() * 0.5 + 0.5; mix(hex(0xe0c184), hex(0xf0d9a4), w * 0.5 + big * 0.4 + grain * 0.1) }
                "grass" => { let b = soft(x, y, 64, seed); let t = cloud(x * 1., y, 8, seed + 3); mix(mix(hex(0x4f9a36), hex(0x79c247), t), hex(0x3a7a2b), if b > 0.7 { (b - 0.7) * 2.2 } else { 0. }) }
                "snow" => mix(hex(0xe3edf8), hex(0xffffff), big * 0.8 + if grain > 0.985 { 0.6 } else { 0. }),
                "ice" => { let v = (cloud(x, y, 4, seed) - 0.5).abs(); mix(hex(0xf4fcff), hex(0x9fd6ee), (v * 7.).min(1.) * 0.8 + big * 0.2) }
                "rock" => { let r = 1. - (cloud(x, y, 4, seed) - 0.5).abs() * 2.; mix(mix(hex(0x6e6459), hex(0xa89a88), big), hex(0x4a423a), (r - 0.86).max(0.) * 5.) }
                "lava" => { let r = (cloud(x, y, 5, seed) - 0.5).abs(); mix(hex(0xffe26a), mix(hex(0xf2541b), hex(0x4a130a), (r * 5. - 0.6).max(0.)), (r * 14.).min(1.)) }
                "water" => { let r = (cloud(x, y, 6, seed) - 0.5).abs(); mix(hex(0xc8f3ff), mix(hex(0x3aa6e0), hex(0x2280c4), big), (r * 16.).min(1.)) }
                "wood" => { let p = (y * 4.).floor(); let g = soft(x * 0.5 + p * 0.37, y, 32, seed + p as u32); let c = mix(hex(0xa8743f), hex(0xc99659), g * 0.7 + hash(p as i32, 3, seed) * 0.3); if (y * 4.).fract() < 0.05 { mix(c, hex(0x4d3118), 0.8) } else { c } }
                "brick" => { let r = (y * 8.).floor(); let u = (x * 4. + if r as i32 % 2 == 0 { 0. } else { 0.5 }).rem_euclid(4.); if (y * 8.).fract() < 0.1 || u.fract() < 0.05 { mix(hex(0xc9c0b2), hex(0xb0a797), grain) } else { mix(hex(0xa94f38), hex(0xc96b4c), hash(u.floor() as i32, r as i32, seed) * 0.8 + grain * 0.2) } }
                "metal" => { let (u, v) = ((x * 4.).fract() - 0.5, (y * 4.).fract() - 0.5); let c = mix(hex(0x8d98a5), hex(0xb4bfca), soft(x, y, 3, seed) * 0.6 + grain * 0.1); if u.abs().max(v.abs()) > 0.47 { mix(c, hex(0x4d5661), 0.8) } else if (u.abs() - 0.4).hypot(v.abs() - 0.4) < 0.035 { hex(0xdfe6ee) } else { c } }
                "kerb" => mix(if y < 0.5 { hex(0xd8332d) } else { hex(0xf4f1ea) }, hex(0x808080), grain * 0.12),
                "checker" => if ((x * 8.) as i32 + (y * 8.) as i32) % 2 == 0 { hex(0xf5f5f2) } else { hex(0x1d1e22) },
                "boost" => { let v = (y * 2. + (x - 0.5).abs() * 1.4).rem_euclid(1.); if v < 0.5 { mix(hex(0xfff36b), hex(0xff9a1f), v * 2.) } else { mix(hex(0xe8431c), hex(0xff7a1a), (v - 0.5) * 2.) } }
                "rainbow" => { let c = mix(hue((x + y * 0.) % 1.), [255.; 3], 0.35); let e = ((x * 8.).fract() - 0.5).abs().max(((y * 8.).fract() - 0.5).abs()); if e > 0.46 { [255.; 3] } else { c } }
                "leaves" => { let b = cloud(x, y, 12, seed); mix(hex(0x2f6f2b), hex(0x6fb544), b * 1.2 - 0.1) }
                "bark" => { let g = soft(x, y * 0.25, 24, seed); mix(hex(0x5a3d22), hex(0x916a40), g) }
                "windows" => { let (u, v) = ((x * 4.).fract(), (y * 4.).fract()); let on = hash((x * 4.) as i32, (y * 4.) as i32, seed); if u > 0.2 && u < 0.8 && v > 0.2 && v < 0.75 { if on > 0.45 { mix(hex(0xffe9a0), hex(0xffc95e), v) } else { hex(0x2b3a55) } } else { mix(hex(0x6f7788), hex(0x858da0), big) } }
                "banner" => if !(0.18..=0.82).contains(&y) { hex(0x2456c8) } else if ((x * 16.) as i32 + (y * 8.) as i32) % 2 == 0 { hex(0xf5f5f2) } else { hex(0x1d1e22) },
                _ => { let (i, j) = ((x * 4.) as i32, (y * 4.) as i32); let e = ((x * 4.).fract() - 0.5).abs().max(((y * 4.).fract() - 0.5).abs()); let c = if (i + j) % 2 == 0 { hex(0xe8ddc4) } else { hex(0xc77f4d) }; if e > 0.475 { mix(c, hex(0x6b5a44), 0.7) } else { mix(c, [255.; 3], big * 0.15) } }
            };
            if kind == "water" { a = 215.; }
            rgba.extend(c.map(|v| v.clamp(0., 255.) as u8)); rgba.push(a as u8);
        } }
        Image { w: n, h: n, rgba }
    })
}
