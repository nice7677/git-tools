use super::runner;
use super::types::FileContent;
use crate::error::{GitError, GitResult};
use std::path::{Component, Path};

pub const MAX_SIZE: u64 = 5 * 1024 * 1024;

/// File content at `rev` (`None` = working tree) for diff display.
pub fn file_content(repo: &Path, rev: Option<&str>, path: &str) -> GitResult<FileContent> {
    let rel = Path::new(path);
    if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err(GitError::Other(format!("Invalid path: {path}")));
    }
    let bytes = match rev {
        None => {
            let full = repo.join(rel);
            let meta = match std::fs::metadata(&full) {
                Ok(m) if m.is_file() => m,
                _ => return Ok(FileContent::Missing),
            };
            if meta.len() > MAX_SIZE {
                return Ok(FileContent::TooLarge { size: meta.len() });
            }
            std::fs::read(&full)?
        }
        Some(rev) => {
            runner::plain(&[rev])?;
            let spec = format!("{rev}:{path}");
            let size = match runner::run(repo, &["cat-file", "-s", &spec]) {
                Ok(s) => s.trim().parse::<u64>().unwrap_or(0),
                Err(_) => return Ok(FileContent::Missing),
            };
            if size > MAX_SIZE {
                return Ok(FileContent::TooLarge { size });
            }
            runner::run_bytes(repo, &["cat-file", "blob", &spec])?
        }
    };
    Ok(classify(bytes))
}

fn classify(bytes: Vec<u8>) -> FileContent {
    let head = &bytes[..bytes.len().min(8000)];
    if head.contains(&0) {
        return FileContent::Binary;
    }
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    FileContent::Text { text }
}
