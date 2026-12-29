use super::commit::has_head;
use super::runner;
use super::types::{ChangeKind, CommitInfo, FileChange, LogFilter, RefKind, RefLabel};
use crate::error::{GitError, GitResult};
use std::path::Path;

pub const FORMAT: &str = "--format=%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%s%x1f%b%x1e";

/// Load the whole (filtered) history in topological order.
pub fn load_log(repo: &Path, filter: &LogFilter) -> GitResult<Vec<CommitInfo>> {
    runner::plain(&[filter.branch.as_deref().unwrap_or_default().trim()])?;
    if !has_head(repo) && runner::run(repo, &["for-each-ref", "--count=1", "refs/"])?.trim().is_empty() {
        return Ok(vec![]);
    }
    let remotes: Vec<String> = runner::run(repo, &["remote"])?.lines().map(|s| s.to_string()).collect();
    let mut args: Vec<String> = vec!["log".into(), "--topo-order".into(), FORMAT.into()];
    if let Some(t) = filter.text.as_ref().filter(|t| !t.trim().is_empty()) {
        args.push("--regexp-ignore-case".into());
        args.push("--fixed-strings".into());
        args.push(format!("--grep={}", t.trim()));
    }
    if let Some(a) = filter.author.as_ref().filter(|a| !a.trim().is_empty()) {
        args.push(format!("--author={}", a.trim()));
    }
    match filter.branch.as_ref().filter(|b| !b.trim().is_empty()) {
        Some(b) => {
            args.push(b.trim().to_string());
        }
        None => {
            args.extend(["--branches", "--remotes", "--tags"].map(String::from));
            if has_head(repo) {
                args.push("HEAD".into());
            }
        }
    }
    args.push("--".into());
    let argv: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let raw = runner::run(repo, &argv)?;
    Ok(parse_log(&raw, &remotes))
}

pub fn parse_log(raw: &str, remotes: &[String]) -> Vec<CommitInfo> {
    raw.split('\x1e')
        .filter_map(|rec| {
            let rec = rec.trim_start_matches('\n');
            if rec.is_empty() {
                return None;
            }
            let f: Vec<&str> = rec.splitn(9, '\x1f').collect();
            if f.len() < 9 {
                return None;
            }
            Some(CommitInfo {
                hash: f[0].into(),
                short_hash: f[1].into(),
                parents: f[2].split_whitespace().map(String::from).collect(),
                author_name: f[3].into(),
                author_email: f[4].into(),
                author_time: f[5].parse().unwrap_or(0),
                refs: parse_refs(f[6], remotes),
                subject: f[7].into(),
                body: f[8].trim_end().into(),
            })
        })
        .collect()
}

fn parse_refs(d: &str, remotes: &[String]) -> Vec<RefLabel> {
    let mut out = Vec::new();
    for part in d.split(", ").map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(b) = part.strip_prefix("HEAD -> ") {
            out.push(RefLabel { name: b.into(), kind: RefKind::Head });
        } else if part == "HEAD" {
            out.push(RefLabel { name: "HEAD".into(), kind: RefKind::Head });
        } else if let Some(t) = part.strip_prefix("tag: ") {
            out.push(RefLabel { name: t.into(), kind: RefKind::Tag });
        } else if remotes.iter().any(|r| part.starts_with(&format!("{r}/"))) {
            if !part.ends_with("/HEAD") {
                out.push(RefLabel { name: part.into(), kind: RefKind::RemoteBranch });
            }
        } else {
            out.push(RefLabel { name: part.into(), kind: RefKind::LocalBranch });
        }
    }
    out
}

/// Files changed by a commit (vs its first parent; root commits list everything as added).
pub fn changed_files(repo: &Path, hash: &str) -> GitResult<Vec<FileChange>> {
    runner::plain(&[hash])?;
    let parents = runner::run(repo, &["rev-list", "--parents", "-n", "1", hash])?;
    let n_parents = parents.split_whitespace().count().saturating_sub(1);
    let raw = if n_parents == 0 {
        runner::run_bytes(repo, &["diff-tree", "--no-commit-id", "-r", "-M", "--name-status", "-z", "--root", hash])?
    } else {
        let p1 = format!("{hash}^1");
        runner::run_bytes(repo, &["diff", "-M", "--name-status", "-z", &p1, hash])?
    };
    Ok(parse_name_status(&raw))
}

pub fn parse_name_status(raw: &[u8]) -> Vec<FileChange> {
    let parts: Vec<String> = raw.split(|&b| b == 0).map(|p| String::from_utf8_lossy(p).into_owned()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let st = &parts[i];
        if st.is_empty() {
            i += 1;
            continue;
        }
        let code = st.as_bytes()[0];
        if (code == b'R' || code == b'C') && i + 2 < parts.len() {
            let kind = if code == b'R' { ChangeKind::Renamed } else { ChangeKind::Added };
            out.push(FileChange { path: parts[i + 2].clone(), orig_path: if code == b'R' { Some(parts[i + 1].clone()) } else { None }, kind });
            i += 3;
        } else if i + 1 < parts.len() {
            let kind = match code {
                b'A' => ChangeKind::Added,
                b'D' => ChangeKind::Deleted,
                b'U' => ChangeKind::Conflicted,
                _ => ChangeKind::Modified,
            };
            out.push(FileChange { path: parts[i + 1].clone(), orig_path: None, kind });
            i += 2;
        } else {
            break;
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn reset(repo: &Path, hash: &str, mode: &str) -> GitResult<()> {
    runner::plain(&[hash])?;
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        "keep" => "--keep",
        _ => return Err(GitError::Other(format!("Unknown reset mode: {mode}"))),
    };
    runner::run(repo, &["reset", "-q", flag, hash]).map(|_| ())
}

pub fn checkout_revision(repo: &Path, hash: &str) -> GitResult<()> {
    runner::plain(&[hash])?;
    runner::run(repo, &["checkout", "-q", "--detach", hash]).map(|_| ())
}
