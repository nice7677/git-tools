mod common;
use common::TestRepo;
use git_tools_lib::git::stash::*;
use git_tools_lib::git::status::status;
use git_tools_lib::git::types::ChangeKind;

fn repo() -> TestRepo {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.commit_all("init");
    r
}

#[test]
fn stash_list_empty() {
    assert!(stash_list(TestRepo::new().path()).unwrap().is_empty());
    assert!(stash_list(repo().path()).unwrap().is_empty());
}

#[test]
fn stash_save_list_files_pop() {
    let r = repo();
    r.write("a.txt", "changed\n");
    stash_save(r.path(), Some("작업 중"), false).unwrap();
    assert!(status(r.path()).unwrap().is_empty());
    let l = stash_list(r.path()).unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].reference, "stash@{0}");
    assert_eq!(l[0].message, "작업 중");
    assert_eq!(l[0].branch, "main");
    let files = stash_files(r.path(), &l[0].hash).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].change.path, "a.txt");
    assert_eq!(files[0].change.kind, ChangeKind::Modified);
    assert!(!files[0].untracked);
    stash_apply(r.path(), "stash@{0}", true).unwrap();
    assert_eq!(r.read("a.txt"), "changed\n");
    assert!(stash_list(r.path()).unwrap().is_empty());
}

#[test]
fn stash_nothing_to_save_is_error() {
    assert!(stash_save(repo().path(), None, false).is_err());
}

#[test]
fn stash_untracked_files_listed() {
    let r = repo();
    r.write("new.txt", "n\n");
    stash_save(r.path(), None, true).unwrap();
    assert!(!r.path().join("new.txt").exists());
    let l = stash_list(r.path()).unwrap();
    assert!(l[0].message.contains("init"), "{}", l[0].message);
    let files = stash_files(r.path(), &l[0].hash).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].change.path, "new.txt");
    assert!(files[0].untracked);
}

#[test]
fn stash_apply_keeps_entry_drop_and_clear() {
    let r = repo();
    r.write("a.txt", "1\n");
    stash_save(r.path(), Some("one"), false).unwrap();
    r.write("a.txt", "2\n");
    stash_save(r.path(), Some("two"), false).unwrap();
    assert_eq!(stash_list(r.path()).unwrap().iter().map(|s| s.message.as_str()).collect::<Vec<_>>(), vec!["two", "one"]);
    stash_apply(r.path(), "stash@{1}", false).unwrap();
    assert_eq!(r.read("a.txt"), "1\n");
    assert_eq!(stash_list(r.path()).unwrap().len(), 2);
    stash_drop(r.path(), "stash@{0}").unwrap();
    assert_eq!(stash_list(r.path()).unwrap()[0].message, "one");
    stash_clear(r.path()).unwrap();
    assert!(stash_list(r.path()).unwrap().is_empty());
}
