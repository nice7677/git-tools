use super::branches::remotes;
use super::commit::has_head;
use super::log::{parse_log, FORMAT};
use super::runner;
use super::types::CommitInfo;
use crate::error::{GitError, GitResult};
use std::path::{Component, Path, PathBuf};

/// For git, when no address in use is a folder on this computer: should one turn up after all, it is refused.
const NO_FOLDERS: &[&str] = &["-c", "protocol.file.allow=never"];

/// Checks the remotes a fetch or pull may use. Returns what to put before the command.
fn check_fetch(repo: &Path, default_too: bool) -> GitResult<&'static [&'static str]> {
    // not `remotes`, which trims: these are the names git itself will use
    let names = runner::run(repo, &["remote"])?;
    let names: Vec<&str> = names.split('\n').filter(|n| !n.is_empty()).collect();
    runner::plain(&names)?;
    let mut found = Vec::new();
    for n in &names {
        found.extend(addresses(repo, n, false)?.into_iter().map(|a| (n.to_string(), a)));
    }
    // the current branch may name an address, or a remote that `git remote` does not list
    if default_too && let Ok(a) = runner::run(repo, &["ls-remote", "--get-url"]) {
        found.extend(lines(&a).map(|a| (a.clone(), a)));
    }
    check_addresses(repo, &found, true)
}

/// The same for a push to `remote`.
pub(super) fn check_push(repo: &Path, remote: &str) -> GitResult<&'static [&'static str]> {
    runner::plain(&[remote])?;
    let found: Vec<_> = addresses(repo, remote, true)?.into_iter().map(|a| (remote.to_string(), a)).collect();
    check_addresses(repo, &found, false)
}

fn lines(s: &str) -> impl Iterator<Item = String> {
    s.split('\n').filter(|l| !l.is_empty()).map(String::from)
}

/// Where `remote` leads, after `insteadOf` and the like. A name that is not configured is an address itself.
fn addresses(repo: &Path, remote: &str, push: bool) -> GitResult<Vec<String>> {
    let args: &[&str] = if push { &["remote", "get-url", "--push", "--all", remote] } else { &["remote", "get-url", "--all", remote] };
    let raw = match runner::run(repo, args) {
        Ok(raw) => raw,
        Err(_) => runner::run(repo, &["ls-remote", "--get-url", "--", remote])?,
    };
    Ok(lines(&raw).collect())
}

/// For a remote that is a folder, git runs its other half right here, with the hooks of that folder. One inside the
/// repository came along with it, so it is not used; any other folder is the user's own. Reading from `.`, the repository
/// itself, is what a branch does that tracks a local one.
fn check_addresses(repo: &Path, found: &[(String, String)], reads: bool) -> GitResult<&'static [&'static str]> {
    // an address with a line break would look like several here
    let config = runner::run(repo, &["config", "--list", "-z"])?;
    let broken = config.split('\0').filter_map(|e| e.split_once('\n')).find(|(k, v)| ["remote.", "url.", "branch."].iter().any(|s| k.starts_with(s)) && v.contains('\n'));
    if let Some((key, _)) = broken {
        return Err(GitError::Other(format!("The setting “{key}” contains a line break. Nothing was done.")));
    }
    let folders: Vec<_> = found.iter().filter(|(_, a)| is_folder(a)).collect();
    if folders.is_empty() {
        return Ok(NO_FOLDERS);
    }
    let roots = roots(repo)?;
    match folders.iter().find(|(_, a)| !(reads && a == ".") && leads_inside(repo, &roots, a)) {
        Some((name, a)) => Err(GitError::Other(format!("The remote “{name}” is a folder inside this repository ({a}). Git would run the hooks in it, so nothing was done."))),
        None => Ok(&[]),
    }
}

/// Does git take this address for a path on this computer?
fn is_folder(address: &str) -> bool {
    if file_url(address).is_some() || (cfg!(windows) && address.as_bytes().get(1) == Some(&b':')) {
        return true;
    }
    match (address.find(':'), address.find('/')) {
        (None, _) => true,
        (Some(colon), Some(slash)) => slash < colon,
        (Some(_), None) => false,
    }
}

fn file_url(address: &str) -> Option<&str> {
    address.get(..7).filter(|s| s.eq_ignore_ascii_case("file://")).map(|_| &address[7..])
}

/// The folders that make up this repository.
fn roots(repo: &Path) -> GitResult<Vec<PathBuf>> {
    let mut roots = vec![repo.to_path_buf()];
    let common = repo.join(runner::run(repo, &["rev-parse", "--git-common-dir"])?.trim_end_matches(['\r', '\n']));
    // of a linked worktree: the main one
    if common.file_name().is_some_and(|n| n == ".git")
        && let Some(main) = common.parent()
    {
        roots.push(main.to_path_buf());
    }
    roots.push(common);
    let outer = runner::run(repo, &["rev-parse", "--show-superproject-working-tree"])?;
    let outer = outer.trim_end_matches(['\r', '\n']);
    if !outer.is_empty() {
        roots.push(outer.into());
    }
    Ok(roots.iter().map(|r| r.canonicalize().unwrap_or_else(|_| r.clone())).collect())
}

fn leads_inside(repo: &Path, roots: &[PathBuf], address: &str) -> bool {
    let mut paths = Vec::new();
    if let Some(rest) = file_url(address) {
        for rest in [rest.to_string(), percent_decode(rest)] {
            match rest.split_once('/') {
                Some(("", path)) if cfg!(windows) => paths.push(path.to_string()), // `file:///C:/path`
                Some(("", _)) => paths.push(rest),
                // `file://host/path`
                Some((_, path)) => paths.extend([format!("/{path}"), format!("//{rest}")]),
                None => {}
            }
        }
    } else if let Some(rest) = address.strip_prefix('~') {
        match (rest.strip_prefix('/'), dirs::home_dir()) {
            (Some(rest), Some(home)) => paths.push(home.join(rest).to_string_lossy().into_owned()),
            // of another user: nobody knows where
            _ => return true,
        }
    } else {
        paths.push(address.to_string());
    }
    // git also tries these endings
    paths.iter().flat_map(|p| ["", ".git", "/.git"].map(|end| repo.join(format!("{p}{end}")))).any(|p| {
        [real(&p), without_dots(&p), real(&without_dots(&p))].iter().any(|p| p.ancestors().any(|a| roots.iter().any(|r| same(a, r))))
    })
}

/// `path` with its links followed, as far as it exists.
fn real(path: &Path) -> PathBuf {
    for a in path.ancestors() {
        if let Ok(found) = a.canonicalize() {
            return without_dots(&found.join(path.strip_prefix(a).unwrap_or(Path::new(""))));
        }
    }
    path.to_path_buf()
}

fn without_dots(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The same folder, however it is spelled (upper and lower case, links)?
fn same(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    if let (Ok(a), Ok(b)) = (a.metadata(), b.metadata()) {
        use std::os::unix::fs::MetadataExt;
        return (a.dev(), a.ino()) == (b.dev(), b.ino());
    }
    a == b
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |k: usize| b.get(k).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn fetch(repo: &Path, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let safe = check_fetch(repo, false)?;
    runner::run_streaming(repo, &[safe, &["fetch", "--all", "--prune", "--progress"]].concat(), on_line)
}

/// Update Project: pull the current branch's upstream by merge or rebase.
/// Stopping on conflicts is not an error — the operation state shows them.
pub fn pull(repo: &Path, rebase: bool, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    super::ops::ensure_no_operation(repo)?;
    let safe = check_fetch(repo, true)?;
    let mode = if rebase { "--rebase" } else { "--no-rebase" };
    match runner::run_streaming(repo, &[safe, &["pull", mode, "--no-edit", "--progress"]].concat(), on_line) {
        Err(e) if super::ops::operation_state(repo)?.is_some() => {
            let _ = e;
            Ok(())
        }
        other => other,
    }
}

pub fn push(repo: &Path, branch: &str, remote: &str, set_upstream: bool, force: bool, tags: bool, on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    let mut args = check_push(repo, remote)?.to_vec();
    args.extend(["push", "--progress"]);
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
