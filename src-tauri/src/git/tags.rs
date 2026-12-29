use super::runner;
use crate::error::GitResult;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInfo {
    pub name: String,
    /// commit the tag points at
    pub target: String,
    pub annotated: bool,
    pub message: String,
    pub time: i64,
}

/// Tags, newest first.
pub fn list_tags(repo: &Path) -> GitResult<Vec<TagInfo>> {
    let raw = runner::run(
        repo,
        &[
            "for-each-ref",
            "--sort=-creatordate",
            "--format=%(refname:short)%1f%(objecttype)%1f%(objectname)%1f%(*objectname)%1f%(contents:subject)%1f%(creatordate:unix)",
            "refs/tags",
        ],
    )?;
    Ok(raw
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 6 {
                return None;
            }
            let annotated = f[1] == "tag";
            Some(TagInfo {
                name: f[0].into(),
                target: if annotated && !f[3].is_empty() { f[3].into() } else { f[2].into() },
                annotated,
                message: if annotated { f[4].into() } else { String::new() },
                time: f[5].parse().unwrap_or(0),
            })
        })
        .collect())
}

/// Lightweight tag, or annotated when `message` is given.
pub fn create_tag(repo: &Path, name: &str, target: &str, message: Option<&str>) -> GitResult<()> {
    runner::plain_new(name)?;
    runner::plain(&[target])?;
    match message.filter(|m| !m.trim().is_empty()) {
        Some(m) => runner::run(repo, &["tag", "-a", "-m", m, name, target]),
        None => runner::run(repo, &["tag", name, target]),
    }
    .map(|_| ())
}

pub fn delete_tag(repo: &Path, name: &str) -> GitResult<()> {
    runner::plain(&[name])?;
    runner::run(repo, &["tag", "-d", name]).map(|_| ())
}

pub fn push_tag(repo: &Path, remote: &str, name: &str, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let spec = format!("refs/tags/{name}:refs/tags/{name}");
    let safe = super::remote::check_push(repo, remote)?;
    runner::run_streaming(repo, &[safe, &["push", "--progress", remote, &spec]].concat(), on_line)
}
