//! The numbers that tell one state of something from another.

use std::sync::atomic::{AtomicU64, Ordering};

/// A number above 0 that no earlier call returned.
///
/// Versions, revisions, generations and serials all come from here. The
/// counter is process-wide, so independent copies never share a revision.
pub(crate) fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
