//! Three-way content of conflicted files and ways to resolve them.

use super::runner;
use crate::error::{GitError, GitResult};
use serde::Serialize;
use std::path::{Component, Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictVersions {
    /// common ancestor (None when the file was added on both sides)
    pub base: Option<String>,
    /// current branch / rebase target (None when deleted there)
    pub ours: Option<String>,
    /// incoming side (None when deleted there)
    pub theirs: Option<String>,
    /// `git merge-file --diff3` result with conflict markers `<<<<<<< Yours` / `||||||| Base` / `=======` / `>>>>>>> Theirs`
    pub merged: String,
}

fn check_path(path: &str) -> GitResult<()> {
    let rel = Path::new(path);
    if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err(GitError::Other(format!("Invalid path: {path}")));
    }
    Ok(())
}

fn stage(repo: &Path, n: u8, path: &str) -> Option<String> {
    runner::run_bytes(repo, &["cat-file", "blob", &format!(":{n}:{path}")]).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn conflict_versions(repo: &Path, path: &str) -> GitResult<ConflictVersions> {
    check_path(path)?;
    let (base, ours, theirs) = (stage(repo, 1, path), stage(repo, 2, path), stage(repo, 3, path));
    let tmp = std::env::temp_dir().join(format!(
        "git-tools-merge-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    std::fs::create_dir_all(&tmp)?;
    let write = |name: &str, s: &Option<String>| -> std::io::Result<std::path::PathBuf> {
        let p = tmp.join(name);
        std::fs::write(&p, s.as_deref().unwrap_or(""))?;
        Ok(p)
    };
    let result = (|| -> GitResult<String> {
        let (o, b, t) = (write("ours", &ours)?, write("base", &base)?, write("theirs", &theirs)?);
        let out = runner::command(repo)
            .args(["merge-file", "-p", "--diff3", "-L", "Yours", "-L", "Base", "-L", "Theirs"])
            .arg(&o)
            .arg(&b)
            .arg(&t)
            .output()?;
        // exit status = number of conflicts; only a negative status (255) is a failure
        if out.status.code().is_none_or(|c| c == 255) {
            return Err(GitError::Other(String::from_utf8_lossy(&out.stderr).into_owned()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(ConflictVersions { base, ours, theirs, merged: result? })
}

/// Save the resolved content and mark the file resolved.
pub fn resolve_conflict(repo: &Path, path: &str, content: &str) -> GitResult<()> {
    check_path(path)?;
    std::fs::write(repo.join(path), content)?;
    runner::run(repo, &["add", "--", &runner::literal(path)]).map(|_| ())
}

/// Resolve files by taking one side entirely ("ours" or "theirs"); a side that deleted the file deletes it.
pub fn accept_side(repo: &Path, paths: &[String], side: &str) -> GitResult<()> {
    let n = match side {
        "ours" => 2,
        "theirs" => 3,
        _ => return Err(GitError::Other(format!("Unknown side: {side}"))),
    };
    for p in paths {
        check_path(p)?;
        let spec = runner::literal(p);
        if stage(repo, n, p).is_some() {
            runner::run(repo, &["checkout", &format!("--{side}"), "--", &spec])?;
            runner::run(repo, &["add", "--", &spec])?;
        } else {
            runner::run(repo, &["rm", "-q", "--ignore-unmatch", "--", &spec])?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SideStatus { Modified, Added, Deleted }

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictSides { pub path: String, pub ours: SideStatus, pub theirs: SideStatus }

/// What each side did to every conflicted file (from the unmerged `XY` code of `git status`).
pub fn conflict_sides(repo: &Path) -> GitResult<Vec<ConflictSides>> {
    let raw = runner::run_bytes(repo, &["status", "--porcelain=v2", "-z"])?;
    let side = |c: u8| match c {
        b'A' => SideStatus::Added,
        b'D' => SideStatus::Deleted,
        _ => SideStatus::Modified,
    };
    let mut out = Vec::new();
    for e in raw.split(|&b| b == 0) {
        let e = String::from_utf8_lossy(e);
        if !e.starts_with("u ") {
            continue;
        }
        let f: Vec<&str> = e.splitn(11, ' ').collect();
        if f.len() < 11 {
            continue;
        }
        let xy = f[1].as_bytes();
        out.push(ConflictSides { path: f[10].to_string(), ours: side(xy[0]), theirs: side(xy[1]) });
    }
    Ok(out)
}
