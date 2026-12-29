use super::commit::has_head;
use super::runner;
use super::types::{BranchInfo, HeadInfo};
use crate::error::{GitError, GitResult};
use std::path::Path;

fn parse_track(t: &str) -> (u32, u32) {
    let (mut a, mut b) = (0, 0);
    for part in t.split(',').map(str::trim) {
        if let Some(n) = part.strip_prefix("ahead ") {
            a = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            b = n.parse().unwrap_or(0);
        }
    }
    (a, b)
}

/// Local branches (current first is up to the UI) and remote-tracking branches, sorted by name.
pub fn list_branches(repo: &Path) -> GitResult<Vec<BranchInfo>> {
    let raw = runner::run(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(committerdate:unix)%1f%(HEAD)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let f: Vec<&str> = line.split('\x1f').collect();
        if f.len() < 5 {
            continue;
        }
        let (name, is_remote) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
            (n.to_string(), false)
        } else if let Some(n) = f[0].strip_prefix("refs/remotes/") {
            if n.ends_with("/HEAD") {
                continue;
            }
            (n.to_string(), true)
        } else {
            continue;
        };
        let (ahead, behind) = parse_track(f[2]);
        out.push(BranchInfo {
            name,
            is_remote,
            is_current: f[4] == "*",
            upstream: if f[1].is_empty() { None } else { Some(f[1].to_string()) },
            ahead,
            behind,
            last_commit_time: f[3].parse().unwrap_or(0),
        });
    }
    out.sort_by(|a, b| (a.is_remote, &a.name).cmp(&(b.is_remote, &b.name)));
    Ok(out)
}

pub fn head_info(repo: &Path) -> GitResult<HeadInfo> {
    // the steps below take a failure for "there is none"; a refusal must not look like that
    runner::command(repo, &["rev-parse"])?;
    let has_commits = has_head(repo);
    let branch = runner::run(repo, &["symbolic-ref", "-q", "--short", "HEAD"]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let detached_hash = if branch.is_none() && has_commits {
        Some(runner::run(repo, &["rev-parse", "--short", "HEAD"])?.trim().to_string())
    } else {
        None
    };
    let upstream = if branch.is_some() {
        runner::run(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    } else {
        None
    };
    let (mut ahead, mut behind) = (0, 0);
    if upstream.is_some()
        && has_commits
        && let Ok(s) = runner::run(repo, &["rev-list", "--left-right", "--count", "HEAD...@{u}"])
    {
        let mut it = s.split_whitespace();
        ahead = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        behind = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    Ok(HeadInfo { branch, detached_hash, ahead, behind, upstream, has_commits })
}

pub fn remotes(repo: &Path) -> GitResult<Vec<String>> {
    Ok(runner::run(repo, &["remote"])?.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
}

/// Checkout a branch. For a remote branch, switch to (or create) the local tracking branch.
pub fn checkout(repo: &Path, name: &str, is_remote: bool) -> GitResult<()> {
    runner::plain(&[name])?;
    if is_remote {
        let remote = remotes(repo)?.into_iter().find(|r| name.starts_with(&format!("{r}/")));
        let local = match &remote {
            Some(r) => &name[r.len() + 1..],
            None => name,
        };
        runner::plain(&[local])?;
        let exists = runner::run(repo, &["rev-parse", "--verify", "-q", &format!("refs/heads/{local}")]).is_ok();
        if exists {
            runner::run(repo, &["checkout", "-q", local])?;
        } else {
            runner::run(repo, &["checkout", "-q", "--track", name])?;
        }
    } else {
        runner::run(repo, &["checkout", "-q", name, "--"])?;
    }
    Ok(())
}

pub fn create_branch(repo: &Path, name: &str, start_point: Option<&str>, checkout: bool) -> GitResult<()> {
    runner::plain_new(name)?;
    runner::plain(&[start_point.unwrap_or_default()])?;
    let mut args = if checkout { vec!["checkout", "-q", "-b", name] } else { vec!["branch", name] };
    if let Some(s) = start_point {
        args.push(s);
    }
    runner::run(repo, &args).map(|_| ())
}

pub fn delete_branch(repo: &Path, name: &str, force: bool) -> GitResult<()> {
    runner::plain(&[name])?;
    runner::run(repo, &["branch", if force { "-D" } else { "-d" }, name]).map(|_| ())
}

pub fn rename_branch(repo: &Path, old: &str, new: &str) -> GitResult<()> {
    runner::plain_new(new)?;
    runner::plain(&[old])?;
    runner::run(repo, &["branch", "-m", old, new]).map(|_| ())
}

/// Merge `name` into the current branch. A conflicted merge is not an error: the output is
/// returned and the conflicts show up in `status`.
pub fn merge_into_current(repo: &Path, name: &str) -> GitResult<String> {
    runner::plain(&[name])?;
    super::ops::ensure_no_operation(repo)?;
    let out = runner::command(repo, &["merge", "--no-edit", name])?.output()?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        return Ok(text);
    }
    let merging = runner::run(repo, &["rev-parse", "--verify", "-q", "MERGE_HEAD"]).is_ok();
    if merging {
        Ok(text)
    } else {
        Err(GitError::Command { args: format!("merge {name}"), code: out.status.code().unwrap_or(-1), stderr: text })
    }
}
