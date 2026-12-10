use super::runner;
use super::types::{ChangeKind, FileChange};
use crate::error::GitResult;
use std::path::Path;

/// Working tree changes (staged + unstaged merged, as IntelliJ shows them), sorted by path.
pub fn status(repo: &Path) -> GitResult<Vec<FileChange>> {
    let raw = runner::run_bytes(repo, &["status", "--porcelain=v2", "-z", "--untracked-files=all"])?;
    Ok(parse_porcelain_v2(&raw))
}

pub fn parse_porcelain_v2(raw: &[u8]) -> Vec<FileChange> {
    let mut out = Vec::new();
    let mut entries = raw.split(|&b| b == 0).map(|e| String::from_utf8_lossy(e).into_owned());
    while let Some(e) = entries.next() {
        if e.is_empty() {
            continue;
        }
        let tag = &e[..1];
        match tag {
            "1" => {
                let f: Vec<&str> = e.splitn(9, ' ').collect();
                if f.len() < 9 {
                    continue;
                }
                let xy = f[1].as_bytes();
                let kind = if xy[0] == b'A' {
                    ChangeKind::Added
                } else if xy[0] == b'D' || xy[1] == b'D' {
                    ChangeKind::Deleted
                } else {
                    ChangeKind::Modified
                };
                out.push(FileChange { path: f[8].to_string(), orig_path: None, kind });
            }
            "2" => {
                let f: Vec<&str> = e.splitn(10, ' ').collect();
                let orig = entries.next();
                if f.len() < 10 {
                    continue;
                }
                let kind = if f[1].starts_with('C') { ChangeKind::Added } else { ChangeKind::Renamed };
                let orig_path = if kind == ChangeKind::Renamed { orig } else { None };
                out.push(FileChange { path: f[9].to_string(), orig_path, kind });
            }
            "u" => {
                let f: Vec<&str> = e.splitn(11, ' ').collect();
                if f.len() < 11 {
                    continue;
                }
                out.push(FileChange { path: f[10].to_string(), orig_path: None, kind: ChangeKind::Conflicted });
            }
            "?" => {
                out.push(FileChange { path: e[2..].to_string(), orig_path: None, kind: ChangeKind::Unversioned });
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}
