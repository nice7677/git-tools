//! Interactive rebase driven by a prepared todo list (no editor is ever opened).
//!
//! The todo list is written up front and copied over git's own by `GIT_SEQUENCE_EDITOR`.
//! A reword is `pick` followed by `exec git commit --amend --only -F <msgfile>`; the message files
//! live in the git directory so they are still there when the rebase continues after a stop.

use super::log::{parse_log, FORMAT};
use super::ops;
use super::runner;
use super::types::CommitInfo;
use crate::error::{GitError, GitResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TodoAction { Pick, Reword, Edit, Squash, Fixup, Drop }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoEntry {
    pub hash: String,
    pub action: TodoAction,
    pub message: Option<String>,
}

/// Directory (inside the git dir) holding the prepared todo and reword messages.
const WORK_DIR: &str = "git-tools-irebase";

fn is_ancestor(repo: &Path, a: &str, b: &str) -> GitResult<bool> {
    match runner::run(repo, &["merge-base", "--is-ancestor", a, b]) {
        Ok(_) => Ok(true),
        Err(GitError::Command { code: 1, .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Commits from `from` (inclusive) up to HEAD, oldest first.
pub fn rebase_todo(repo: &Path, from: &str) -> GitResult<Vec<CommitInfo>> {
    runner::plain(&[from])?;
    let from_hash = runner::run(repo, &["rev-parse", "--verify", "-q", &format!("{from}^{{commit}}")])
        .map_err(|_| GitError::Other(format!("Unknown revision '{from}'")))?
        .trim()
        .to_string();
    if !is_ancestor(repo, &from_hash, "HEAD")? {
        return Err(GitError::Other(format!("Commit {} is not an ancestor of HEAD", &from_hash[..from_hash.len().min(8)])));
    }
    let has_parent = runner::run(repo, &["rev-list", "--parents", "-n", "1", &from_hash])?.split_whitespace().count() > 1;
    let range = if has_parent { format!("{from_hash}^..HEAD") } else { "HEAD".to_string() };
    let remotes: Vec<String> = runner::run(repo, &["remote"])?.lines().map(String::from).collect();
    let raw = runner::run(repo, &["log", "--reverse", "--topo-order", FORMAT, &range, "--"])?;
    let commits = parse_log(&raw, &remotes);
    if commits.iter().any(|c| c.parents.len() > 1) {
        return Err(GitError::Other("Interactive rebase of merge commits is not supported".into()));
    }
    Ok(commits)
}

/// Quote for POSIX sh (also Git for Windows' sh); Windows separators become `/`.
fn sh_quote(p: &Path) -> String {
    let s = p.to_string_lossy();
    let s = if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() };
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn validate(entries: &[TodoEntry], commits: &[CommitInfo]) -> GitResult<()> {
    if entries.is_empty() {
        return Err(GitError::Other("The rebase plan is empty".into()));
    }
    if let Some(e) = entries.iter().find(|e| e.action != TodoAction::Drop)
        && matches!(e.action, TodoAction::Squash | TodoAction::Fixup)
    {
        return Err(GitError::Other("The first commit can't be squashed or fixed up: there is no previous commit".into()));
    }
    let mut want: Vec<&str> = commits.iter().map(|c| c.hash.as_str()).collect();
    let mut got: Vec<&str> = entries.iter().map(|e| e.hash.as_str()).collect();
    want.sort_unstable();
    got.sort_unstable();
    if want != got {
        return Err(GitError::Other("The commits to rebase have changed since the list was loaded. Reopen the dialog.".into()));
    }
    if entries.iter().any(|e| e.action == TodoAction::Reword && e.message.as_deref().is_none_or(|m| m.trim().is_empty())) {
        return Err(GitError::Other("Reword needs a non-empty commit message".into()));
    }
    Ok(())
}

/// Run `git rebase -i` with the given plan. Stopping on conflicts or at an `edit` is not an error.
pub fn interactive_rebase(repo: &Path, from: &str, entries: &[TodoEntry]) -> GitResult<String> {
    runner::require_trust(repo)?;
    ops::ensure_no_operation(repo)?;
    let commits = rebase_todo(repo, from)?;
    validate(entries, &commits)?;

    let dir = ops::git_path(repo, WORK_DIR)?;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let git = runner::git_binary();
    let git = if git.is_absolute() { sh_quote(&git) } else { "git".to_string() };
    let mut todo = String::new();
    for (i, e) in entries.iter().enumerate() {
        let verb = match e.action {
            TodoAction::Pick | TodoAction::Reword => "pick",
            TodoAction::Edit => "edit",
            TodoAction::Squash => "squash",
            TodoAction::Fixup => "fixup",
            TodoAction::Drop => "drop",
        };
        todo.push_str(&format!("{verb} {}\n", e.hash));
        if e.action == TodoAction::Reword {
            let msg_file = dir.join(format!("msg-{i}.txt"));
            let mut msg = e.message.clone().unwrap_or_default();
            if !msg.ends_with('\n') {
                msg.push('\n');
            }
            std::fs::write(&msg_file, msg)?;
            todo.push_str(&format!("exec {git} commit --amend --only -F {}\n", sh_quote(&msg_file)));
        }
    }
    let todo_file = dir.join("todo");
    std::fs::write(&todo_file, todo)?;

    let base = match commits.first().and_then(|c| c.parents.first()) {
        Some(parent) => parent.clone(),
        None => "--root".to_string(),
    };
    let args = ["rebase", "-i", base.as_str()];
    let out = runner::command(repo, &args)?
        .env("GIT_SEQUENCE_EDITOR", format!("cp {}", sh_quote(&todo_file)))
        .output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let stopped = ops::operation_state(repo)?.is_some();
    if !stopped {
        // finished (or failed before starting): the reword messages are no longer needed
        let _ = std::fs::remove_dir_all(&dir);
    }
    if out.status.success() || stopped {
        Ok(text)
    } else {
        Err(GitError::Command { args: args.join(" "), code: out.status.code().unwrap_or(-1), stderr: text })
    }
}
