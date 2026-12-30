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


/// How the selected changes get into an index: `gone` are taken out, then `add` are put in.
/// (`git add` fails for a file that is out already, and in the place of a deleted file it takes a whole folder.)
#[derive(Default)]
pub(super) struct Staging { pub gone: Vec<String>, pub add: Vec<String> }

impl Staging {
    pub fn of<'a>(repo: &Path, selected: impl Iterator<Item = &'a FileChange>) -> Self {
        let mut out = Staging::default();
        for c in selected {
            let deleted = c.kind == ChangeKind::Deleted || (c.kind == ChangeKind::Conflicted && is_plain_folder(&repo.join(&c.path)));
            if deleted { &mut out.gone } else { &mut out.add }.push(c.path.clone());
            out.gone.extend(c.orig_path.clone());
        }
        out
    }

    /// Takes `gone` out of the index `idx` (of the real one if None).
    pub fn remove(&self, repo: &Path, idx: Option<&Path>) -> GitResult<()> {
        if self.gone.is_empty() {
            return Ok(());
        }
        let names: String = self.gone.iter().map(|p| format!("{p}\0")).collect();
        super::partial::git(repo, idx, &["update-index", "--force-remove", "-z", "--stdin"], Some(names.as_bytes())).map(|_| ())
    }
}

/// A folder that is neither a link nor a repository.
fn is_plain_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir()) && !path.join(".git").exists()
}

/// Commit exactly `paths` (IntelliJ model: no visible staging area).
/// Other files' index state is left untouched. Returns the new HEAD hash.
pub fn commit(repo: &Path, message: &str, paths: &[String], amend: bool) -> GitResult<String> {
    if message.trim().is_empty() {
        return Err(GitError::Other("Commit message is empty".into()));
    }
    let index_commit = super::ops::needs_index_commit(repo);
    let op = super::ops::operation_state(repo)?.map(|s| s.kind);
    if paths.is_empty() {
        // a merge that leaves our side as it is has nothing to select, but is still to be finished
        let merging = op == Some(OpKind::Merge);
        if merging && !runner::run_bytes(repo, &["diff", "--cached", "--name-only", "--ignore-submodules=none", "-z"])?.is_empty() {
            return Err(GitError::Other("This commit would include changes that are not selected. Select them to commit.".into()));
        }
        if !merging && (index_commit || !amend) {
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

    let staging = Staging::of(repo, changes.iter().filter(|c| selected.contains(c.path.as_str())));
    if index_commit {
        // partial commits are not allowed during a merge/cherry-pick/revert: stage the selection and commit the index
        staging.remove(repo, None)?;
        if !staging.add.is_empty() {
            run_with_paths(repo, &["add", "-A"], &staging.add)?;
        }
        runner::run(repo, &["commit", "-q", "-m", message])?;
    } else if op.is_none() && has_head(repo) && staging.gone.iter().any(|p| is_plain_folder(&repo.join(p))) {
        // `git commit` cannot commit a deletion when a folder took the place of the file
        return super::partial::commit_partial(repo, message, amend, paths, &[]);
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
