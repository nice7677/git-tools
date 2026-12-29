use crate::git::types::{CommitInfo, GraphRow};
use crate::trust::TrustStore;
use crate::watcher::RepoWatcher;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct LogCache {
    pub commits: Vec<CommitInfo>,
    pub graph: Option<Vec<GraphRow>>,
}

pub struct AppState {
    pub logs: Mutex<HashMap<String, LogCache>>,
    /// window label → file watcher for the repository that window shows
    pub watchers: Mutex<HashMap<String, RepoWatcher>>,
    /// window label → repository that window shows (welcome-screen windows are absent)
    pub window_repos: Mutex<HashMap<String, String>>,
    pub recent_file: PathBuf,
    pub trust: Arc<TrustStore>,
}

impl AppState {
    /// `trusted.json` lies next to `recent_file`.
    pub fn new(recent_file: PathBuf) -> Self {
        let trust = Arc::new(TrustStore::load(recent_file.with_file_name("trusted.json")));
        AppState { logs: Mutex::new(HashMap::new()), watchers: Mutex::new(HashMap::new()), window_repos: Mutex::new(HashMap::new()), recent_file, trust }
    }
}
