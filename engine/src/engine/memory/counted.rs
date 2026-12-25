use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

#[derive(Clone, Copy, Debug)]
pub struct Made {
    pub count: usize,
    pub bytes: usize,
}

struct Counted;

#[global_allocator]
static COUNTED: Counted = Counted;

thread_local! {
    static MADE: Cell<Made> = const { Cell::new(Made { count: 0, bytes: 0 }) };
}

fn count(bytes: usize) {
    let _ = MADE.try_with(|made| {
        let before = made.get();
        made.set(Made {
            count: before.count + 1,
            bytes: before.bytes + bytes,
        });
    });
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size);
        unsafe { System.realloc(block, layout, size) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        unsafe { System.dealloc(block, layout) }
    }
}

pub fn allocations<T>(work: impl FnOnce() -> T) -> (T, Made) {
    let before = MADE.get();
    let answer = work();
    let after = MADE.get();
    (
        answer,
        Made {
            count: after.count - before.count,
            bytes: after.bytes - before.bytes,
        },
    )
}
