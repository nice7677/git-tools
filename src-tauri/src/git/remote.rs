use super::branches::remotes;
use super::commit::has_head;
use super::log::{parse_log, FORMAT};
use super::runner;
use super::types::CommitInfo;
use crate::error::GitResult;
use std::path::Path;

pub fn fetch(repo: &Path, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    runner::run_streaming(repo, &["fetch", "--all", "--prune", "--progress"], on_line)
}

/// Update Project: pull the current branch's upstream by merge or rebase.
/// Stopping on conflicts is not an error — the operation state shows them.
pub fn pull(repo: &Path, rebase: bool, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    super::ops::ensure_no_operation(repo)?;
    let mode = if rebase { "--rebase" } else { "--no-rebase" };
    match runner::run_streaming(repo, &["pull", mode, "--no-edit", "--progress"], on_line) {
        Err(e) if super::ops::operation_state(repo)?.is_some() => {
            let _ = e;
            Ok(())
        }
        other => other,
    }
}

pub fn push(repo: &Path, branch: &str, remote: &str, set_upstream: bool, force: bool, tags: bool, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    let mut args = vec!["push", "--progress"];
    if set_upstream {
        args.push("--set-upstream");
    }
    if force {
        args.push("--force-with-lease");
    }
    if tags {
        args.push("--tags");
    }
    args.push(remote);
    args.push(&refspec);
    runner::run_streaming(repo, &args, on_line)
}

/// Commits that a push of the current branch would send.
pub fn outgoing_commits(repo: &Path) -> GitResult<Vec<CommitInfo>> {
    if !has_head(repo) {
        return Ok(vec![]);
    }
    let has_upstream = runner::run(repo, &["rev-parse", "--verify", "-q", "@{u}"]).is_ok();
    let raw = if has_upstream {
        runner::run(repo, &["log", FORMAT, "@{u}..HEAD", "--"])?
    } else {
        runner::run(repo, &["log", FORMAT, "HEAD", "--not", "--remotes", "--"])?
    };
    Ok(parse_log(&raw, &remotes(repo)?))
}
