pub mod blame;
pub mod branches;
pub mod commit;
pub mod conflicts;
pub mod content;
pub mod graph;
pub mod history;
pub mod irebase;
pub mod log;
pub mod ops;
pub mod partial;
pub mod remote;
pub mod runner;
pub mod stash;
pub mod status;
pub mod tags;
pub mod types;

use crate::error::{GitError, GitResult};
use std::path::Path;

/// Resolve the repository top-level directory for `path`.
pub fn open_repo(path: &Path) -> GitResult<String> {
    if !path.is_dir() {
        return Err(GitError::Other(format!("{} is not a directory", path.display())));
    }
    match runner::run_unchecked(path, &["rev-parse", "--show-toplevel"]) {
        Ok(top) => Ok(top.trim().to_string()),
        Err(GitError::Command { .. }) => Err(GitError::Other(format!("{} is not a git repository", path.display()))),
        Err(e) => Err(e),
    }
}
