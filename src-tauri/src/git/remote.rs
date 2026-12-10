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

/// Update Project: merge-based pull of the current branch's upstream.
pub fn pull(repo: &Path, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    runner::run_streaming(repo, &["pull", "--no-rebase", "--no-edit", "--progress"], on_line)
}

pub fn push(repo: &Path, branch: &str, remote: &str, set_upstream: bool, force: bool, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    let mut args = vec!["push", "--progress"];
    if set_upstream {
        args.push("--set-upstream");
    }
    if force {
        args.push("--force-with-lease");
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
