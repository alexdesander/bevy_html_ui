//! The [`Clipboard`] that text fields copy to and paste from.

/// The clipboard that a document copies to and pastes from.
///
/// A document does no I/O of its own, so its owner passes one to each
/// [`Document::handle`](crate::Document::handle).
pub trait Clipboard {
    /// The text on the clipboard, if any.
    fn read_text(&mut self) -> Option<String>;
    /// Puts `text` on the clipboard.
    fn write_text(&mut self, text: &str);
}

/// A clipboard in memory, for tests and where there is no system clipboard.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct MemoryClipboard {
    /// The text on it.
    pub text: Option<String>,
}

impl Clipboard for MemoryClipboard {
    fn read_text(&mut self) -> Option<String> {
        self.text.clone()
    }

    fn write_text(&mut self, text: &str) {
        self.text = Some(text.to_owned());
    }
}
