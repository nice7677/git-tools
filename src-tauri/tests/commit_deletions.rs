//! Committing while a merge, cherry-pick, revert or rebase has files in it that are already deleted.

mod common;
use common::TestRepo;
use git_tools_lib::git::commit::commit;
use git_tools_lib::git::conflicts::accept_side;
use git_tools_lib::git::ops::*;
use git_tools_lib::git::status::status;
use git_tools_lib::git::types::ChangeKind;

const NAMES: [&[&str]; 4] = [&["f.txt"], &["a file.txt"], &["한글 파일.txt"], &["폴더 하나/a.txt", "폴더 하나/속/나.txt"]];
const KINDS: [OpKind; 4] = [OpKind::Merge, OpKind::CherryPick, OpKind::Revert, OpKind::Rebase];

/// One side changed `files`, the other one deleted them; `other` is changed along with the deletion.
/// Stops at the conflict with the deletion as "theirs".
fn deleted_by_theirs(kind: OpKind, files: &[&str], other: bool) -> TestRepo {
    let r = TestRepo::new();
    let write = |text: &str| files.iter().for_each(|f| r.write(f, text));
    r.write("keep.txt", "k\n");
    if kind == OpKind::Revert {
        // taking back the commit that brought the files deletes them
        r.commit_all("base");
        write("one\n");
        if other { r.write("other.txt", "o\n"); }
        r.commit_all("deletion");
        write("two\n");
        r.commit_all("change");
        revert(r.path(), "HEAD~1").unwrap();
    } else {
        write("one\n");
        r.commit_all("base");
        r.git(&["checkout", "-q", "-b", "feat"]);
        files.iter().for_each(|f| std::fs::remove_file(r.path().join(f)).unwrap());
        if other { r.write("other.txt", "o\n"); }
        r.commit_all("deletion");
        r.git(&["checkout", "-q", "main"]);
        write("two\n");
        r.commit_all("change");
        match kind {
            OpKind::Merge => merge(&r, "feat"),
            OpKind::CherryPick => { cherry_pick(r.path(), "feat").unwrap(); }
            _ => {
                r.git(&["checkout", "-q", "feat"]);
                rebase(r.path(), "main").unwrap();
            }
        }
    }
    assert_eq!(operation_state(r.path()).unwrap().unwrap().kind, kind);
    let left = conflicted(&r);
    assert_eq!(left, files, "{kind:?}");
    r
}

fn merge(r: &TestRepo, branch: &str) {
    let _ = std::process::Command::new("git").args(["merge", branch]).current_dir(r.path()).output();
}

fn conflicted(r: &TestRepo) -> Vec<String> {
    status(r.path()).unwrap().into_iter().filter(|c| c.kind == ChangeKind::Conflicted).map(|c| c.path).collect()
}

fn paths(files: &[&str]) -> Vec<String> { files.iter().map(|f| f.to_string()).collect() }

/// What the commit panel sends when every box is checked.
fn listed(r: &TestRepo) -> Vec<String> { status(r.path()).unwrap().into_iter().map(|c| c.path).collect() }

fn in_head(r: &TestRepo) -> Vec<String> {
    r.git(&["ls-tree", "-r", "-z", "--name-only", "HEAD"]).split('\0').filter(|s| !s.is_empty()).map(String::from).collect()
}

fn parents(r: &TestRepo) -> usize { r.git(&["log", "-1", "--format=%P"]).split_whitespace().count() }

#[test]
fn commit_after_taking_the_side_that_deleted() {
    let mut failed = Vec::new();
    for kind in KINDS {
        for files in NAMES {
            let r = deleted_by_theirs(kind, files, true);
            accept_side(r.path(), &paths(files), "theirs").unwrap();
            if let Err(e) = commit(r.path(), "done", &listed(&r), false) {
                failed.push(format!("{kind:?} {files:?}: {e}"));
                continue;
            }
            assert!(status(r.path()).unwrap().is_empty(), "{kind:?} {files:?}");
            assert_eq!(in_head(&r), if kind == OpKind::Revert { vec!["keep.txt"] } else { vec!["keep.txt", "other.txt"] }, "{kind:?} {files:?}");
            assert_eq!(parents(&r), if kind == OpKind::Merge { 2 } else { 1 });
            if kind == OpKind::Rebase {
                continue_op(r.path(), kind).unwrap();
            }
            assert_eq!(operation_state(r.path()).unwrap(), None, "{kind:?}");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn commit_when_the_deletion_is_the_only_change() {
    let mut failed = Vec::new();
    for kind in KINDS {
        let r = deleted_by_theirs(kind, &["f.txt"], false);
        accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
        match commit(r.path(), "done", &listed(&r), false) {
            Ok(_) => assert_eq!(in_head(&r), ["keep.txt"], "{kind:?}"),
            Err(e) => failed.push(format!("{kind:?}: {e}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// No conflict in the deleted and the renamed file: git has taken both over by itself.
#[test]
fn commit_a_merge_that_brought_a_deletion_and_a_rename() {
    let long = "1\n2\n3\n4\n5\n6\n";
    let r = TestRepo::new();
    for f in ["gone.txt", "old name.txt"] { r.write(f, long); }
    r.write("f.txt", "one\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.git(&["rm", "-q", "gone.txt"]);
    r.git(&["mv", "old name.txt", "새 이름.txt"]);
    r.write("f.txt", "feat\n");
    r.commit_all("feat");
    r.git(&["checkout", "-q", "main"]);
    r.write("f.txt", "main\n");
    r.write("gone too.txt", "x\n");
    r.commit_all("main");
    merge(&r, "feat");
    assert_eq!(conflicted(&r), ["f.txt"]);
    accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
    // deleted by hand: git does not know yet
    std::fs::remove_file(r.path().join("gone too.txt")).unwrap();
    commit(r.path(), "done", &listed(&r), false).unwrap();
    assert!(status(r.path()).unwrap().is_empty());
    assert_eq!(in_head(&r), ["f.txt", "새 이름.txt"]);
}

/// Our side deleted the file and stays as it is: nothing is left to commit, but the operation is still to be finished.
fn nothing_left(kind: OpKind) -> TestRepo {
    let r = TestRepo::new();
    r.write("keep.txt", "k\n");
    r.write("f.txt", "one\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    r.write("f.txt", "two\n");
    r.commit_all("change");
    if kind != OpKind::Revert {
        r.git(&["checkout", "-q", "main"]);
    }
    r.git(&["rm", "-q", "f.txt"]);
    r.git(&["commit", "-q", "-m", "deletion"]);
    match kind {
        OpKind::Merge => merge(&r, "feat"),
        OpKind::CherryPick => { cherry_pick(r.path(), "feat").unwrap(); }
        OpKind::Revert => { revert(r.path(), "HEAD~1").unwrap(); }
        OpKind::Rebase => {
            r.git(&["checkout", "-q", "feat"]);
            rebase(r.path(), "main").unwrap();
        }
    }
    assert_eq!(conflicted(&r), ["f.txt"], "{kind:?}");
    accept_side(r.path(), &paths(&["f.txt"]), "ours").unwrap();
    assert_eq!(listed(&r), Vec::<String>::new());
    r
}

#[test]
fn finish_a_merge_that_changes_nothing() {
    let mut failed = Vec::new();
    for others in [&[][..], &["새 파일.txt"], &["keep.txt"], &["keep.txt", "새 파일.txt"]] {
        let r = nothing_left(OpKind::Merge);
        others.iter().for_each(|f| r.write(f, "mine\n"));
        assert_eq!(listed(&r), others);
        if let Err(e) = commit(r.path(), "done", &[], false) {
            failed.push(format!("{others:?}: {e}"));
            continue;
        }
        assert_eq!(operation_state(r.path()).unwrap(), None);
        assert_eq!(parents(&r), 2);
        // what was not selected is neither in the commit nor lost
        assert_eq!(in_head(&r), ["keep.txt"]);
        assert_eq!(r.git(&["show", "HEAD:keep.txt"]), "k\n");
        assert_eq!(listed(&r), others);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// As in git: "Skip" is the way to finish these.
#[test]
fn an_empty_cherry_pick_or_revert_is_skipped() {
    for kind in [OpKind::CherryPick, OpKind::Revert] {
        let r = nothing_left(kind);
        r.write("keep.txt", "mine\n");
        let head = r.git(&["rev-parse", "HEAD"]);
        for amend in [false, true] {
            assert!(commit(r.path(), "done", &[], amend).is_err(), "{kind:?}");
        }
        skip_op(r.path(), kind).unwrap();
        assert_eq!(operation_state(r.path()).unwrap(), None, "{kind:?}");
        assert_eq!((r.git(&["rev-parse", "HEAD"]), r.read("keep.txt")), (head, "mine\n".into()), "{kind:?}");
    }
}

/// A folder took the place of a deleted file. Only the deletion is selected.
#[test]
fn a_deletion_does_not_bring_the_files_of_a_folder_in_its_place() {
    let mut wrong = Vec::new();
    for (way, added) in [("commit", false), ("commit", true), ("amend", false), ("amend", true), ("partial", false), ("partial", true), ("merge", false), ("merge", true)] {
        for name in ["g", "한글 [g]"] {
            let r = if way == "merge" { deleted_by_theirs(OpKind::Merge, &["f.txt"], true) } else { TestRepo::new() };
            if way == "merge" { r.git(&["merge", "--abort"]); }
            r.write(name, "x\n");
            r.write("keep.txt", "k\n");
            r.commit_all("g");
            if way == "merge" {
                merge(&r, "feat");
                accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
            }
            std::fs::remove_file(r.path().join(name)).unwrap();
            let inside = format!("{name}/mine.txt");
            r.write(&inside, "mine\n");
            if added { r.git(&["--literal-pathspecs", "add", "-A", "--", name]); }
            let selected = if way == "merge" { paths(&[name, "f.txt", "other.txt"]) } else { paths(&[name]) };
            let done = if way == "partial" {
                git_tools_lib::git::partial::commit_partial(r.path(), "done", false, &selected, &[])
            } else {
                commit(r.path(), "done", &selected, way == "amend")
            };
            let what = format!("{way}, {name}, added: {added}");
            // git commits the whole index in a merge, also what was added to it by hand
            let want: Vec<String> = if way == "merge" && added { { let mut all = vec!["keep.txt".into(), "other.txt".into(), inside.clone()]; all.sort(); all } } else if way == "merge" { paths(&["keep.txt", "other.txt"]) } else { paths(&["keep.txt"]) };
            match done {
                Err(e) => wrong.push(format!("{what}: {e}")),
                Ok(_) if in_head(&r) != want => wrong.push(format!("{what}: {:?}", in_head(&r))),
                Ok(_) => {
                    assert_eq!(r.read(&inside), "mine\n", "{what}");
                    let kind = status(r.path()).unwrap().into_iter().map(|c| (c.path, c.kind)).collect::<Vec<_>>();
                    let left = match (way, added) { ("merge", true) => vec![], (_, true) => vec![(inside, ChangeKind::Added)], _ => vec![(inside, ChangeKind::Unversioned)] };
                    assert_eq!(kind, left, "{what}");
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A file added to the index is a change like any other: it is not committed without being asked.
#[test]
fn an_added_file_that_is_not_selected_is_not_committed() {
    for amend in [false, true] {
        let r = nothing_left(OpKind::Merge);
        r.write("new.txt", "n\n");
        r.git(&["add", "new.txt"]);
        assert!(commit(r.path(), "done", &[], amend).is_err());
        assert_eq!(operation_state(r.path()).unwrap().unwrap().kind, OpKind::Merge);
        assert_eq!(in_head(&r), ["keep.txt"]);
    }
}

/// "Continue" leaves out a commit that has become empty.
#[test]
fn a_rebase_is_not_finished_by_an_empty_commit() {
    let r = nothing_left(OpKind::Rebase);
    assert!(commit(r.path(), "done", &[], false).is_err());
    continue_op(r.path(), OpKind::Rebase).unwrap();
    assert_eq!(operation_state(r.path()).unwrap(), None);
    assert_eq!(r.git(&["rev-parse", "HEAD"]), r.git(&["rev-parse", "main"]));
}

#[test]
fn a_merge_with_changes_still_needs_a_selection() {
    let r = deleted_by_theirs(OpKind::Merge, &["f.txt"], true);
    accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
    r.write("new.txt", "n\n");
    assert!(commit(r.path(), "done", &[], false).is_err());
    assert_eq!(parents(&r), 1);
}

#[test]
fn a_merge_with_conflicts_is_not_finished() {
    let r = deleted_by_theirs(OpKind::Merge, &["f.txt"], false);
    assert!(commit(r.path(), "done", &[], false).is_err());
    assert_eq!(conflicted(&r), ["f.txt"]);
}

/// The place of a deleted file is taken again by something that was not selected.
#[test]
fn only_the_selected_files_are_added() {
    let r = deleted_by_theirs(OpKind::Merge, &["f.txt"], true);
    accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
    r.write("f.txt/new.txt", "n\n");
    commit(r.path(), "done", &paths(&["f.txt", "other.txt"]), false).unwrap();
    assert_eq!(in_head(&r), ["keep.txt", "other.txt"]);
    assert_eq!(listed(&r), ["f.txt/new.txt"]);
}

#[test]
fn a_file_that_was_made_again_is_committed() {
    let r = deleted_by_theirs(OpKind::Merge, &["f.txt"], true);
    accept_side(r.path(), &paths(&["f.txt"]), "theirs").unwrap();
    r.write("f.txt", "again\n");
    commit(r.path(), "done", &listed(&r), false).unwrap();
    assert_eq!(r.git(&["show", "HEAD:f.txt"]), "again\n");
    assert!(status(r.path()).unwrap().is_empty());
}
