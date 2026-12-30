//! Three-way content of conflicted files and ways to resolve them.

use super::runner;
use crate::encoding::{self, Encoding, BOM};
use crate::error::{GitError, GitResult};
use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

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

/// The link in the way of `path`: the file itself, or a folder above it. A disk that takes upper and lower case for the same
/// can have one there although `path` belongs to the repository. What is behind a link is never touched, wherever it leads.
pub(super) fn link_in(repo: &Path, path: &str) -> Option<String> {
    let mut at = PathBuf::new();
    Path::new(path).components().find_map(|c| {
        at.push(c);
        repo.join(&at).is_symlink().then(|| at.to_string_lossy().into_owned())
    })
}

/// Is a folder above `path` a link?
fn parent_link(repo: &Path, path: &str) -> bool {
    Path::new(path).parent().is_some_and(|folder| link_in(repo, &folder.to_string_lossy()).is_some())
}

fn stage(repo: &Path, n: u8, path: &str) -> Option<Vec<u8>> {
    runner::run_bytes(repo, &["cat-file", "blob", &format!(":{n}:{path}")]).ok()
}

/// What the index has of a file in conflict: mode and stage (1 base, 2 ours, 3 theirs). Empty when it is not in conflict.
fn unmerged(repo: &Path, path: &str) -> GitResult<Vec<(String, u8)>> {
    let raw = runner::run(repo, &["ls-files", "-u", "-z", "--", &runner::literal(path)])?;
    Ok(raw.split('\0').filter_map(|e| {
        let (info, name) = e.split_once('\t')?;
        let mut info = info.split(' ');
        let (mode, stage) = (info.next()?, info.nth(1)?);
        // for a folder git lists what is in it
        (name == path).then(|| Some((mode.to_string(), stage.parse().ok()?)))?
    }).collect())
}

/// Held while a conflict is resolved, so that a second answer sees what the first one did.
static RESOLVING: Mutex<()> = Mutex::new(());

/// The three versions of a conflicted file as text.
struct Sides {
    /// base, ours, theirs; without byte-order marks
    text: [Option<String>; 3],
    /// how the file is written on the disk
    encoding: Encoding,
    bom: bool,
}

/// `Err` when the file cannot be merged as text, or saving it could damage it.
fn sides(repo: &Path, path: &str) -> GitResult<Sides> {
    let cannot = |why: &str| GitError::Other(format!("{path} {why} Accept one side, or merge it in another program. Nothing was saved."));
    let entries = unmerged(repo, path)?;
    if entries.is_empty() {
        return Err(GitError::Other(format!("{path} is not in conflict any more. Nothing was saved.")));
    }
    if let Some(link) = link_in(repo, path) {
        let what = if link == path { "is a link to another place on the disk.".into() } else { format!("cannot be saved: {link}, which it is in, is a link to another place on the disk.") };
        return Err(cannot(&what));
    }
    // in the index a link is a file with its target as text
    if entries.iter().any(|(mode, _)| mode == "120000") {
        return Err(cannot("is a link to another file on at least one side."));
    }
    if entries.iter().any(|(mode, _)| mode == "160000") {
        return Err(cannot("is a submodule."));
    }
    let raw = [stage(repo, 1, path), stage(repo, 2, path), stage(repo, 3, path)];
    let has_bom = |n: usize| raw[n].as_ref().map(|b| b.starts_with(BOM));
    let bom = has_bom(1).or(has_bom(2)).unwrap_or(false);
    let bodies = raw.each_ref().map(|r| r.as_ref().map(|b| b.strip_prefix(BOM).unwrap_or(b)));
    let present: Vec<&[u8]> = bodies.iter().flatten().copied().collect();
    let Some(stored) = encoding::certain(&present) else {
        return Err(cannot("has a text encoding that git-tools does not know for certain, or its sides have different ones."));
    };
    // with this attribute git keeps UTF-8 and writes the file in another encoding
    let attr = runner::run(repo, &["check-attr", "-z", "working-tree-encoding", "--", path])?;
    let encoding = match attr.split('\0').nth(2).unwrap_or("unspecified") {
        "unspecified" | "unset" | "set" | "" => stored,
        name => match Encoding::by_name(name) {
            Some(e) if stored == Encoding::Utf8 => e,
            _ => return Err(cannot(&format!("has the text encoding {name}, which git-tools cannot write."))),
        },
    };
    let text = bodies.map(|b| b.and_then(|b| stored.decode(b)));
    Ok(Sides { text, encoding, bom })
}

pub fn conflict_versions(repo: &Path, path: &str) -> GitResult<ConflictVersions> {
    check_path(path)?;
    let [base, ours, theirs] = sides(repo, path)?.text;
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
        let out = runner::command(repo, &["merge-file", "-p", "--diff3", "-L", "Yours", "-L", "Base", "-L", "Theirs"])?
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

/// Save the resolved content in the encoding of the file and mark it resolved.
pub fn resolve_conflict(repo: &Path, path: &str, content: &str) -> GitResult<()> {
    runner::require_trust(repo)?;
    check_path(path)?;
    let _one = RESOLVING.lock().unwrap_or_else(|e| e.into_inner());
    let Sides { encoding, bom, .. } = sides(repo, path)?;
    let body = encoding
        .encode(content)
        .map_err(|c| GitError::Other(format!("“{c}” cannot be written in {}, the text encoding of {path}. Nothing was saved.", encoding.name())))?;
    let mark = if bom { BOM } else { &[] };
    std::fs::write(repo.join(path), [mark, &body].concat())?;
    runner::run(repo, &["add", "--", &runner::literal(path)]).map(|_| ())
}

/// Resolve files by taking one side entirely ("ours" or "theirs"); a side that deleted the file deletes it.
/// Files that are not in conflict any more are left as they are; returns which.
pub fn accept_side(repo: &Path, paths: &[String], side: &str) -> GitResult<Vec<String>> {
    runner::require_trust(repo)?;
    let n = match side {
        "ours" => 2,
        "theirs" => 3,
        _ => return Err(GitError::Other(format!("Unknown side: {side}"))),
    };
    let _one = RESOLVING.lock().unwrap_or_else(|e| e.into_inner());
    let mut left = Vec::new();
    for p in paths {
        check_path(p)?;
        let spec = runner::literal(p);
        let entries = unmerged(repo, p)?;
        if entries.is_empty() {
            left.push(p.clone());
        } else if entries.iter().any(|(_, stage)| *stage == n) {
            runner::run(repo, &["checkout", &format!("--{side}"), "--", &spec])?;
            runner::run(repo, &["add", "--", &spec])?;
        } else {
            // git itself would follow a link above the file, and delete what is there
            let index_only: &[&str] = if parent_link(repo, p) { &["--cached"] } else { &[] };
            runner::run(repo, &[&["rm", "-q", "--ignore-unmatch"][..], index_only, &["--", &spec]].concat())?;
        }
    }
    Ok(left)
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
