//! Which folders the user trusts. A repository can name programs in its settings and hooks, and git runs them, some
//! as soon as it looks for changes. Until its folder is trusted, `git::runner` only reads, and only where that runs nothing.

use crate::config_file;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trust {
    /// never answered
    Unknown,
    Trusted,
    /// the answer was no
    Restricted,
}

/// The answers, in a file of their own: `recent.json` stays as older versions know it.
pub struct TrustStore {
    file: PathBuf,
    folders: Mutex<BTreeMap<String, bool>>,
}

fn key(folder: &Path) -> String {
    std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf()).to_string_lossy().into_owned()
}

impl TrustStore {
    pub fn load(file: PathBuf) -> Self {
        let folders = config_file::load(&file).unwrap_or_default();
        TrustStore { file, folders: Mutex::new(folders) }
    }

    /// Exactly this folder: trusting one says nothing about what is put into it later.
    pub fn get(&self, folder: &Path) -> Trust {
        match self.folders.lock().unwrap().get(&key(folder)) {
            Some(true) => Trust::Trusted,
            Some(false) => Trust::Restricted,
            None => Trust::Unknown,
        }
    }

    /// Counts only once it is saved.
    pub fn set(&self, folder: &Path, trusted: bool) -> std::io::Result<()> {
        let mut folders = self.folders.lock().unwrap();
        let mut next = folders.clone();
        next.insert(key(folder), trusted);
        config_file::save(&self.file, &next)?;
        *folders = next;
        Ok(())
    }
}
