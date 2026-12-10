mod common;
use common::TestRepo;
use git_tools_lib::git::history::*;
use git_tools_lib::git::types::*;

const TEXT: &str = "line one\nline two\nline three\nline four\nline five\nline six\nline seven\nline eight\n";

#[test]
fn history_lists_commits_touching_file_newest_first() {
    let r = TestRepo::new();
    r.write("a.txt", TEXT);
    r.write("other.txt", "x");
    r.commit_all("add a");
    r.write("other.txt", "y");
    r.commit_all("only other");
    r.write("a.txt", &format!("{TEXT}more\n"));
    r.commit_all("change a");
    r.write("a.txt", &format!("{TEXT}more\nand more\n"));
    r.commit_all("change a again");

    let h = file_history(r.path(), "a.txt", 100).unwrap();
    let subjects: Vec<&str> = h.iter().map(|x| x.commit.subject.as_str()).collect();
    assert_eq!(subjects, vec!["change a again", "change a", "add a"]);
    assert!(h.iter().all(|x| x.path == "a.txt" && x.orig_path.is_none()));
    assert_eq!(h[0].kind, ChangeKind::Modified);
    assert_eq!(h[2].kind, ChangeKind::Added);
    assert_eq!(h[0].commit.parents, vec![r.git(&["rev-parse", "HEAD~1"]).trim().to_string()]);
    assert!(h[0].commit.refs.contains(&RefLabel { name: "main".into(), kind: RefKind::Head }));

    let limited = file_history(r.path(), "a.txt", 2).unwrap();
    assert_eq!(limited.len(), 2);
    assert_eq!(limited[1].commit.subject, "change a");
}

#[test]
fn history_follows_rename() {
    let r = TestRepo::new();
    r.write("old.txt", TEXT);
    r.commit_all("c1 add");
    r.write("old.txt", &format!("{TEXT}nine\n"));
    r.commit_all("c2 modify");
    std::fs::create_dir_all(r.path().join("dir")).unwrap();
    r.git(&["mv", "old.txt", "dir/new.txt"]);
    r.commit_all("c3 rename");
    r.write("dir/new.txt", &format!("{TEXT}nine\nten\n"));
    r.commit_all("c4 modify new");

    let h = file_history(r.path(), "dir/new.txt", 100).unwrap();
    let got: Vec<(&str, &str, Option<&str>, ChangeKind)> =
        h.iter().map(|x| (x.commit.subject.as_str(), x.path.as_str(), x.orig_path.as_deref(), x.kind)).collect();
    assert_eq!(
        got,
        vec![
            ("c4 modify new", "dir/new.txt", None, ChangeKind::Modified),
            ("c3 rename", "dir/new.txt", Some("old.txt"), ChangeKind::Renamed),
            ("c2 modify", "old.txt", None, ChangeKind::Modified),
            ("c1 add", "old.txt", None, ChangeKind::Added),
        ]
    );
}

#[test]
fn history_korean_path_with_spaces() {
    let r = TestRepo::new();
    r.write("문서 폴더/한글 파일.txt", TEXT);
    r.commit_all("첫 커밋");
    r.write("문서 폴더/한글 파일.txt", &format!("{TEXT}추가\n"));
    r.commit_all("두번째 커밋");
    r.git(&["mv", "문서 폴더/한글 파일.txt", "문서 폴더/새 이름.txt"]);
    r.commit_all("이름 변경");

    let h = file_history(r.path(), "문서 폴더/새 이름.txt", 100).unwrap();
    assert_eq!(h.len(), 3);
    assert_eq!(h[0].commit.subject, "이름 변경");
    assert_eq!(h[0].path, "문서 폴더/새 이름.txt");
    assert_eq!(h[0].orig_path.as_deref(), Some("문서 폴더/한글 파일.txt"));
    assert_eq!(h[1].path, "문서 폴더/한글 파일.txt");
    assert_eq!(h[2].kind, ChangeKind::Added);
    assert_eq!(h[2].commit.subject, "첫 커밋");
}

#[test]
fn history_with_merge_commit_keeps_paths() {
    let r = TestRepo::new();
    r.write("a.txt", TEXT);
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "side"]);
    r.write("a.txt", &TEXT.replace("line one", "line ONE"));
    r.commit_all("side edit");
    r.git(&["checkout", "-q", "main"]);
    r.write("a.txt", &TEXT.replace("line eight", "line EIGHT"));
    r.commit_all("main edit");
    r.git(&["merge", "-q", "--no-edit", "side"]);
    r.write("a.txt", &format!("{}nine\n", TEXT.replace("line one", "line ONE").replace("line eight", "line EIGHT")));
    r.commit_all("after merge");

    let h = file_history(r.path(), "a.txt", 100).unwrap();
    assert_eq!(h[0].commit.subject, "after merge");
    assert!(h.iter().all(|x| x.path == "a.txt"));
    let mut subjects: Vec<&str> = h.iter().map(|x| x.commit.subject.as_str()).collect();
    subjects.sort();
    assert!(subjects.contains(&"side edit") && subjects.contains(&"main edit") && subjects.contains(&"base"));
    assert_eq!(h.last().unwrap().kind, ChangeKind::Added);
}

#[test]
fn history_treats_path_literally() {
    let r = TestRepo::new();
    r.write("[draft] a*.txt", TEXT);
    r.write("d a1.txt", "other");
    r.commit_all("add both");
    r.write("d a1.txt", "other 2");
    r.commit_all("touch other only");
    let h = file_history(r.path(), "[draft] a*.txt", 100).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].commit.subject, "add both");
}

#[test]
fn history_of_untracked_path_is_empty() {
    let r = TestRepo::new();
    r.write("a.txt", "1");
    r.commit_all("first");
    r.write("new file.txt", "2");
    assert!(file_history(r.path(), "new file.txt", 100).unwrap().is_empty());
}

#[test]
fn history_in_empty_repo_is_empty() {
    let r = TestRepo::new();
    r.write("a.txt", "1");
    assert!(file_history(r.path(), "a.txt", 100).unwrap().is_empty());
}

#[test]
fn history_includes_deletion() {
    let r = TestRepo::new();
    r.write("a.txt", TEXT);
    r.commit_all("add");
    r.git(&["rm", "-q", "a.txt"]);
    r.commit_all("remove");
    let h = file_history(r.path(), "a.txt", 100).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[0].kind, ChangeKind::Deleted);
    assert_eq!(h[0].path, "a.txt");
}

#[test]
fn compare_branches_both_directions_and_files() {
    let r = TestRepo::new();
    r.write("keep.txt", "k");
    r.write("rename-me.txt", TEXT);
    r.write("edit.txt", "1\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feature"]);
    r.git(&["mv", "rename-me.txt", "renamed.txt"]);
    r.write("edit.txt", "1\n2\n");
    r.write("새 파일.txt", "new");
    r.commit_all("feature work");
    r.write("edit.txt", "1\n2\n3\n");
    r.commit_all("feature more");
    r.git(&["checkout", "-q", "main"]);
    r.write("main-only.txt", "m");
    r.commit_all("main work");

    let c = compare_branches(r.path(), "main", "feature").unwrap();
    let subj = |v: &[CommitInfo]| v.iter().map(|c| c.subject.clone()).collect::<Vec<_>>();
    assert_eq!(subj(&c.only_in_b), vec!["feature more", "feature work"]);
    assert_eq!(subj(&c.only_in_a), vec!["main work"]);
    assert!(c.only_in_b[0].refs.contains(&RefLabel { name: "feature".into(), kind: RefKind::LocalBranch }));

    let files: Vec<(&str, Option<&str>, ChangeKind)> = c.files.iter().map(|f| (f.path.as_str(), f.orig_path.as_deref(), f.kind)).collect();
    assert_eq!(
        files,
        vec![
            ("edit.txt", None, ChangeKind::Modified),
            ("main-only.txt", None, ChangeKind::Deleted),
            ("renamed.txt", Some("rename-me.txt"), ChangeKind::Renamed),
            ("새 파일.txt", None, ChangeKind::Added),
        ]
    );

    let same = compare_branches(r.path(), "main", "main").unwrap();
    assert!(same.only_in_a.is_empty() && same.only_in_b.is_empty() && same.files.is_empty());
}

#[test]
fn compare_with_remote_tracking_branch() {
    let remote = TestRepo::bare();
    let r = TestRepo::new();
    r.write("a.txt", "1\n");
    r.commit_all("base");
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.write("a.txt", "1\nremote\n");
    r.commit_all("remote work");
    r.git(&["push", "-q", "origin", "main"]);
    r.git(&["reset", "-q", "--hard", "HEAD~1"]);
    r.write("b.txt", "local\n");
    r.commit_all("local work");

    let c = compare_branches(r.path(), "main", "origin/main").unwrap();
    assert_eq!(c.only_in_b.len(), 1);
    assert_eq!(c.only_in_b[0].subject, "remote work");
    assert!(c.only_in_b[0].refs.contains(&RefLabel { name: "origin/main".into(), kind: RefKind::RemoteBranch }));
    assert_eq!(c.only_in_a.len(), 1);
    assert_eq!(c.only_in_a[0].subject, "local work");
    let files: Vec<(&str, ChangeKind)> = c.files.iter().map(|f| (f.path.as_str(), f.kind)).collect();
    assert_eq!(files, vec![("a.txt", ChangeKind::Modified), ("b.txt", ChangeKind::Deleted)]);
}

#[test]
fn compare_unknown_branch_is_error() {
    let r = TestRepo::new();
    r.write("a.txt", "1");
    r.commit_all("base");
    assert!(compare_branches(r.path(), "main", "nope").is_err());
}
