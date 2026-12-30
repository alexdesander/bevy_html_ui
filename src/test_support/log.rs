//! What the code under test logs.

use std::{
    fmt::Debug,
    sync::{Arc, Mutex},
};
use tracing::{Dispatch, Event, Level, Metadata, Subscriber, field::Field, subscriber};
use tracing_subscriber::{
    layer::{Context, Layer, SubscriberExt},
    registry,
};

/// Collects the messages that pass a filter.
#[derive(Clone)]
pub(crate) struct Log {
    passes: fn(&Metadata) -> bool,
    messages: Arc<Mutex<Vec<String>>>,
}

impl Log {
    /// An empty log of the messages that `passes` accepts.
    pub(crate) fn new(passes: fn(&Metadata) -> bool) -> Log {
        Log {
            passes,
            messages: Default::default(),
        }
    }

    /// Collects what this thread logs during `run`.
    pub(crate) fn collect(&self, run: impl FnOnce()) {
        // `tracing` asks once whether a place in the code is logged. With a single
        // subscriber it asks the one of the thread that comes there first, which may
        // be another test without any. A second subscriber makes it ask all.
        let _second = Dispatch::new(registry());
        subscriber::with_default(registry().with(self.clone()), run);
    }

    /// Collects what every thread logs from now on, except in [`collect`](Self::collect).
    /// Only one log of the process can do this.
    #[cfg(feature = "fluent")]
    pub(crate) fn collect_everywhere(&self) {
        subscriber::set_global_default(registry().with(self.clone())).unwrap();
    }

    /// The messages so far.
    pub(crate) fn messages(&self) -> Vec<String> {
        self.messages.lock().unwrap().clone()
    }

    /// How many messages there are so far.
    pub(crate) fn len(&self) -> usize {
        self.messages.lock().unwrap().len()
    }
}

impl<S: Subscriber> Layer<S> for Log {
    fn enabled(&self, metadata: &Metadata, _: Context<S>) -> bool {
        (self.passes)(metadata)
    }

    fn on_event(&self, event: &Event, _: Context<S>) {
        let mut message = String::new();
        event.record(&mut |field: &Field, value: &dyn Debug| {
            if field.name() == "message" {
                message = format!("{value:?}");
            }
        });
        self.messages.lock().unwrap().push(message);
    }
}

/// How many warnings of this crate `run` logs.
pub(crate) fn warnings(run: impl FnOnce()) -> usize {
    let log = Log::new(|metadata| {
        *metadata.level() == Level::WARN && metadata.target().starts_with("bevy_html_ui")
    });
    log.collect(run);
    log.len()
}
