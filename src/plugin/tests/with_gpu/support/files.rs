use crate::plugin::tests::support::Folder;
use std::path::PathBuf;

/// What most stylesheets start with: no body margin, and Ahem at 10px, whose
/// glyphs are squares of 10 px.
pub(crate) const BASE: &str = "@font-face { font-family: Ahem; src: url(ahem.ttf) } \
                               body { margin: 0; font: 10px Ahem }";

/// An HTML file that links `page.css`. Its line 2 holds everything from `<html>`
/// to the first line of `body`.
pub(crate) fn page(body: &str) -> String {
    page_with(&["page.css"], body)
}

/// As [`page`], with links to other stylesheets.
pub(crate) fn page_with(sheets: &[&str], body: &str) -> String {
    let links: String = sheets
        .iter()
        .map(|sheet| format!("<link rel=\"stylesheet\" href=\"{sheet}\">"))
        .collect();
    format!("<!DOCTYPE html>\n<html><head>{links}</head><body>{body}</body></html>")
}

/// A PNG file of `width` by `height` pixels of one color.
pub(crate) fn png_file(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut file, width, height);
    encoder.set_color(::png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    let texels = color.repeat((width * height) as usize);
    writer.write_image_data(&texels).unwrap();
    writer.finish().unwrap();
    file
}

/// A file that does not finish loading before [`release`](Self::release): a named
/// pipe that nothing writes to. Only Unix has them in folders.
#[cfg(unix)]
pub(crate) struct Held(PathBuf);

#[cfg(unix)]
impl Held {
    /// Creates the pipe as `file` in `folder`.
    pub(crate) fn new(folder: &Folder, file: &str) -> Held {
        use std::os::unix::ffi::OsStrExt;

        let path = folder.0.join(file);
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: a string that ends with 0, which lives as long as the call.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        Held(path)
    }

    /// Ends the load. It fails, because Bevy cannot seek in a pipe.
    pub(crate) fn release(&self) {
        self.open().unwrap();
    }

    /// Opens the pipe for reading and writing, which never waits for another end.
    fn open(&self) -> std::io::Result<std::fs::File> {
        let mut options = std::fs::File::options();
        options.read(true).write(true).open(&self.0)
    }
}

#[cfg(unix)]
impl Drop for Held {
    /// Ends the load too: an app does not end while a load waits.
    fn drop(&mut self) {
        let _ = self.open();
    }
}
