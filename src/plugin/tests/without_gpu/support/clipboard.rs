use crate::Clipboard;
use std::sync::{Arc, Mutex};

/// A clipboard whose text the test can read and set through another handle.
#[derive(Clone, Default)]
pub(crate) struct SharedClipboard(pub(crate) Arc<Mutex<Option<String>>>);

impl Clipboard for SharedClipboard {
    fn read_text(&mut self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }

    fn write_text(&mut self, text: &str) {
        *self.0.lock().unwrap() = Some(text.to_owned());
    }
}
