//! The step budget of one styling pass.

use crate::limits::MAX_STYLE_STEPS;

/// The steps that a styling pass may still take. [`MAX_STYLE_STEPS`] says
/// what counts as a step.
pub(in crate::style) struct Budget {
    pub(super) remaining: usize,
    exhausted: bool,
}

impl Budget {
    pub(super) fn new() -> Budget {
        Budget {
            remaining: MAX_STYLE_STEPS,
            exhausted: false,
        }
    }

    /// Spends `steps` and returns whether that many were left. If not, the
    /// budget is exhausted for good.
    pub(in crate::style) fn spend(&mut self, steps: usize) -> bool {
        match self.remaining.checked_sub(steps) {
            Some(remaining) if !self.exhausted => {
                self.remaining = remaining;
                true
            }
            _ => {
                self.remaining = 0;
                self.exhausted = true;
                false
            }
        }
    }

    pub(in crate::style) fn exhausted(&self) -> bool {
        self.exhausted
    }
}
