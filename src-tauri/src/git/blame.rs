use super::runner;
use crate::error::{GitError, GitResult};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    /// all zeros for lines not committed yet
    pub hash: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
}

/// Working-tree annotation of `path`, one entry per line.
pub fn blame(repo: &Path, path: &str) -> GitResult<Vec<BlameLine>> {
    let rel = Path::new(path);
    if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err(GitError::Other(format!("Invalid path: {path}")));
    }
    let raw = runner::run_bytes(repo, &["blame", "--no-textconv", "--porcelain", "--", path])?;
    Ok(parse_porcelain(&String::from_utf8_lossy(&raw)))
}

pub fn parse_porcelain(raw: &str) -> Vec<BlameLine> {
    let mut info: HashMap<String, BlameLine> = HashMap::new();
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in raw.lines() {
        if line.starts_with('\t') {
            if let Some(i) = info.get(&cur) {
                out.push(i.clone());
            }
            continue;
        }
        let (key, val) = line.split_once(' ').unwrap_or((line, ""));
        if key.len() == 40 && key.chars().all(|c| c.is_ascii_hexdigit()) {
            cur = key.to_string();
            info.entry(cur.clone()).or_insert_with(|| BlameLine { hash: cur.clone(), author: String::new(), time: 0, summary: String::new() });
            continue;
        }
        if let Some(i) = info.get_mut(&cur) {
            match key {
                "author" => i.author = val.to_string(),
                "author-time" => i.time = val.parse().unwrap_or(0),
                "summary" => i.summary = val.to_string(),
                _ => {}
            }
        }
    }
    out
}
