//! A temporary directory that is removed when it goes out of scope.

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// A new directory below the system's temporary directory. Dropping it
/// removes it with everything in it, also when the tool fails.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> Result<Self, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("ui-fixtures-{}-{now}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // Fails if the directory exists, so it never holds files of another
        // run.
        fs::create_dir(&path)
            .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
