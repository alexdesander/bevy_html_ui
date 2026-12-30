//! Marks for the benchmarks, which time the phases of an update.

use std::{cell::RefCell, time::Instant};

thread_local! {
    /// When each phase of an update ended. `None` while no test measures it.
    pub(crate) static PHASES: RefCell<Option<Vec<(&'static str, Instant)>>> =
        const { RefCell::new(None) };
}

/// Notes that the phase `name` of an update ended.
pub(crate) fn phase(name: &'static str) {
    PHASES.with_borrow_mut(|phases| {
        if let Some(phases) = phases {
            phases.push((name, Instant::now()));
        }
    });
}
