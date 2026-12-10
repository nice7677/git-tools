use serde::{Serialize, Serializer};

#[derive(Debug)]
pub enum GitError {
    /// git exited non-zero
    Command { args: String, code: i32, stderr: String },
    /// git could not be started, or I/O failure
    Io(String),
    /// anything else (parse errors, invalid input)
    Other(String),
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitError::Command { stderr, code, args } => {
                let msg = stderr.trim();
                if msg.is_empty() { write!(f, "git {} failed (exit {})", args, code) } else { write!(f, "{}", msg) }
            }
            GitError::Io(s) | GitError::Other(s) => write!(f, "{}", s),
        }
    }
}

impl std::error::Error for GitError {}

impl From<std::io::Error> for GitError {
    fn from(e: std::io::Error) -> Self { GitError::Io(e.to_string()) }
}

impl Serialize for GitError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&self.to_string()) }
}

pub type GitResult<T> = std::result::Result<T, GitError>;
