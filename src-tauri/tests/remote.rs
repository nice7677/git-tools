mod common;
use common::{git_in, TestRepo};
use git_tools_lib::git::branches::head_info;
use git_tools_lib::git::remote::*;
use tempfile::TempDir;

fn setup() -> (TestRepo, TestRepo) {
    let remote = TestRepo::bare();
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("init");
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    (r, remote)
}

fn other_clone(remote: &TestRepo) -> TempDir {
    let d = TempDir::new().unwrap();
    git_in(d.path(), &["clone", "-q", remote.path().to_str().unwrap(), "."]);
    git_in(d.path(), &["config", "user.name", "Other"]);
    git_in(d.path(), &["config", "user.email", "o@example.com"]);
    d
}

#[test]
fn push_sets_upstream() {
    let (r, _remote) = setup();
    let mut lines = vec![];
    push(r.path(), "main", "origin", true, false, false, |l, _| lines.push(l.to_string())).unwrap();
    assert_eq!(head_info(r.path()).unwrap().upstream.as_deref(), Some("origin/main"));
    assert!(!lines.is_empty());
}

#[test]
fn outgoing_lists_unpushed() {
    let (r, _remote) = setup();
    // no upstream yet: everything not on a remote is outgoing
    assert_eq!(outgoing_commits(r.path()).unwrap().len(), 1);
    push(r.path(), "main", "origin", true, false, false, |_, _| {}).unwrap();
    assert!(outgoing_commits(r.path()).unwrap().is_empty());
    r.write("a", "2");
    r.commit_all("two");
    r.write("a", "3");
    r.commit_all("three");
    let out = outgoing_commits(r.path()).unwrap();
    assert_eq!(out.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), vec!["three", "two"]);
}

#[test]
fn outgoing_in_empty_repo_is_empty() {
    let r = TestRepo::new();
    assert!(outgoing_commits(r.path()).unwrap().is_empty());
}

#[test]
fn fetch_then_pull_brings_remote_commit() {
    let (r, remote) = setup();
    push(r.path(), "main", "origin", true, false, false, |_, _| {}).unwrap();
    let o = other_clone(&remote);
    std::fs::write(o.path().join("b"), "from other").unwrap();
    git_in(o.path(), &["add", "-A"]);
    git_in(o.path(), &["commit", "-q", "-m", "other"]);
    git_in(o.path(), &["push", "-q"]);
    fetch(r.path(), |_, _| {}).unwrap();
    assert_eq!(head_info(r.path()).unwrap().behind, 1);
    pull(r.path(), false, |_, _| {}).unwrap();
    assert_eq!(r.read("b"), "from other");
}

#[test]
fn push_rejected_returns_error() {
    let (r, remote) = setup();
    push(r.path(), "main", "origin", true, false, false, |_, _| {}).unwrap();
    let o = other_clone(&remote);
    std::fs::write(o.path().join("b"), "x").unwrap();
    git_in(o.path(), &["add", "-A"]);
    git_in(o.path(), &["commit", "-q", "-m", "other"]);
    git_in(o.path(), &["push", "-q"]);
    r.write("a", "local");
    r.commit_all("local");
    let err = push(r.path(), "main", "origin", false, false, false, |_, _| {}).unwrap_err().to_string();
    assert!(err.contains("rejected") || err.contains("fetch first"), "{err}");
}
