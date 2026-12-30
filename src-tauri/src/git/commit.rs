use super::ops::OpKind;
use super::runner::{self, run_with_paths};
use super::status::status;
use super::types::{ChangeKind, FileChange};
use crate::error::{GitError, GitResult};
use std::collections::HashSet;
use std::path::{Component, Path};

pub fn has_head(repo: &Path) -> bool {
    runner::run(repo, &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}


/// Files in which the index differs from HEAD; with `D` as `filter` only those it has as deleted.
fn staged(repo: &Path, filter: &str) -> GitResult<HashSet<String>> {
    let raw = runner::run_bytes(repo, &["diff", "--cached", "--name-only", "--no-renames", "--ignore-submodules=none", &format!("--diff-filter={filter}"), "-z"])?;
    Ok(raw.split(|&b| b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect())
}

/// Commit exactly `paths` (IntelliJ model: no visible staging area).
/// Other files' index state is left untouched. Returns the new HEAD hash.
pub fn commit(repo: &Path, message: &str, paths: &[String], amend: bool) -> GitResult<String> {
    if message.trim().is_empty() {
        return Err(GitError::Other("Commit message is empty".into()));
    }
    let index_commit = super::ops::needs_index_commit(repo);
    if paths.is_empty() {
        // an operation that leaves our side as it is has nothing to select, but is still to be finished
        let finish = index_commit && super::ops::operation_state(repo)?.is_some_and(|s| s.kind != OpKind::Rebase);
        if finish && !staged(repo, "")?.is_empty() {
            return Err(GitError::Other("This commit would include changes that are not selected. Select them to commit.".into()));
        }
        if !finish && (index_commit || !amend) {
            return Err(GitError::Other("No files selected to commit".into()));
        }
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

    if index_commit {
        // partial commits are not allowed during a merge/cherry-pick/revert: stage the selection and commit the index
        // `git add` fails for what is deleted already, as it finds it nowhere
        let gone = staged(repo, "D")?;
        let mut to_stage: Vec<String> = Vec::new();
        for c in changes.iter().filter(|c| selected.contains(c.path.as_str())) {
            if c.kind != ChangeKind::Deleted || !gone.contains(&c.path) {
                to_stage.push(c.path.clone());
            }
            to_stage.extend(c.orig_path.iter().filter(|o| !gone.contains(*o)).cloned());
        }
        if !to_stage.is_empty() {
            run_with_paths(repo, &["add", "-A"], &to_stage)?;
        }
        let mut args = vec!["commit", "-q", "-m", message];
        if paths.is_empty() {
            args.push("--allow-empty");
        }
        runner::run(repo, &args)?;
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
    runner::require_trust(repo)?;
    for p in paths {
        let rel = Path::new(p);
        if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
            return Err(GitError::Other(format!("Refusing to delete path outside repository: {p}")));
        }
        if let Some(link) = rel.parent().and_then(|folder| super::conflicts::link_in(repo, &folder.to_string_lossy())) {
            return Err(GitError::Other(format!("{p} was not deleted: {link} is a link to another place on the disk.")));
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
