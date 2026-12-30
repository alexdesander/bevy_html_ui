use std::path::PathBuf;

/// A temporary asset folder that holds `ahem.ttf`. Dropping it deletes it.
///
/// Tests run at the same time, so no two may use one name.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    /// Creates an empty folder and puts the font into it.
    pub(crate) fn new(name: &str) -> Folder {
        let path = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("bevy-html-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let folder = Folder(path);
        folder.write("ahem.ttf", font_test_data::AHEM);
        folder
    }

    /// Writes the file at the path `file` in the folder.
    pub(crate) fn write(&self, file: &str, contents: impl AsRef<[u8]>) {
        std::fs::write(self.0.join(file), contents).unwrap();
    }

    /// Deletes a file.
    pub(crate) fn remove(&self, file: &str) {
        std::fs::remove_file(self.0.join(file)).unwrap();
    }

    /// Creates a folder in the folder, with its parents.
    pub(crate) fn create_dir(&self, dir: &str) {
        std::fs::create_dir_all(self.0.join(dir)).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
