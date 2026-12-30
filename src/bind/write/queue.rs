//! The writes that wait for the game to take them, and the reports of those
//! that failed.

use std::collections::HashMap;

use super::{Write, WriteError, WriteErrorKind};
use crate::{
    Document, Location, NodeId,
    bind::{Formatters, Sources},
};

/// The writes waiting to be taken, and the failures reported.
#[derive(Default)]
pub(in crate::bind) struct Writes {
    queue: Vec<Write>,
    /// The kinds of failures each binding reported since it last wrote. The
    /// key is the place of the binding and its control, as the copies of a
    /// loop share the place.
    pub(in crate::bind) failing: HashMap<(Location, NodeId), Vec<WriteErrorKind>>,
    /// The size of `failing` at which the failures of removed controls are
    /// dropped. Loops can make and remove controls without end.
    prune_at: usize,
}

impl Writes {
    /// Queues `write`. It replaces a waiting write of the same control: the
    /// data sees the last value of a frame.
    fn push(&mut self, write: Write) {
        match self
            .queue
            .iter_mut()
            .find(|queued| queued.node == write.node)
        {
            Some(queued) => *queued = write,
            None => self.queue.push(write),
        }
    }

    /// Notes a failure of the binding at `location` on the control `node`,
    /// and returns whether to report it: once per kind until the binding
    /// writes again.
    fn note_failure(&mut self, location: Location, node: NodeId, error: &WriteError) -> bool {
        if error.kind == WriteErrorKind::Unfinished {
            return false;
        }
        let kinds = self.failing.entry((location, node)).or_default();
        let new = !kinds.contains(&error.kind);
        if new {
            kinds.push(error.kind);
        }
        new
    }
}

impl Document {
    /// The writes of two-way bound controls queued since the last call, in
    /// the order of their first `input` event: one per control, with its
    /// last value. Apply each with [`Write::apply`] to the data of its
    /// [`Write::source`] and hand the result to
    /// [`report_write`](Self::report_write).
    pub fn take_writes(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.bindings_mut().writes.queue)
    }

    /// Reports the result of applying `write`: a failure once per binding
    /// and kind, again after it wrote in between, in the diagnostics of the
    /// next [`update_bindings`](Self::update_bindings). Text of a text
    /// field that is no number yet is not reported.
    pub fn report_write(&mut self, write: &Write, result: Result<(), WriteError>) {
        self.prune_failing_writes();
        let writes = &mut self.bindings_mut().writes;
        let Err(error) = result else {
            writes.failing.remove(&(write.location, write.node));
            return;
        };
        if writes.note_failure(write.location, write.node, &error) {
            let message = format!(
                "the two-way binding cannot write `{}`: {}",
                write.path_text(),
                error.message
            );
            self.interaction_mut().report(write.location, &message);
        }
    }

    /// Queues the write of the control `target` at its `input` event, if it
    /// is two-way bound. The indices in its path are read from `sources`.
    /// Returns the failure to report, if one is new.
    pub(crate) fn queue_write(
        &mut self,
        target: NodeId,
        sources: &dyn Sources,
        formatters: &Formatters,
    ) -> Option<(Location, String)> {
        self.prune_failing_writes();
        let found = self
            .bindings()
            .write_of(self.dom(), target, sources, formatters)?;
        let writes = &mut self.bindings_mut().writes;
        match found {
            Ok(write) => {
                writes.push(write);
                None
            }
            Err(failure) => writes
                .note_failure(failure.location, target, &failure.error)
                .then(|| {
                    let message = failure.error.message;
                    (
                        failure.location,
                        format!("the two-way binding cannot write: {message}"),
                    )
                }),
        }
    }

    /// Drops the failures of removed controls once `failing` has doubled
    /// since the last time.
    fn prune_failing_writes(&mut self) {
        let writes = &mut self.bindings_mut().writes;
        if writes.failing.len() < writes.prune_at {
            return;
        }
        let mut failing = std::mem::take(&mut writes.failing);
        failing.retain(|&(_, node), _| self.dom().contains(node));
        let writes = &mut self.bindings_mut().writes;
        writes.prune_at = (2 * failing.len()).max(64);
        writes.failing = failing;
    }
}
