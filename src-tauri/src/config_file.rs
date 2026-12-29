//! The app's own small JSON files: never left half written, and one that cannot be read is put aside, not lost.

use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};

fn with_ending(file: &Path, ending: &str) -> PathBuf {
    let mut p = file.as_os_str().to_owned();
    p.push(ending);
    p.into()
}

/// `None`: there is none, or it cannot be read.
pub fn load<T: DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

pub fn save<T: Serialize + DeserializeOwned>(file: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // where the user keeps it elsewhere, the link stays
    let file = &file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    if file.exists() && load::<T>(file).is_none() {
        std::fs::rename(file, with_ending(file, ".unreadable"))?;
    }
    let new = with_ending(file, ".new");
    std::fs::write(&new, serde_json::to_string_pretty(value)?)?;
    std::fs::rename(&new, file)
}
