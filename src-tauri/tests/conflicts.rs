mod common;
use common::TestRepo;
use git_tools_lib::git::conflicts::*;
use git_tools_lib::git::status::status;

fn conflicted(r: &TestRepo, path: &str, base: Option<&str>, ours: &str, theirs: &str) {
    if let Some(b) = base { r.write(path, b); }
    r.write("keep.txt", "k");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write(path, theirs);
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    r.write(path, ours);
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
}

#[test]
fn conflict_versions_modify_modify() {
    let r = TestRepo::new();
    conflicted(&r, "한글 파일.txt", Some("a\nb\nc\n"), "a\nOURS\nc\n", "a\nTHEIRS\nc\n");
    let v = conflict_versions(r.path(), "한글 파일.txt").unwrap();
    assert_eq!(v.base.as_deref(), Some("a\nb\nc\n"));
    assert_eq!(v.ours.as_deref(), Some("a\nOURS\nc\n"));
    assert_eq!(v.theirs.as_deref(), Some("a\nTHEIRS\nc\n"));
    assert!(v.merged.contains("<<<<<<< Yours\nOURS\n||||||| Base\nb\n=======\nTHEIRS\n>>>>>>> Theirs\n"), "{}", v.merged);
    assert!(v.merged.starts_with("a\n"));
}

#[test]
fn conflict_versions_add_add() {
    let r = TestRepo::new();
    conflicted(&r, "new.txt", None, "ours\n", "theirs\n");
    let v = conflict_versions(r.path(), "new.txt").unwrap();
    assert_eq!(v.base, None);
    assert_eq!(v.ours.as_deref(), Some("ours\n"));
    assert!(v.merged.contains("<<<<<<< Yours"));
}

#[test]
fn resolve_conflict_writes_and_stages() {
    let r = TestRepo::new();
    conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
    resolve_conflict(r.path(), "f.txt", "resolved\n").unwrap();
    assert_eq!(r.read("f.txt"), "resolved\n");
    let s = status(r.path()).unwrap();
    assert!(s.iter().all(|c| c.path != "f.txt" || c.kind != git_tools_lib::git::types::ChangeKind::Conflicted), "{s:?}");
}

#[test]
fn accept_theirs_resolves() {
    let r = TestRepo::new();
    conflicted(&r, "f.txt", Some("b\n"), "o\n", "t\n");
    accept_side(r.path(), &["f.txt".into()], "theirs").unwrap();
    assert_eq!(r.read("f.txt"), "t\n");
    assert!(accept_side(r.path(), &["f.txt".into()], "bogus").is_err());
}

#[test]
fn accept_theirs_deletion_stages_delete() {
    let r = TestRepo::new();
    r.write("f.txt", "b\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.git(&["rm", "-q", "f.txt"]);
    r.git(&["commit", "-q", "-m", "del"]);
    r.git(&["checkout", "-q", "main"]);
    r.write("f.txt", "changed\n");
    r.commit_all("mod");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    let v = conflict_versions(r.path(), "f.txt").unwrap();
    assert_eq!(v.theirs, None);
    accept_side(r.path(), &["f.txt".into()], "theirs").unwrap();
    assert!(!r.path().join("f.txt").exists());
    let s = status(r.path()).unwrap();
    let f = s.iter().find(|c| c.path == "f.txt").unwrap();
    assert_eq!(f.kind, git_tools_lib::git::types::ChangeKind::Deleted);
}

#[test]
fn conflict_sides_report_per_side_status() {
    use git_tools_lib::git::conflicts::{conflict_sides, SideStatus};
    let r = TestRepo::new();
    r.write("both.txt", "b\n");
    r.write("gone.txt", "g\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write("both.txt", "theirs\n");
    r.git(&["rm", "-q", "gone.txt"]);
    r.write("added.txt", "theirs\n");
    r.commit_all("feat");
    r.git(&["checkout", "-q", "main"]);
    r.write("both.txt", "ours\n");
    r.write("gone.txt", "changed\n");
    r.write("added.txt", "ours\n");
    r.commit_all("main");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    let s = conflict_sides(r.path()).unwrap();
    let get = |p: &str| s.iter().find(|c| c.path == p).unwrap_or_else(|| panic!("{p} missing in {s:?}"));
    assert_eq!((get("both.txt").ours, get("both.txt").theirs), (SideStatus::Modified, SideStatus::Modified));
    assert_eq!((get("gone.txt").ours, get("gone.txt").theirs), (SideStatus::Modified, SideStatus::Deleted));
    assert_eq!((get("added.txt").ours, get("added.txt").theirs), (SideStatus::Added, SideStatus::Added));
}

/// Both `[id].txt` and `i.txt` are in conflict; as a pattern the first name matches the second.
fn bracket_conflict() -> TestRepo {
    let r = TestRepo::new();
    let all = |r: &TestRepo, text: &str| ["[id].txt", "i.txt"].iter().for_each(|f| r.write(f, text));
    all(&r, "base\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    all(&r, "theirs\n");
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    all(&r, "ours\n");
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    r
}

fn still_conflicted(r: &TestRepo) -> Vec<String> {
    let all = git_tools_lib::git::status::status(r.path()).unwrap();
    all.into_iter().filter(|c| c.kind == git_tools_lib::git::types::ChangeKind::Conflicted).map(|c| c.path).collect()
}

#[test]
fn accept_side_takes_a_name_literally() {
    for side in ["ours", "theirs"] {
        let r = bracket_conflict();
        accept_side(r.path(), &["[id].txt".into()], side).unwrap();
        assert_eq!(still_conflicted(&r), ["i.txt"], "accept {side}");
        assert!(r.read("i.txt").contains("<<<<<<<"), "{}", r.read("i.txt"));
    }
}

#[test]
fn resolve_takes_a_name_literally() {
    let r = bracket_conflict();
    resolve_conflict(r.path(), "[id].txt", "done\n").unwrap();
    assert_eq!(still_conflicted(&r), ["i.txt"]);
}

#[test]
fn accept_a_deletion_takes_a_name_literally() {
    let r = TestRepo::new();
    for f in ["[id].txt", "i.txt"] {
        r.write(f, "base\n");
    }
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    std::fs::remove_file(r.path().join("[id].txt")).unwrap();
    r.commit_all("theirs");
    r.git(&["checkout", "-q", "main"]);
    r.write("[id].txt", "ours\n");
    r.commit_all("ours");
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    accept_side(r.path(), &["[id].txt".into()], "theirs").unwrap();
    assert!(r.path().join("i.txt").exists(), "a file that was not selected was deleted");
}
