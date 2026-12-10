use crate::git::types::{CommitInfo, GraphRow};
use crate::watcher::RepoWatcher;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct LogCache {
    pub commits: Vec<CommitInfo>,
    pub graph: Option<Vec<GraphRow>>,
}

pub struct AppState {
    pub logs: Mutex<HashMap<String, LogCache>>,
    pub watchers: Mutex<HashMap<String, RepoWatcher>>,
    pub recent_file: PathBuf,
}

impl AppState {
    pub fn new(recent_file: PathBuf) -> Self {
        AppState { logs: Mutex::new(HashMap::new()), watchers: Mutex::new(HashMap::new()), recent_file }
    }
}
