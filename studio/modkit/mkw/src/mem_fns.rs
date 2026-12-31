//! The four functions the compiler expects from a C library. Volatile, so it can't turn them into calls to themselves.
#[unsafe(no_mangle)]
unsafe extern "C" fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { let mut i = 0; while i < n { unsafe { d.add(i).write_volatile(s.add(i).read_volatile()) }; i += 1; } d }
#[unsafe(no_mangle)]
unsafe extern "C" fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
    if (d as usize) <= s as usize { return unsafe { memcpy(d, s, n) }; }
    let mut i = n; while i > 0 { i -= 1; unsafe { d.add(i).write_volatile(s.add(i).read_volatile()) }; } d
}
#[unsafe(no_mangle)]
unsafe extern "C" fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8 { let mut i = 0; while i < n { unsafe { d.add(i).write_volatile(v as u8) }; i += 1; } d }
#[unsafe(no_mangle)]
unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0; while i < n { let (x, y) = unsafe { (a.add(i).read_volatile(), b.add(i).read_volatile()) }; if x != y { return x as i32 - y as i32; } i += 1; } 0
}
#[unsafe(no_mangle)]
unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 { unsafe { memcmp(a, b, n) } }
// the prebuilt `alloc` was compiled for unwinding and names this; with panics that don't unwind it is never reached
#[unsafe(no_mangle)]
extern "C" fn _Unwind_Resume() -> ! { loop {} }
