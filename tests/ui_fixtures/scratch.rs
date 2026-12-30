//! A temporary directory for the tests of the checks on files.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// A directory of one test, removed when it is dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// Creates the directory. `name` must differ between tests, which run at
    /// the same time.
    pub fn new(name: &str) -> Scratch {
        let name = format!("ui-fixtures-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Scratch(path)
    }

    pub fn root(&self) -> &Path {
        &self.0
    }

    /// The path of `file`, which is written with `/`, as the checks name it:
    /// with the separators of the platform.
    pub fn path(&self, file: &str) -> PathBuf {
        file.split('/')
            .fold(self.0.clone(), |path, name| path.join(name))
    }

    pub fn create_dir(&self, dir: &str) {
        fs::create_dir_all(self.path(dir)).unwrap();
    }

    pub fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        fs::write(self.path(file), content).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
