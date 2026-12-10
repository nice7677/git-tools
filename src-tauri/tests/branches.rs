mod common;
use common::TestRepo;
use git_diff_tools_lib::git::branches::*;
use git_diff_tools_lib::git::status::status;
use git_diff_tools_lib::git::types::ChangeKind;

fn with_remote() -> (TestRepo, TestRepo) {
    let remote = TestRepo::bare();
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("init");
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.git(&["push", "-q", "-u", "origin", "main"]);
    (r, remote)
}

#[test]
fn list_local_and_remote_with_ahead_behind() {
    let (r, _remote) = with_remote();
    r.write("a", "2");
    r.commit_all("c2");
    r.write("a", "3");
    r.commit_all("c3");
    r.git(&["branch", "feature/x"]);
    let b = list_branches(r.path()).unwrap();
    let main = b.iter().find(|b| b.name == "main" && !b.is_remote).unwrap();
    assert!(main.is_current);
    assert_eq!(main.ahead, 2);
    assert_eq!(main.behind, 0);
    assert_eq!(main.upstream.as_deref(), Some("origin/main"));
    assert!(b.iter().any(|b| b.name == "feature/x" && !b.is_remote && !b.is_current));
    assert!(b.iter().any(|b| b.name == "origin/main" && b.is_remote));
    assert!(!b.iter().any(|b| b.name.ends_with("/HEAD")));
    let h = head_info(r.path()).unwrap();
    assert_eq!(h.branch.as_deref(), Some("main"));
    assert_eq!((h.ahead, h.behind), (2, 0));
    assert_eq!(h.upstream.as_deref(), Some("origin/main"));
}

#[test]
fn head_info_detached() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    let h = r.git(&["rev-parse", "--short", "HEAD"]).trim().to_string();
    r.git(&["checkout", "-q", "--detach", "HEAD"]);
    let info = head_info(r.path()).unwrap();
    assert_eq!(info.branch, None);
    assert_eq!(info.detached_hash.as_deref(), Some(h.as_str()));
    assert!(info.has_commits);
}

#[test]
fn head_info_empty_repo() {
    let r = TestRepo::new();
    let info = head_info(r.path()).unwrap();
    assert_eq!(info.branch.as_deref(), Some("main"));
    assert!(!info.has_commits);
    assert!(list_branches(r.path()).unwrap().is_empty());
}

#[test]
fn create_checkout_rename_delete() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    create_branch(r.path(), "feat", None, true).unwrap();
    assert_eq!(head_info(r.path()).unwrap().branch.as_deref(), Some("feat"));
    create_branch(r.path(), "other", Some("main"), false).unwrap();
    assert_eq!(head_info(r.path()).unwrap().branch.as_deref(), Some("feat"));
    rename_branch(r.path(), "other", "renamed").unwrap();
    checkout(r.path(), "main", false).unwrap();
    delete_branch(r.path(), "renamed", false).unwrap();
    let names: Vec<String> = list_branches(r.path()).unwrap().into_iter().map(|b| b.name).collect();
    assert_eq!(names, vec!["feat", "main"]);
}

#[test]
fn checkout_remote_creates_tracking_branch() {
    let (r, remote) = with_remote();
    r.git(&["checkout", "-q", "-b", "dev"]);
    r.write("d", "d");
    r.commit_all("dev");
    r.git(&["push", "-q", "origin", "dev"]);
    r.git(&["checkout", "-q", "main"]);
    r.git(&["branch", "-D", "dev"]);
    checkout(r.path(), "origin/dev", true).unwrap();
    let h = head_info(r.path()).unwrap();
    assert_eq!(h.branch.as_deref(), Some("dev"));
    assert_eq!(h.upstream.as_deref(), Some("origin/dev"));
    // second time: local exists, just switch
    checkout(r.path(), "main", false).unwrap();
    checkout(r.path(), "origin/dev", true).unwrap();
    assert_eq!(head_info(r.path()).unwrap().branch.as_deref(), Some("dev"));
    drop(remote);
}

#[test]
fn delete_unmerged_requires_force() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    create_branch(r.path(), "wip", None, true).unwrap();
    r.write("a", "2");
    r.commit_all("wip");
    checkout(r.path(), "main", false).unwrap();
    assert!(delete_branch(r.path(), "wip", false).is_err());
    delete_branch(r.path(), "wip", true).unwrap();
}

#[test]
fn merge_conflict_returns_ok() {
    let r = TestRepo::new();
    r.write("f", "base\n");
    r.commit_all("base");
    create_branch(r.path(), "feat", None, true).unwrap();
    r.write("f", "feat\n");
    r.commit_all("feat");
    checkout(r.path(), "main", false).unwrap();
    r.write("f", "main\n");
    r.commit_all("main");
    let out = merge_into_current(r.path(), "feat").unwrap();
    assert!(out.contains("CONFLICT"), "{out}");
    assert_eq!(status(r.path()).unwrap()[0].kind, ChangeKind::Conflicted);
}

#[test]
fn merge_unknown_branch_is_error() {
    let r = TestRepo::new();
    r.write("f", "base\n");
    r.commit_all("base");
    assert!(merge_into_current(r.path(), "nope").is_err());
}
