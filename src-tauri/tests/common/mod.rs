#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

pub struct TestRepo {
    pub dir: TempDir,
}

pub fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00")
        .output()
        .expect("git");
    assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// Every repository counts as trusted until `TestRepo::distrust` or `distrust` was called.
pub fn install_trust() {
    git_tools_lib::git::runner::set_trust(|repo| !repo.join(".git/untrusted-by-the-test").exists() && !beside(repo).exists());
}

fn beside(repo: &Path) -> PathBuf {
    repo.with_file_name(format!("{}.untrusted", repo.file_name().unwrap_or_default().to_string_lossy()))
}

/// Also for folders whose `.git` is a file.
pub fn distrust(repo: &Path) {
    std::fs::write(beside(repo), "").unwrap();
}

/// A program at `file` that adds `name` to the file `ran`, then does `then`.
#[cfg(unix)]
pub fn program(file: &Path, ran: &Path, name: &str, then: &str) -> String {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, format!("#!/bin/sh\necho '{name}' >> '{}'\n{then}\n", ran.display())).unwrap();
    std::fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    file.to_str().unwrap().to_string()
}

impl TestRepo {
    pub fn distrust(&self) {
        std::fs::write(self.dir.path().join(".git/untrusted-by-the-test"), "").unwrap();
    }
    pub fn new() -> Self {
        install_trust();
        let dir = TempDir::new().unwrap();
        git_in(dir.path(), &["init", "-q", "-b", "main"]);
        git_in(dir.path(), &["config", "user.name", "Tester"]);
        git_in(dir.path(), &["config", "user.email", "t@example.com"]);
        git_in(dir.path(), &["config", "commit.gpgsign", "false"]);
        TestRepo { dir }
    }
    /// Bare repo usable as a remote.
    pub fn bare() -> Self {
        let dir = TempDir::new().unwrap();
        git_in(dir.path(), &["init", "-q", "--bare", "-b", "main"]);
        TestRepo { dir }
    }
    pub fn path(&self) -> &Path {
        self.dir.path()
    }
    pub fn pathbuf(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }
    pub fn write(&self, rel: &str, content: &str) {
        let p = self.dir.path().join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(p, content).unwrap();
    }
    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(rel)).unwrap()
    }
    pub fn git(&self, args: &[&str]) -> String {
        git_in(self.dir.path(), args)
    }
    pub fn commit_all(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", msg]);
    }
}
