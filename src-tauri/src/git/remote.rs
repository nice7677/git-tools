use super::branches::remotes;
use super::commit::has_head;
use super::log::{parse_log, FORMAT};
use super::runner;
use super::types::CommitInfo;
use crate::error::{GitError, GitResult};
use std::path::{Component, Path, PathBuf};

/// For git, when no address in use is a folder on this computer: should one turn up after all, it is refused.
const NO_FOLDERS: &[&str] = &["-c", "protocol.file.allow=never"];

/// Git's settings for a repository, in order.
struct Settings(Vec<(String, Option<String>)>);

impl Settings {
    /// `Err` for an address with a line break: it would look like several further on.
    fn read(repo: &Path) -> GitResult<Self> {
        let raw = runner::run_unchecked(repo, &["config", "--list", "-z"])?;
        let all: Vec<_> = raw
            .split('\0')
            .filter(|e| !e.is_empty())
            .map(|e| e.split_once('\n').map_or((e.to_string(), None), |(k, v)| (k.to_string(), Some(v.to_string()))))
            .collect();
        match all.iter().find(|(k, v)| is_address(k) && v.as_ref().is_some_and(|v| v.contains('\n'))) {
            Some((key, _)) => Err(GitError::Other(format!(
                "The setting “{key}” is an address with a line break in it. Nothing was done. Correct it in a terminal: git config --edit"
            ))),
            None => Ok(Settings(all)),
        }
    }

    /// Is a switch on? In doubt, yes.
    fn on(&self, key: &str) -> bool {
        self.0.iter().rfind(|(k, _)| k == key).is_some_and(|(_, v)| !matches!(v.as_deref().map(str::to_lowercase).as_deref(), Some("false" | "no" | "off" | "0" | "")))
    }

    /// Does a push go on into submodules?
    fn pushes_submodules(&self) -> bool {
        self.0.iter().any(|(k, v)| k == "push.recursesubmodules" && !matches!(v.as_deref().map(str::to_lowercase).as_deref(), Some("false" | "no" | "off" | "0" | "check")))
            || self.on("submodule.recurse")
    }
}

/// The address of a remote after `insteadOf` and the like, with the name to call it by.
struct Address {
    remote: String,
    address: String,
}

/// What a check found out.
struct Checked {
    /// to put before the command
    before: &'static [&'static str],
    /// a submodule has a remote that must not be used
    keep_out: bool,
}

/// Checks the remotes that a fetch (of all of them) or a pull uses.
fn check_fetch(repo: &Path, all: bool) -> GitResult<Checked> {
    runner::require_trust(repo)?;
    let used = used_to_fetch(repo, all)?;
    let own_roots = roots(repo)?;
    refuse_inside(repo, &own_roots, &used, true)?;
    let mut folders = used.iter().any(|a| is_folder(&a.address));
    let mut keep_out = false;
    for sub in submodules(repo)? {
        // git hands these names on to itself
        no_options(&sub)?;
        let checked = used_to_fetch(&sub, true).and_then(|used| {
            refuse_inside(&sub, &[own_roots.clone(), roots(&sub)?].concat(), &used, true)?;
            Ok(used.iter().any(|a| is_folder(&a.address)))
        });
        match checked {
            Ok(f) => folders |= f,
            Err(_) => keep_out = true,
        }
    }
    Ok(Checked { before: if folders { &[] } else { NO_FOLDERS }, keep_out })
}

/// The same for a push to `remote`. Returns what to put before the command.
pub(super) fn check_push(repo: &Path, remote: &str) -> GitResult<&'static [&'static str]> {
    runner::require_trust(repo)?;
    runner::plain_remote(&[remote])?;
    let settings = Settings::read(repo)?;
    let used = addresses(repo, remote, true)?;
    let own_roots = roots(repo)?;
    refuse_inside(repo, &own_roots, &used, false)?;
    let mut folders = used.iter().any(|a| is_folder(&a.address));
    if settings.pushes_submodules() {
        for sub in submodules(repo)? {
            no_options(&sub)?;
            Settings::read(&sub)?;
            let roots = [own_roots.clone(), roots(&sub)?].concat();
            for name in names(&sub)? {
                let used = addresses(&sub, &name, true)?;
                refuse_inside(&sub, &roots, &used, false)?;
                folders |= used.iter().any(|a| is_folder(&a.address));
            }
        }
    }
    Ok(if folders { &[] } else { NO_FOLDERS })
}

/// Not `remotes`, which trims: these are the names git itself will use.
fn names(repo: &Path) -> GitResult<Vec<String>> {
    Ok(lines(&runner::run_unchecked(repo, &["remote"])?).collect())
}

fn used_to_fetch(repo: &Path, all: bool) -> GitResult<Vec<Address>> {
    let settings = Settings::read(repo)?;
    let mut found = Vec::new();
    let names = names(repo)?;
    if all || settings.on("fetch.all") {
        runner::plain_remote(&names.iter().map(String::as_str).collect::<Vec<_>>())?;
        for n in &names {
            found.extend(addresses(repo, n, false)?);
        }
    } else if let Ok(a) = runner::run_unchecked(repo, &["ls-remote", "--get-url"]) {
        // the remote of the current branch, which may be an address itself, or one that `git remote` does not list
        let remote = remote_of_branch(repo, &settings, &names);
        found.extend(lines(&a).map(|a| Address { remote: remote.clone().unwrap_or_else(|| a.clone()), address: a }));
    }
    // git gives the name for the address when there is none
    match found.iter().find(|a| a.address == a.remote && names.contains(&a.remote) && !repo.join(&a.address).exists()) {
        Some(a) => Err(GitError::Other(format!("The remote “{}” has no address. Nothing was done. Set one in a terminal: git config 'remote.{0}.url' <address>", a.remote))),
        None => Ok(found),
    }
}

/// What git uses when no remote is named: that of the branch, else the only one, else `origin`.
fn remote_of_branch(repo: &Path, settings: &Settings, names: &[String]) -> Option<String> {
    let branch = runner::run_unchecked(repo, &["symbolic-ref", "-q", "--short", "HEAD"]).unwrap_or_default();
    let key = format!("branch.{}.remote", branch.trim_end_matches(['\r', '\n']));
    let of_branch = settings.0.iter().rfind(|(k, _)| *k == key).and_then(|(_, v)| v.clone());
    of_branch.or_else(|| match names {
        [only] => Some(only.clone()),
        _ => names.iter().find(|n| *n == "origin").cloned(),
    })
}

fn lines(s: &str) -> impl Iterator<Item = String> {
    s.split('\n').filter(|l| !l.is_empty()).map(String::from)
}

/// Where `remote` leads. A name that is not configured is an address itself.
fn addresses(repo: &Path, remote: &str, push: bool) -> GitResult<Vec<Address>> {
    let args: &[&str] = if push { &["remote", "get-url", "--push", "--all", remote] } else { &["remote", "get-url", "--all", remote] };
    let raw = match runner::run_unchecked(repo, args) {
        Ok(raw) => raw,
        Err(_) => runner::run_unchecked(repo, &["ls-remote", "--get-url", "--", remote])?,
    };
    Ok(lines(&raw).map(|address| Address { remote: remote.to_string(), address }).collect())
}

/// Names in the settings of a submodule that git, calling itself there, would take for options.
fn no_options(sub: &Path) -> GitResult<()> {
    let of_branches = Settings::read(sub)?.0.into_iter().filter(|(k, _)| k.starts_with("branch.") && k.ends_with(".remote")).filter_map(|(_, v)| v);
    let all: Vec<String> = names(sub)?.into_iter().chain(of_branches).collect();
    match all.iter().find(|n| n.starts_with('-')) {
        Some(n) => Err(GitError::Other(format!(
            "A remote of the submodule {} is called “{n}”. It begins with a dash, so Git would take it for an option. Nothing was done. Give it another name in a terminal, in that folder: git config --edit",
            sub.display()
        ))),
        None => Ok(()),
    }
}

/// The submodules that are checked out, with theirs.
fn submodules(repo: &Path) -> GitResult<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = vec![];
    let mut seen = vec![repo.canonicalize()?];
    let mut next = vec![repo.to_path_buf()];
    while let Some(at) = next.pop() {
        for entry in runner::run_unchecked(&at, &["ls-files", "-s", "-z"])?.split('\0') {
            let Some(path) = entry.strip_prefix("160000 ").and_then(|e| e.split_once('\t')).map(|(_, p)| at.join(p)) else { continue };
            if !path.join(".git").exists() {
                continue;
            }
            let real = path.canonicalize()?;
            if seen.contains(&real) {
                // a file in conflict is listed more than once
                if found.contains(&path) {
                    continue;
                }
                return Err(GitError::Other(format!("The submodule {} leads back to a folder it is in. Git would go round in circles, so nothing was done. Remove that submodule first.", path.display())));
            }
            seen.push(real);
            found.push(path.clone());
            next.push(path);
        }
    }
    Ok(found)
}

/// For a remote that is a folder, git runs its other half right here, with the hooks of that folder. One inside a
/// repository can have come along with it, so it is not used; any other folder is the user's own. Reading from `.`, the
/// repository itself, is what a branch does that tracks a local one.
fn refuse_inside(repo: &Path, roots: &[PathBuf], used: &[Address], reads: bool) -> GitResult<()> {
    let Some(Address { remote, address }) = used.iter().find(|a| is_folder(&a.address) && !(reads && a.address == ".") && leads_inside(repo, roots, &a.address)) else {
        return Ok(());
    };
    Err(GitError::Other(format!(
        "The remote “{remote}” is a folder inside this repository or another one ({address}). Git would run the hooks in it, so nothing was done. If the folder is your own, move it out of the repository and set the new address in a terminal, in the folder {}: {}",
        repo.display(),
        new_address(repo, remote, reads)
    )))
}

/// The command that gives `remote` another address.
fn new_address(repo: &Path, remote: &str, reads: bool) -> String {
    let has = |key: String| runner::run_unchecked(repo, &["config", "--get-all", &key]).is_ok();
    let name = quoted(remote);
    if !reads && has(format!("remote.{remote}.pushurl")) {
        format!("git remote set-url --push {name} <new address>")
    } else if has(format!("remote.{remote}.url")) {
        format!("git remote set-url {name} <new address>")
    } else {
        // the branch names the folder itself, or a remote from a file of its own
        "git config \"branch.$(git branch --show-current).remote\" <new address>".into()
    }
}

/// For a shell.
fn quoted(name: &str) -> String {
    format!("'{}'", name.replace('\'', r"'\''"))
}

/// Is the value of this setting (section and name in small letters, as `config --list` prints them) an address or a part
/// of one? Others may contain line breaks: git ends every description of a branch with one.
fn is_address(key: &str) -> bool {
    let (Some((section, _)), Some((_, name))) = (key.split_once('.'), key.rsplit_once('.')) else { return false };
    matches!((section, name), ("remote", "url" | "pushurl") | ("url", "insteadof" | "pushinsteadof") | ("branch", "remote" | "pushremote"))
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
    let common = repo.join(runner::run_unchecked(repo, &["rev-parse", "--git-common-dir"])?.trim_end_matches(['\r', '\n']));
    // of a linked worktree: the main one
    if common.file_name().is_some_and(|n| n == ".git")
        && let Some(main) = common.parent()
    {
        roots.push(main.to_path_buf());
    }
    roots.push(common);
    let outer = runner::run_unchecked(repo, &["rev-parse", "--show-superproject-working-tree"])?;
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
    let mut real_paths: Vec<PathBuf> = paths
        .iter()
        .flat_map(|p| ["", ".git", "/.git"].map(|end| repo.join(format!("{p}{end}"))))
        .flat_map(|p| [real(&p), without_dots(&p), real(&without_dots(&p))])
        .collect();
    // by number instead of name: nobody can tell what is around it
    if cfg!(target_os = "macos") && real_paths.iter().any(|p| p.starts_with("/.vol")) {
        return true;
    }
    real_paths.sort();
    real_paths.dedup();
    real_paths.iter().any(|p| p.ancestors().any(|a| roots.iter().any(|r| same(a, r))) || came_along(p))
}

/// Is there anything at `path` that belongs to the files of a repository around it, whichever that is? Where the
/// repositories lie to each other (submodules, worktrees, one cloned into the other or next to it) does not matter then.
fn came_along(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    path.ancestors().skip(1).filter(|outer| outer.join(".git").exists()).any(|outer| {
        let Ok(rest) = path.strip_prefix(outer) else { return true };
        let spec = format!(":(literal,icase){}", rest.to_string_lossy());
        // the name as it is on the disk, and as git writes it on a Mac
        // before the first checkout is complete, the index can be empty
        if runner::run_unchecked(outer, &["ls-tree", "HEAD", "--", &rest.to_string_lossy()]).is_ok_and(|f| !f.is_empty() && !f.starts_with("160000 ")) {
            return true;
        }
        ["false", "true"].iter().any(|pre| {
            let pre = format!("core.precomposeunicode={pre}");
            match runner::run_unchecked(outer, &["-c", &pre, "ls-files", "-s", "-z", "--", &spec]) {
                // a submodule itself is a repository with settings of its own making
                Ok(files) => files.split('\0').any(|f| !f.is_empty() && !f.starts_with("160000 ")),
                Err(_) => true,
            }
        })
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

const KEPT_OUT: &str = "Submodules were not fetched: the remote of one of them cannot be used. Open that submodule and fetch there to see why.";

pub fn fetch(repo: &Path, mut on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let Checked { before, keep_out } = check_fetch(repo, true)?;
    let mut args = [before, &["fetch", "--all", "--prune", "--progress"]].concat();
    if keep_out {
        on_line(KEPT_OUT, true);
        args.push("--no-recurse-submodules");
    }
    runner::run_streaming(repo, &args, on_line)
}

/// Update Project: pull the current branch's upstream by merge or rebase.
/// Stopping on conflicts is not an error — the operation state shows them.
pub fn pull(repo: &Path, rebase: bool, mut on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    super::ops::ensure_no_operation(repo)?;
    let Checked { before, keep_out } = check_fetch(repo, false)?;
    let mode = if rebase { "--rebase" } else { "--no-rebase" };
    let mut args = [before, &["pull", mode, "--no-edit", "--progress"]].concat();
    if keep_out {
        on_line(KEPT_OUT, true);
        args.push("--no-recurse-submodules");
    }
    match runner::run_streaming(repo, &args, on_line) {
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
