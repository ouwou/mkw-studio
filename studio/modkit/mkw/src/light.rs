//! The colour of fog and light. Say it every frame for as long as it should differ.
use crate::{draw::Color, held::{Held, hook_once}, mem, places, raw::Regs};

static mut FOG: Held<(Color, f32, f32)> = Held::new();
static mut TINT: Held<Color> = Held::new();
static mut FOG_HOOKED: bool = false;
static mut LIGHT_HOOKED: bool = false;
static mut FOG_COLOR: u32 = 0;
// the graphics library only reads it during the call, so one is enough
static mut LIGHT: [u32; 16] = [0; 16];

extern "C" fn before_fog(r: *mut Regs, _: u32) {
    let Some((color, start, end)) = (unsafe { FOG.get() }) else { return };
    let r = unsafe { &mut *r };
    // only the scene's own fog, which its graphics library sets. The passes for glow and blur say there's none as well and must
    // stay without, and the blur even finds out what is far away with a fog of its own.
    if r.f[4] < 1000. || r.lr >= 0x800A_0000 { return; }
    r.r[3] = 2;
    r.f[1] = start as f64;
    r.f[2] = end as f64;
    unsafe { FOG_COLOR = color.0; r.r[4] = &raw const FOG_COLOR as u32; }
}
fn times(a: u32, b: u32) -> u32 { (0..4).fold(0, |out, i| out | (((a >> (8 * i)) & 0xFF) * ((b >> (8 * i)) & 0xFF) / 255) << (8 * i)) }
extern "C" fn before_light(r: *mut Regs, _: u32) {
    let Some(tint) = (unsafe { TINT.get() }) else { return };
    let r = unsafe { &mut *r };
    let from = r.r[3];
    if !mem::valid(from, 64) { return; }
    unsafe {
        for i in 0..16 { LIGHT[i] = mem::read(from + 4 * i as u32).unwrap_or(0); }
        LIGHT[3] = times(LIGHT[3], tint.0 | 0xFF);
        r.r[3] = &raw const LIGHT as u32;
    }
}
/// For this frame: fog of this colour, starting `start` away from the camera and complete at `end`.
pub fn fog(color: Color, start: f32, end: f32) {
    if !(start.is_finite() && end > start) { return; }
    unsafe { FOG.set((color, start, end)); hook_once(&mut FOG_HOOKED, places::set_fog(), before_fog); }
}
/// For this frame: colours every light of the scene. White changes nothing, orange gives an evening.
pub fn tint(color: Color) { unsafe { TINT.set(color); hook_once(&mut LIGHT_HOOKED, places::load_light(), before_light); } }
