use super::log::parse_name_status;
use super::runner;
use super::status::status;
use super::types::{ChangeKind, FileChange};
use crate::error::{GitError, GitResult};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashEntry {
    pub index: usize,
    /// `stash@{N}`
    pub reference: String,
    pub hash: String,
    pub message: String,
    pub branch: String,
    pub time: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashFile {
    pub change: FileChange,
    /// stored in the stash's untracked-files commit (`<hash>^3`)
    pub untracked: bool,
}

/// "On main: msg" / "WIP on main: abc1234 subject" → (branch, message)
fn split_subject(s: &str) -> (String, String) {
    let rest = s.strip_prefix("WIP on ").or_else(|| s.strip_prefix("On ")).unwrap_or(s);
    match rest.split_once(": ") {
        Some((b, m)) => (b.to_string(), m.to_string()),
        None => (String::new(), rest.to_string()),
    }
}

pub fn stash_list(repo: &Path) -> GitResult<Vec<StashEntry>> {
    let has_stash = runner::run(repo, &["rev-parse", "--verify", "-q", "refs/stash"]).is_ok();
    if !has_stash {
        return Ok(vec![]);
    }
    let raw = runner::run(repo, &["stash", "list", "--format=%gd%x1f%H%x1f%gs%x1f%ct"])?;
    Ok(raw
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 4 {
                return None;
            }
            let (branch, message) = split_subject(f[2]);
            Some(StashEntry { index: i, reference: f[0].into(), hash: f[1].into(), message, branch, time: f[3].parse().unwrap_or(0) })
        })
        .collect())
}

pub fn stash_save(repo: &Path, message: Option<&str>, include_untracked: bool) -> GitResult<()> {
    let changes = status(repo)?;
    let relevant = changes.iter().any(|c| include_untracked || c.kind != ChangeKind::Unversioned);
    if !relevant {
        return Err(GitError::Other("No local changes to save".into()));
    }
    let mut args = vec!["stash", "push", "-q"];
    if include_untracked {
        args.push("--include-untracked");
    }
    if let Some(m) = message.filter(|m| !m.trim().is_empty()) {
        args.push("-m");
        args.push(m);
    }
    runner::run(repo, &args).map(|_| ())
}

/// Apply (or pop) a stash. Conflicts are not an error: the output is returned and status shows them.
pub fn stash_apply(repo: &Path, reference: &str, pop: bool) -> GitResult<String> {
    runner::plain(&[reference])?;
    let args = [if pop { "pop" } else { "apply" }, reference];
    let out = runner::command(repo).arg("stash").args(args).output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() || status(repo)?.iter().any(|c| c.kind == ChangeKind::Conflicted) {
        Ok(text)
    } else {
        Err(GitError::Command { args: format!("stash {}", args.join(" ")), code: out.status.code().unwrap_or(-1), stderr: text })
    }
}

pub fn stash_drop(repo: &Path, reference: &str) -> GitResult<()> {
    runner::plain(&[reference])?;
    runner::run(repo, &["stash", "drop", "-q", reference]).map(|_| ())
}

pub fn stash_clear(repo: &Path) -> GitResult<()> {
    runner::run(repo, &["stash", "clear"]).map(|_| ())
}

pub fn stash_files(repo: &Path, hash: &str) -> GitResult<Vec<StashFile>> {
    runner::plain(&[hash])?;
    let p1 = format!("{hash}^1");
    let raw = runner::run_bytes(repo, &["diff", "-M", "--name-status", "-z", &p1, hash])?;
    let mut out: Vec<StashFile> = parse_name_status(&raw).into_iter().map(|change| StashFile { change, untracked: false }).collect();
    let p3 = format!("{hash}^3");
    if runner::run(repo, &["rev-parse", "--verify", "-q", &p3]).is_ok() {
        let names = runner::run_bytes(repo, &["ls-tree", "-r", "--name-only", "-z", &p3])?;
        for n in names.split(|&b| b == 0).filter(|n| !n.is_empty()) {
            out.push(StashFile {
                change: FileChange { path: String::from_utf8_lossy(n).into_owned(), orig_path: None, kind: ChangeKind::Added },
                untracked: true,
            });
        }
    }
    Ok(out)
}
