//! The content of an asset file.

use bevy::asset::io::Reader;
use std::path::Path;

pub(super) async fn read_bytes(reader: &mut dyn Reader) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    reader
        .read_to_end(&mut data)
        .await
        .map_err(|error| error.to_string())?;
    Ok(data)
}

/// The content of the file at `path`. If it is not UTF-8, the error names the
/// file.
pub(crate) async fn read_text(reader: &mut dyn Reader, path: &Path) -> Result<String, String> {
    String::from_utf8(read_bytes(reader).await?)
        .map_err(|error| format!("{}:1:1: {error}", path.display()))
}
