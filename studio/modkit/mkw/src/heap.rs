//! The mods' memory for `Box`, `Vec` and `String`. It starts empty whenever the code is swapped.
use core::alloc::{GlobalAlloc, Layout};

#[repr(C)]
struct Block { size: usize, next: *mut Block }
static mut FREE: *mut Block = core::ptr::null_mut();
const UNIT: usize = 16;

pub unsafe fn init(at: *mut u8, len: usize) {
    unsafe {
        let b = at as *mut Block;
        b.write(Block { size: len & !(UNIT - 1), next: core::ptr::null_mut() });
        FREE = b;
    }
}
pub struct Heap;
// only the game's main thread runs mods
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.align() > UNIT {
            // a larger piece, with where it begins written just before the part that's given out
            let whole = unsafe { self.alloc(Layout::from_size_align_unchecked(l.size() + l.align() + UNIT, UNIT)) };
            if whole.is_null() { return whole; }
            let at = (whole as usize + UNIT + l.align() - 1) & !(l.align() - 1);
            unsafe { ((at - 4) as *mut *mut u8).write(whole) };
            return at as *mut u8;
        }
        let want = (l.size().max(1) + UNIT - 1) & !(UNIT - 1);
        unsafe {
            let mut link = &raw mut FREE;
            while !(*link).is_null() {
                let b = *link;
                if (*b).size >= want {
                    if (*b).size - want >= UNIT {
                        let rest = (b as *mut u8).add(want) as *mut Block;
                        rest.write(Block { size: (*b).size - want, next: (*b).next });
                        *link = rest;
                    } else { *link = (*b).next; }
                    return b as *mut u8;
                }
                link = &raw mut (*b).next;
            }
        }
        core::ptr::null_mut()
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if l.align() > UNIT { return unsafe { self.dealloc((p.sub(4) as *mut *mut u8).read(), Layout::from_size_align_unchecked(l.size() + l.align() + UNIT, UNIT)) }; }
        let size = (l.size().max(1) + UNIT - 1) & !(UNIT - 1);
        unsafe {
            let mut link = &raw mut FREE;
            let mut before: *mut Block = core::ptr::null_mut();
            while !(*link).is_null() && (*link as usize) < p as usize { before = *link; link = &raw mut (**link).next; }
            let b = p as *mut Block;
            b.write(Block { size, next: *link });
            *link = b;
            let next = (*b).next;
            if !next.is_null() && p as usize + size == next as usize { (*b).size += (*next).size; (*b).next = (*next).next; }
            if !before.is_null() && before as usize + (*before).size == p as usize { (*before).size += (*b).size; (*before).next = (*b).next; }
        }
    }
}
