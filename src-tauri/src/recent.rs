use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_RECENT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    pub path: String,
    pub name: String,
    pub opened_at: i64,
}

pub fn add(list: &mut Vec<RecentProject>, path: &str, now: i64) {
    list.retain(|p| p.path != path);
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    list.insert(0, RecentProject { path: path.to_string(), name, opened_at: now });
    list.truncate(MAX_RECENT);
}

pub fn remove(list: &mut Vec<RecentProject>, path: &str) {
    list.retain(|p| p.path != path);
}

pub fn load(file: &Path) -> Vec<RecentProject> {
    std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(file: &Path, list: &[RecentProject]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, serde_json::to_string_pretty(list)?)
}
