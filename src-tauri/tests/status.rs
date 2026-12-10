mod common;
use common::TestRepo;
use git_diff_tools_lib::git::status::status;
use git_diff_tools_lib::git::types::{ChangeKind, FileChange};

fn find<'a>(v: &'a [FileChange], p: &str) -> &'a FileChange {
    v.iter().find(|c| c.path == p).unwrap_or_else(|| panic!("{p} not in {v:?}"))
}

#[test]
fn status_empty_repo_lists_unversioned() {
    let r = TestRepo::new();
    r.write("한글 파일.txt", "hi");
    let s = status(r.path()).unwrap();
    assert_eq!(s, vec![FileChange { path: "한글 파일.txt".into(), orig_path: None, kind: ChangeKind::Unversioned }]);
}

#[test]
fn status_nested_unversioned_files_listed_individually() {
    let r = TestRepo::new();
    r.write("dir/sub/x.txt", "x");
    let s = status(r.path()).unwrap();
    assert_eq!(s[0].path, "dir/sub/x.txt");
}

#[test]
fn status_modified_added_deleted_renamed() {
    let r = TestRepo::new();
    r.write("a.txt", "a\n");
    r.write("c.txt", "c\n");
    r.write("d.txt", "dddddddddddddddddddd\nline2\nline3\n");
    r.commit_all("init");
    r.write("a.txt", "a2\n");
    r.write("b.txt", "b\n");
    r.git(&["add", "b.txt"]);
    std::fs::remove_file(r.path().join("c.txt")).unwrap();
    r.git(&["mv", "d.txt", "e.txt"]);
    let s = status(r.path()).unwrap();
    assert_eq!(find(&s, "a.txt").kind, ChangeKind::Modified);
    assert_eq!(find(&s, "b.txt").kind, ChangeKind::Added);
    assert_eq!(find(&s, "c.txt").kind, ChangeKind::Deleted);
    let e = find(&s, "e.txt");
    assert_eq!(e.kind, ChangeKind::Renamed);
    assert_eq!(e.orig_path.as_deref(), Some("d.txt"));
    assert_eq!(s.len(), 4);
}

#[test]
fn status_conflict() {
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
    let s = status(r.path()).unwrap();
    assert_eq!(find(&s, "f.txt").kind, ChangeKind::Conflicted);
}
