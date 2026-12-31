//! Reading and writing the game's memory, with addresses that are checked first. [`raw`](crate::raw) has the game's functions and hooks.

/// Whether `len` bytes at `at` are ordinary memory of the console.
pub fn valid(at: u32, len: u32) -> bool {
    let end = at.wrapping_add(len);
    end >= at && ((at >= 0x8000_0000 && end <= 0x8180_0000) || (at >= 0x9000_0000 && end <= 0x9400_0000))
}
/// A number at `at`, or nothing if that isn't a sensible address for it.
pub fn read<T: Plain>(at: u32) -> Option<T> {
    let size = size_of::<T>() as u32;
    if !valid(at, size) || at & (align_of::<T>() as u32 - 1) != 0 { return None; }
    Some(unsafe { (at as *const T).read_volatile() })
}
/// Puts a number at `at`. False if the address isn't sensible.
///
/// # Safety
/// Writing into the game can break it in any way there is.
pub unsafe fn write<T: Plain>(at: u32, v: T) -> bool {
    let size = size_of::<T>() as u32;
    if !valid(at, size) || at & (align_of::<T>() as u32 - 1) != 0 { return false; }
    unsafe { (at as *mut T).write_volatile(v) };
    true
}
/// The word at `at` if it is a pointer to memory, so chains of pointers can be followed with `?`.
pub fn pointer(at: u32) -> Option<u32> { read::<u32>(at).filter(|p| valid(*p, 4) && p & 3 == 0) }
/// Follows a chain of pointers: reads at `at`, adds the next offset, and so on.
pub fn chain(at: u32, offsets: &[u32]) -> Option<u32> {
    let mut p = pointer(at)?;
    for o in offsets { p = pointer(p.wrapping_add(*o))?; }
    Some(p)
}
/// Types that any bytes make a value of.
pub trait Plain: Copy {}
macro_rules! plain { ($($t:ty)*) => { $(impl Plain for $t {})* } }
plain!(u8 u16 u32 u64 i8 i16 i32 i64 f32 f64);

pub(crate) fn vec3(at: u32) -> crate::Vec3 { crate::Vec3::new(read(at).unwrap_or(0.), read(at + 4).unwrap_or(0.), read(at + 8).unwrap_or(0.)) }
/// Only for places of the game that hold a position, a direction or a size; a value that isn't a number would spread through its physics.
pub(crate) fn set_vec3(at: u32, v: crate::Vec3) { if v.is_finite() { unsafe { write(at, v.x); write(at + 4, v.y); write(at + 8, v.z); } } }
