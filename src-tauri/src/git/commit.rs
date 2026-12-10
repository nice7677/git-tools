use super::runner;
use super::status::status;
use super::types::{ChangeKind, FileChange};
use crate::error::{GitError, GitResult};
use std::collections::HashSet;
use std::path::{Component, Path};

pub fn has_head(repo: &Path) -> bool {
    runner::run(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

fn is_merging(repo: &Path) -> bool {
    runner::run(repo, &["rev-parse", "--verify", "-q", "MERGE_HEAD"]).is_ok()
}

fn run_with_paths(repo: &Path, head: &[&str], paths: &[String]) -> GitResult<String> {
    let mut args: Vec<&str> = head.to_vec();
    args.push("--");
    args.extend(paths.iter().map(|s| s.as_str()));
    runner::run(repo, &args)
}

/// Commit exactly `paths` (IntelliJ model: no visible staging area).
/// Other files' index state is left untouched. Returns the new HEAD hash.
pub fn commit(repo: &Path, message: &str, paths: &[String], amend: bool) -> GitResult<String> {
    if message.trim().is_empty() {
        return Err(GitError::Other("Commit message is empty".into()));
    }
    if paths.is_empty() && !amend {
        return Err(GitError::Other("No files selected to commit".into()));
    }
    let changes = status(repo)?;
    let selected: HashSet<&str> = paths.iter().map(|s| s.as_str()).collect();
    let mut pathspec: Vec<String> = Vec::new();
    let mut to_add: Vec<String> = Vec::new();
    for c in changes.iter().filter(|c| selected.contains(c.path.as_str())) {
        pathspec.push(c.path.clone());
        match c.kind {
            ChangeKind::Unversioned | ChangeKind::Conflicted => to_add.push(c.path.clone()),
            ChangeKind::Renamed => {
                if let Some(o) = &c.orig_path {
                    pathspec.push(o.clone());
                }
            }
            _ => {}
        }
    }

    if is_merging(repo) {
        // partial commits are not allowed during a merge: stage the selection and commit the index
        if !pathspec.is_empty() {
            run_with_paths(repo, &["add", "-A"], &pathspec)?;
        }
        runner::run(repo, &["commit", "-q", "-m", message])?;
    } else {
        if !to_add.is_empty() {
            run_with_paths(repo, &["add"], &to_add)?;
        }
        if pathspec.is_empty() {
            // amend with nothing selected: reword only
            runner::run(repo, &["commit", "-q", "--amend", "--only", "-m", message])?;
        } else {
            let mut head = vec!["commit", "-q", "-m", message];
            if amend {
                head.push("--amend");
            }
            head.push("--only");
            run_with_paths(repo, &head, &pathspec)?;
        }
    }
    Ok(runner::run(repo, &["rev-parse", "HEAD"])?.trim().to_string())
}

/// Full message of HEAD, or None in a repository without commits.
pub fn last_commit_message(repo: &Path) -> GitResult<Option<String>> {
    if !has_head(repo) {
        return Ok(None);
    }
    let msg = runner::run(repo, &["log", "-1", "--format=%B", "HEAD"])?;
    Ok(Some(msg.trim_end().to_string()))
}

/// Revert changes to HEAD. Added files become unversioned (content kept), like IntelliJ.
pub fn rollback(repo: &Path, changes: &[FileChange]) -> GitResult<()> {
    let head = has_head(repo);
    let mut untrack: Vec<String> = Vec::new();
    let mut restore: Vec<String> = Vec::new();
    for c in changes {
        match c.kind {
            ChangeKind::Unversioned => {}
            ChangeKind::Added => untrack.push(c.path.clone()),
            ChangeKind::Renamed => {
                untrack.push(c.path.clone());
                if let Some(o) = &c.orig_path {
                    restore.push(o.clone());
                }
            }
            ChangeKind::Modified | ChangeKind::Deleted | ChangeKind::Conflicted => {
                if head {
                    restore.push(c.path.clone())
                } else {
                    untrack.push(c.path.clone())
                }
            }
        }
    }
    if !untrack.is_empty() {
        run_with_paths(repo, &["rm", "-q", "--cached", "-r", "--ignore-unmatch"], &untrack)?;
    }
    if !restore.is_empty() {
        run_with_paths(repo, &["restore", "--source=HEAD", "--staged", "--worktree"], &restore)?;
    }
    Ok(())
}

pub fn add_to_vcs(repo: &Path, paths: &[String]) -> GitResult<()> {
    if paths.is_empty() {
        return Ok(());
    }
    run_with_paths(repo, &["add"], paths).map(|_| ())
}

/// Delete untracked files from disk. Paths must stay inside the repository.
pub fn delete_unversioned(repo: &Path, paths: &[String]) -> GitResult<()> {
    for p in paths {
        let rel = Path::new(p);
        if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
            return Err(GitError::Other(format!("Refusing to delete path outside repository: {p}")));
        }
        let full = repo.join(rel);
        if full.is_dir() {
            std::fs::remove_dir_all(&full)?;
        } else if full.exists() {
            std::fs::remove_file(&full)?;
        }
    }
    Ok(())
}
