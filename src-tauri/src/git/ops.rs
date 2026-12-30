//! In-progress operations (merge, rebase, cherry-pick, revert) and the history commands that start them.

use super::runner;
use super::status::status;
use super::types::ChangeKind;
use crate::error::{GitError, GitResult};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum OpKind { Merge, Rebase, CherryPick, Revert }

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpState {
    pub kind: OpKind,
    /// branch being worked on (for rebase: the branch being rebased)
    pub head_label: String,
    /// merged branch, rebase target, or picked/reverted commit
    pub other_label: String,
}

pub fn git_path(repo: &Path, name: &str) -> GitResult<PathBuf> {
    let p = runner::run(repo, &["rev-parse", "--git-path", name])?;
    Ok(repo.join(p.trim()))
}

fn ref_exists(repo: &Path, r: &str) -> bool {
    runner::run(repo, &["rev-parse", "--verify", "-q", r]).is_ok()
}

fn describe(repo: &Path, rev: &str) -> String {
    if runner::plain(&[rev]).is_err() {
        return rev.to_string();
    }
    let name = runner::run(repo, &["name-rev", "--name-only", "--no-undefined", "--exclude=refs/tags/*", rev]).map(|s| s.trim().to_string()).unwrap_or_default();
    let name = name.trim_start_matches("remotes/").to_string();
    if name.is_empty() || name.contains('~') || name.contains('^') {
        runner::run(repo, &["rev-parse", "--short", rev]).map(|s| s.trim().to_string()).unwrap_or_else(|_| rev.to_string())
    } else {
        name
    }
}

fn current_label(repo: &Path) -> String {
    runner::run(repo, &["symbolic-ref", "-q", "--short", "HEAD"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| runner::run(repo, &["rev-parse", "--short", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_else(|_| "HEAD".into()))
}

pub fn operation_state(repo: &Path) -> GitResult<Option<OpState>> {
    for dir in ["rebase-merge", "rebase-apply"] {
        let d = git_path(repo, dir)?;
        if d.is_dir() && (d.join("head-name").exists() || d.join("onto").exists()) {
            let head = std::fs::read_to_string(d.join("head-name")).unwrap_or_default();
            let head = head.trim().trim_start_matches("refs/heads/").to_string();
            let onto = std::fs::read_to_string(d.join("onto")).unwrap_or_default();
            let other = if onto.trim().is_empty() { "?".into() } else { describe(repo, onto.trim()) };
            return Ok(Some(OpState { kind: OpKind::Rebase, head_label: if head.is_empty() { "HEAD".into() } else { head }, other_label: other }));
        }
    }
    for (r, kind) in [("MERGE_HEAD", OpKind::Merge), ("CHERRY_PICK_HEAD", OpKind::CherryPick), ("REVERT_HEAD", OpKind::Revert)] {
        if ref_exists(repo, r) {
            let other = if kind == OpKind::Merge { describe(repo, r) } else { runner::run(repo, &["rev-parse", "--short", r])?.trim().to_string() };
            return Ok(Some(OpState { kind, head_label: current_label(repo), other_label: other }));
        }
    }
    Ok(None)
}

pub fn is_merging(repo: &Path) -> bool {
    ref_exists(repo, "MERGE_HEAD")
}

/// True when the next commit must include the whole index (git forbids partial commits here).
pub fn needs_index_commit(repo: &Path) -> bool {
    ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"].iter().any(|r| ref_exists(repo, r))
}

/// Message git prepared for the pending merge/cherry-pick/revert commit (comments stripped).
pub fn merge_message(repo: &Path) -> GitResult<Option<String>> {
    let p = git_path(repo, "MERGE_MSG")?;
    let Ok(s) = std::fs::read_to_string(p) else { return Ok(None) };
    let msg: Vec<&str> = s.lines().filter(|l| !l.starts_with('#')).collect();
    let msg = msg.join("\n").trim().to_string();
    Ok(if msg.is_empty() { None } else { Some(msg) })
}

fn op_name(kind: OpKind) -> &'static str {
    match kind {
        OpKind::Merge => "merge",
        OpKind::Rebase => "rebase",
        OpKind::CherryPick => "cherry-pick",
        OpKind::Revert => "revert",
    }
}

/// Starting a new history operation while another one is unfinished is refused up front, so a
/// git refusal is never mistaken for "stopped on conflicts".
pub fn ensure_no_operation(repo: &Path) -> GitResult<()> {
    match operation_state(repo)? {
        Some(s) => Err(GitError::Other(format!("A {} is in progress. Finish or abort it first.", op_name(s.kind)))),
        None => Ok(()),
    }
}

/// Run a command that may stop on conflicts: stopping is not an error, its output is returned.
fn run_allow_conflict(repo: &Path, args: &[&str]) -> GitResult<String> {
    let out = runner::command(repo, args)?.output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() || operation_state(repo)?.is_some() {
        Ok(text)
    } else {
        Err(GitError::Command { args: args.join(" "), code: out.status.code().unwrap_or(-1), stderr: text })
    }
}

fn is_merge_commit(repo: &Path, hash: &str) -> GitResult<bool> {
    Ok(runner::run(repo, &["rev-list", "--parents", "-n", "1", hash])?.split_whitespace().count() > 2)
}

pub fn rebase(repo: &Path, onto: &str) -> GitResult<String> {
    runner::plain(&[onto])?;
    ensure_no_operation(repo)?;
    run_allow_conflict(repo, &["rebase", onto])
}

pub fn cherry_pick(repo: &Path, hash: &str) -> GitResult<String> {
    runner::plain(&[hash])?;
    ensure_no_operation(repo)?;
    if is_merge_commit(repo, hash)? {
        run_allow_conflict(repo, &["cherry-pick", "-m", "1", hash])
    } else {
        run_allow_conflict(repo, &["cherry-pick", hash])
    }
}

pub fn revert(repo: &Path, hash: &str) -> GitResult<String> {
    runner::plain(&[hash])?;
    ensure_no_operation(repo)?;
    if is_merge_commit(repo, hash)? {
        run_allow_conflict(repo, &["revert", "--no-edit", "-m", "1", hash])
    } else {
        run_allow_conflict(repo, &["revert", "--no-edit", hash])
    }
}

fn has_conflicts(repo: &Path) -> GitResult<bool> {
    Ok(status(repo)?.iter().any(|c| c.kind == ChangeKind::Conflicted))
}

/// Continue after conflicts are resolved. Stopping again on the next commit's conflicts is not an error.
pub fn continue_op(repo: &Path, kind: OpKind) -> GitResult<String> {
    if has_conflicts(repo)? {
        return Err(GitError::Other("Resolve all conflicts before continuing".into()));
    }
    let args: &[&str] = match kind {
        OpKind::Merge => &["commit", "--no-edit"],
        OpKind::Rebase => &["rebase", "--continue"],
        OpKind::CherryPick => &["cherry-pick", "--continue"],
        OpKind::Revert => &["revert", "--continue"],
    };
    let out = runner::command(repo, args)?.output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() || (operation_state(repo)?.is_some() && has_conflicts(repo)?) {
        Ok(text)
    } else {
        Err(GitError::Command { args: args.join(" "), code: out.status.code().unwrap_or(-1), stderr: text })
    }
}

pub fn abort_op(repo: &Path, kind: OpKind) -> GitResult<()> {
    let args: &[&str] = match kind {
        OpKind::Merge => &["merge", "--abort"],
        OpKind::Rebase => &["rebase", "--abort"],
        OpKind::CherryPick => &["cherry-pick", "--abort"],
        OpKind::Revert => &["revert", "--abort"],
    };
    runner::run(repo, args).map(|_| ())
}

pub fn skip_op(repo: &Path, kind: OpKind) -> GitResult<String> {
    let args: &[&str] = match kind {
        OpKind::Rebase => &["rebase", "--skip"],
        OpKind::CherryPick => &["cherry-pick", "--skip"],
        OpKind::Revert => &["revert", "--skip"],
        OpKind::Merge => return Err(GitError::Other("A merge cannot be skipped".into())),
    };
    run_allow_conflict(repo, args)
}
