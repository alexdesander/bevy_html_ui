//! An allocator that counts, for tests of what an idle frame costs.

use bevy::app::App;
use bevy_ecs::system::IntoSystem;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

/// Passes every call on to the system allocator, and counts the allocations of
/// each thread.
struct CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

/// How many allocations this thread made so far.
fn allocations() -> u64 {
    ALLOCATIONS.with(Cell::get)
}

/// How many allocations each of five runs of `system` makes.
///
/// The first runs may allocate, because they set the system up.
pub(crate) fn allocations_of_five_runs<M>(
    app: &mut App,
    system: impl IntoSystem<(), (), M> + 'static,
) -> [u64; 5] {
    let system = app.world_mut().register_system(system);
    let mut allocated = [0; 5];
    for count in &mut allocated {
        let before = allocations();
        app.world_mut().run_system(system).unwrap();
        *count = allocations() - before;
    }
    allocated
}

fn count_allocation() {
    // The counter is gone while its thread is torn down. Nothing is measured then.
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
