//! Running parts of an update on Bevy's compute threads.

use crate::Parallel;
use bevy::tasks::TaskPool;

/// At most this many workers take part, however many threads the pool has.
const MAX_WORKERS: usize = 16;

/// Lets a [`Document`](crate::Document) use a task pool of Bevy.
pub(crate) struct Pool<'a>(pub(crate) &'a TaskPool);

impl Parallel for Pool<'_> {
    fn workers(&self) -> usize {
        self.0.thread_num().min(MAX_WORKERS)
    }

    fn for_each(&self, count: usize, work: &(dyn Fn(usize, usize) + Sync)) {
        let workers = self.workers().min(count);
        self.0.scope(|scope| {
            for worker in 0..workers {
                scope.spawn(async move {
                    for item in (worker..count).step_by(workers) {
                        work(item, worker)
                    }
                });
            }
        });
    }
}
