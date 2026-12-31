//! Settings that last one frame: a mod says them again every frame, so they're gone when the mod is.
static mut FRAME: u32 = 0;
/// Called once a frame before the mods.
pub fn tick() { unsafe { FRAME = FRAME.wrapping_add(1) } }
#[derive(Clone, Copy)]
pub struct Held<T: Copy>(u32, Option<T>);
impl<T: Copy> Held<T> {
    pub const fn new() -> Self { Held(0, None) }
    pub fn set(&mut self, v: T) { *self = Held(unsafe { FRAME }, Some(v)); }
    pub fn get(&self) -> Option<T> { if unsafe { FRAME }.wrapping_sub(self.0) <= 1 { self.1 } else { None } }
}
/// Puts one of the library's own hooks into the game, once.
pub fn hook_once(done: &mut bool, at: u32, f: crate::abi::HookFn) {
    // as the library, so that it stays when the mod that asked first fails
    if !*done { crate::host::guarded(crate::host::LIBRARY, || *done = crate::host::hook(at, f, 0)); }
}
