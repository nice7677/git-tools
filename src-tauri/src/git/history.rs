//! File history (`git log --follow`) and branch comparison.

use super::branches::remotes;
use super::commit::has_head;
use super::log::{parse_log, parse_name_status, FORMAT};
use super::runner;
use super::types::{ChangeKind, CommitInfo, FileChange};
use crate::error::GitResult;
use serde::Serialize;
use std::path::Path;

/// One commit in a file's history, with the file's path at that commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileRevision {
    pub commit: CommitInfo,
    /// path of the file in this commit
    pub path: String,
    /// path in the parent when this commit renamed the file
    pub orig_path: Option<String>,
    pub kind: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchComparison {
    /// commits reachable from `a` but not from `b` (`b..a`)
    pub only_in_a: Vec<CommitInfo>,
    /// commits reachable from `b` but not from `a` (`a..b`)
    pub only_in_b: Vec<CommitInfo>,
    /// files differing between the two tips (`git diff a b`)
    pub files: Vec<FileChange>,
}

/// Commits that touched `path` (following renames), newest first. `limit` 0 = unlimited.
pub fn file_history(repo: &Path, path: &str, limit: usize) -> GitResult<Vec<FileRevision>> {
    if !has_head(repo) {
        return Ok(vec![]);
    }
    let remotes = remotes(repo)?;
    let max = format!("--max-count={limit}");
    // literal pathspecs: file names like `[draft] a*.txt` must not act as globs
    let mut args = vec!["log", "--follow", "-M", "--name-status", "-z", FORMAT];
    if limit > 0 {
        args.push(&max);
    }
    let path_only = runner::literal(path);
    args.extend(["--", &path_only]);
    let raw = runner::run_bytes(repo, &args)?;
    Ok(parse_history(&raw, path, &remotes))
}

/// Output of `log -z --name-status FORMAT`: each header ends with `\x1e`, followed by `\0\n`, the
/// NUL-separated name-status entry of that commit, and (without a separator) the next header.
fn parse_history(raw: &[u8], path: &str, remotes: &[String]) -> Vec<FileRevision> {
    let chunks: Vec<&[u8]> = raw.split(|&b| b == 0x1e).collect();
    let mut out = Vec::new();
    let mut header: &[u8] = chunks.first().copied().unwrap_or(&[]);
    let mut cur_path = path.to_string();
    for chunk in chunks.iter().skip(1) {
        let (status, next) = match chunk.iter().rposition(|&b| b == 0) {
            Some(i) => (&chunk[..=i], &chunk[i + 1..]),
            None => (&chunk[..0], *chunk),
        };
        let start = status.iter().position(|&b| b != 0 && b != b'\n').unwrap_or(status.len());
        let rec = format!("{}\x1e", String::from_utf8_lossy(header));
        if let Some(commit) = parse_log(&rec, remotes).into_iter().next() {
            let change = parse_name_status(&status[start..]).into_iter().next();
            let rev = match change {
                Some(c) => FileRevision { commit, path: c.path, orig_path: c.orig_path, kind: c.kind },
                // e.g. a merge commit: no diff shown, the file keeps its newer path
                None => FileRevision { commit, path: cur_path.clone(), orig_path: None, kind: ChangeKind::Modified },
            };
            cur_path = rev.orig_path.clone().unwrap_or_else(|| rev.path.clone());
            out.push(rev);
        }
        header = next;
    }
    out
}

/// Compare two revisions (branches): commits on each side only, and the files that differ between the tips.
pub fn compare_branches(repo: &Path, a: &str, b: &str) -> GitResult<BranchComparison> {
    runner::plain(&[a, b])?;
    let remotes = remotes(repo)?;
    let commits = |range: String| -> GitResult<Vec<CommitInfo>> {
        let raw = runner::run(repo, &["log", FORMAT, &range, "--"])?;
        Ok(parse_log(&raw, &remotes))
    };
    let only_in_b = commits(format!("{a}..{b}"))?;
    let only_in_a = commits(format!("{b}..{a}"))?;
    let raw = runner::run_bytes(repo, &["diff", "-M", "--name-status", "-z", a, b, "--"])?;
    Ok(BranchComparison { only_in_a, only_in_b, files: parse_name_status(&raw) })
}
