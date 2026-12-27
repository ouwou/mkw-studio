//! Fog (.bfg), glow (.bblm) and lights (.blight) of a track, as tables of settings over the files' own bytes.
use crate::kmp::{Field, Kind::*, a, f, get_f32, get_u16};

pub const FOG: &str = "posteffect/posteffect.bfg";
pub const GLOW: &str = "posteffect/posteffect.bblm";
pub const LIGHT: &str = "posteffect/posteffect.blight";
pub const FOG_SIZE: usize = 28;
pub const LIGHT_AT: usize = 0x28;
pub const LIGHT_SIZE: usize = 0x50;

pub static FOG_FIELDS: [Field; 7] = [
    f(3, Pick(&[(0, "No fog"), (2, "Evenly"), (4, "Quickly, then slowly"), (5, "Slowly, quickly, slowly"), (6, "Slowly, then quickly"), (7, "Very late")]), "It thickens", "How the fog grows between its start and its end."),
    f(4, F32, "Starts at", "Distance from the camera where the fog begins. Nothing nearer is changed."),
    f(8, F32, "Full at", "Distance where everything has the fog's colour. Most of the game's courses use 500,000, which leaves only a light haze."),
    f(12, Rgb, "Colour", "Best close to the colour at the bottom of the sky."),
    f(20, F32, "Change speed", "How fast the picture changes to this fog when the camera enters its area. 0.05 is usual, 1 is at once."),
    a(16, U16, "In use", "1 for a fog that is used, 0 for a spare one."),
    a(15, U8, "Colour's alpha", "Normally 255."),
];
pub static GLOW_FIELDS: [Field; 14] = [
    f(0x10, F32, "Glows from", "Places brighter than this glow. 0 makes everything glow, 1 nothing. The game's courses use 0.1 to 0.6."),
    f(0x18, Rgb, "Colour of the glow", "Tints the light that spills over."),
    f(0x24, F32, "Close glow", "Strength of the narrow glow around bright places. Usually 0.2 to 0.5."),
    f(0x20, F32, "Close glow, width", "How far it reaches. Usually 1 to 3."),
    f(0x44, F32, "Wide glow", "Strength of the second, wider glow. Usually 0.05 to 0.2."),
    f(0x40, F32, "Wide glow, width", "How far it reaches. Usually 2 to 4."),
    f(0x64, F32, "Widest glow", "Strength of the third glow. Usually 0.02 to 0.1."),
    f(0x60, F32, "Widest glow, width", "How far it reaches. Usually 4 to 8."),
    a(0x14, Rgb, "Colours that count", "White lets every colour glow."),
    a(0x9C, F32, "Blur brightness", "Not confirmed; belongs to the blur of far things. Usually 0.5."),
    a(0xA0, F32, "Blur brightness 2", "Not confirmed. Usually 0.1 to 0.2."),
    a(0x80, U8, "How it's added", "Normally 1."),
    a(0x81, U8, "Passes", "Normally 2."),
    a(0x1C, U16, "Switches", "Which of the three glows are on, among others. Normally 11."),
];
pub static LIGHT_FIELDS: [Field; 12] = [
    f(0x13, Pick(&[(0, "Point light"), (1, "Direction, like the sun"), (2, "Spotlight")]), "Kind", "A direction lights everything the same way. The other two shine from a place."),
    f(0x34, Rgb, "Colour", "Colour of the light."),
    f(0x30, F32, "Strength", "1 is normal."),
    f(0x18, Vec3, "Comes from", "Where the light stands. For a direction only the way to \"Shines at\" matters."),
    f(0x24, Vec3, "Shines at", "The point it shines at."),
    f(0x3C, F32, "Cone", "Opening of a spotlight in degrees."),
    a(0x38, Rgb, "Shine colour", "Colour of its highlights. Black in all of the game's courses."),
    a(0x40, F32, "Fade distance", "For point lights and spotlights: the distance at which the next value holds."),
    a(0x44, F32, "Brightness there", "How much light is left at that distance."),
    a(0x14, U16, "Surrounding light", "Number of the surrounding light that goes with it."),
    a(0x16, U16, "Switches", "Normally 1601."),
    a(0x10, U16, "Shapes", "How the light fades. Normally 0."),
];
pub static AMBIENT: Field = f(0, Rgb, "Surrounding light", "Light that reaches every side, also those the light above doesn't hit.");

/// A fog that only hazes the far distance, with three spare ones behind it.
pub fn new_fog(colour: [u8; 3]) -> Vec<u8> {
    let mut o = vec![];
    for i in 0..4u16 {
        o.extend(2u32.to_be_bytes()); o.extend(20000f32.to_be_bytes()); o.extend(300000f32.to_be_bytes()); o.extend(colour); o.push(255);
        o.extend(u16::from(i == 0).to_be_bytes()); o.extend([0; 2]); o.extend(0.05f32.to_be_bytes()); o.extend(2u32.to_be_bytes());
    }
    o
}
pub fn lights(b: &[u8]) -> usize { if b.starts_with(b"LGHT") { (get_u16(b, 0x10) as usize).min((b.len().saturating_sub(LIGHT_AT)) / LIGHT_SIZE) } else { 0 } }
/// Where the surrounding light of a light is.
pub fn ambient_at(b: &[u8], light: usize) -> usize { LIGHT_AT + lights(b) * LIGHT_SIZE + get_u16(b, LIGHT_AT + light * LIGHT_SIZE + 0x14) as usize * 8 }
/// How much fog there is at this distance, 0 to 1.
pub fn thickness(row: &[u8], z: f32) -> f32 {
    let (s, e) = (get_f32(row, 4), get_f32(row, 8));
    let t = ((z - s) / (e - s).max(1.)).clamp(0., 1.);
    match row.get(3) { Some(0) | None => 0., Some(4) => 1. - 2f32.powf(-8. * t), Some(5) => 1. - 2f32.powf(-8. * t * t), Some(6) => 2f32.powf(-8. * (1. - t)), Some(7) => 2f32.powf(-8. * (1. - t).powi(2)), _ => t }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fog_grows() {
        let b = new_fog([1, 2, 3]);
        assert_eq!(b.len(), 4 * FOG_SIZE);
        assert_eq!((thickness(&b, 0.), thickness(&b, 160000.), thickness(&b, 9e9)), (0., 0.5, 1.));
        assert_eq!((get_u16(&b, 16), get_u16(&b, 16 + FOG_SIZE)), (1, 0));
    }
}
