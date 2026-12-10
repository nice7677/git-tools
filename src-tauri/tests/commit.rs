mod common;
use common::TestRepo;
use git_diff_tools_lib::git::commit::*;
use git_diff_tools_lib::git::status::status;
use git_diff_tools_lib::git::types::{ChangeKind, FileChange};

fn files_in_head(r: &TestRepo) -> Vec<String> {
    r.git(&["-c", "core.quotepath=false", "show", "--name-only", "--format=", "HEAD"]).lines().map(String::from).collect()
}
fn change(s: &[FileChange], p: &str) -> FileChange {
    s.iter().find(|c| c.path == p).cloned().unwrap()
}

#[test]
fn commit_only_selected_files() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.write("b.txt", "b\n");
    r.commit_all("init");
    r.write("a.txt", "a2\n");
    r.write("b.txt", "b2\n");
    r.git(&["add", "b.txt"]);
    commit(r.path(), "only a", &["a.txt".into()], false).unwrap();
    assert_eq!(files_in_head(&r), vec!["a.txt"]);
    // b's staged state is preserved
    assert_eq!(r.git(&["diff", "--cached", "--name-only"]).trim(), "b.txt");
}

#[test]
fn commit_unversioned_with_korean_name() {
    let r = TestRepo::new();
    r.write("x.txt", "x");
    r.commit_all("init");
    r.write("새 파일.txt", "new");
    let h = commit(r.path(), "한글 커밋", &["새 파일.txt".into()], false).unwrap();
    assert_eq!(h.len(), 40);
    assert_eq!(files_in_head(&r), vec!["새 파일.txt"]);
    assert_eq!(r.git(&["log", "-1", "--format=%s"]).trim(), "한글 커밋");
}

#[test]
fn commit_first_commit_in_empty_repo() {
    let r = TestRepo::new();
    r.write("a.txt", "a");
    r.write("b.txt", "b");
    commit(r.path(), "first", &["a.txt".into()], false).unwrap();
    assert_eq!(files_in_head(&r), vec!["a.txt"]);
    assert_eq!(change(&status(r.path()).unwrap(), "b.txt").kind, ChangeKind::Unversioned);
}

#[test]
fn commit_deleted_and_renamed() {
    let r = TestRepo::new();
    r.write("del.txt", "d\n");
    r.write("old.txt", "same content here\nmore\n");
    r.commit_all("init");
    std::fs::remove_file(r.path().join("del.txt")).unwrap();
    r.git(&["mv", "old.txt", "new.txt"]);
    commit(r.path(), "del+mv", &["del.txt".into(), "new.txt".into()], false).unwrap();
    assert!(status(r.path()).unwrap().is_empty(), "{:?}", status(r.path()).unwrap());
}

#[test]
fn commit_during_merge_commits_resolution() {
    let r = TestRepo::new();
    r.write("f.txt", "base\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write("f.txt", "feat\n");
    r.commit_all("feat");
    r.git(&["checkout", "-q", "main"]);
    r.write("f.txt", "main\n");
    r.commit_all("main");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    r.write("f.txt", "resolved\n");
    commit(r.path(), "merge", &["f.txt".into()], false).unwrap();
    assert_eq!(r.git(&["log", "-1", "--format=%P"]).split_whitespace().count(), 2);
    assert!(status(r.path()).unwrap().is_empty());
}

#[test]
fn amend_replaces_message() {
    let r = TestRepo::new();
    assert_eq!(last_commit_message(r.path()).unwrap(), None);
    r.write("a.txt", "a");
    r.commit_all("old msg");
    assert_eq!(last_commit_message(r.path()).unwrap().as_deref(), Some("old msg"));
    commit(r.path(), "new msg", &[], true).unwrap();
    assert_eq!(r.git(&["rev-list", "--count", "HEAD"]).trim(), "1");
    assert_eq!(last_commit_message(r.path()).unwrap().as_deref(), Some("new msg"));
}

#[test]
fn rollback_modified_restores_content() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("init");
    r.write("a.txt", "changed\n");
    r.git(&["add", "a.txt"]);
    r.write("a.txt", "changed again\n");
    let s = status(r.path()).unwrap();
    rollback(r.path(), &s).unwrap();
    assert_eq!(r.read("a.txt"), "a\n");
    assert!(status(r.path()).unwrap().is_empty());
}

#[test]
fn rollback_deleted_restores_file() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("init");
    std::fs::remove_file(r.path().join("a.txt")).unwrap();
    rollback(r.path(), &status(r.path()).unwrap()).unwrap();
    assert_eq!(r.read("a.txt"), "a\n");
}

#[test]
fn rollback_added_makes_unversioned() {
    let r = TestRepo::new();
    r.write("x.txt", "x");
    r.commit_all("init");
    r.write("n.txt", "n");
    add_to_vcs(r.path(), &["n.txt".into()]).unwrap();
    assert_eq!(change(&status(r.path()).unwrap(), "n.txt").kind, ChangeKind::Added);
    rollback(r.path(), &status(r.path()).unwrap()).unwrap();
    assert_eq!(change(&status(r.path()).unwrap(), "n.txt").kind, ChangeKind::Unversioned);
    assert_eq!(r.read("n.txt"), "n");
}

#[test]
fn delete_unversioned_removes_file_but_rejects_escape() {
    let r = TestRepo::new();
    r.write("junk.txt", "j");
    delete_unversioned(r.path(), &["junk.txt".into()]).unwrap();
    assert!(!r.path().join("junk.txt").exists());
    assert!(delete_unversioned(r.path(), &["../outside.txt".into()]).is_err());
}
