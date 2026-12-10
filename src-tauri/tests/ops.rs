mod common;
use common::TestRepo;
use git_tools_lib::git::commit::commit;
use git_tools_lib::git::ops::*;
use git_tools_lib::git::remote::pull;
use git_tools_lib::git::status::status;
use git_tools_lib::git::types::ChangeKind;

/// main: base → m1 ; feat: base → f1, both editing f.txt (conflict) and feat adds g.txt
fn diverged(conflict: bool) -> TestRepo {
    let r = TestRepo::new();
    r.write("f.txt", "base\n");
    r.commit_all("base");
    r.git(&["checkout", "-q", "-b", "feat"]);
    if conflict { r.write("f.txt", "feat\n"); }
    r.write("g.txt", "g\n");
    r.commit_all("feat change");
    r.git(&["checkout", "-q", "main"]);
    r.write(if conflict { "f.txt" } else { "h.txt" }, "main\n");
    r.commit_all("main change");
    r
}

fn head_subject(r: &TestRepo) -> String { r.git(&["log", "-1", "--format=%s"]).trim().to_string() }

#[test]
fn operation_state_none_merge_rebase_cherry_revert() {
    let r = diverged(true);
    assert!(operation_state(r.path()).unwrap().is_none());
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    let s = operation_state(r.path()).unwrap().unwrap();
    assert_eq!(s.kind, OpKind::Merge);
    assert_eq!(s.head_label, "main");
    assert_eq!(s.other_label, "feat");
    abort_op(r.path(), OpKind::Merge).unwrap();
    assert!(operation_state(r.path()).unwrap().is_none());

    r.git(&["checkout", "-q", "feat"]);
    let out = rebase(r.path(), "main").unwrap();
    assert!(out.contains("CONFLICT"), "{out}");
    let s = operation_state(r.path()).unwrap().unwrap();
    assert_eq!(s.kind, OpKind::Rebase);
    assert_eq!(s.head_label, "feat");
    assert_eq!(s.other_label, "main");
    abort_op(r.path(), OpKind::Rebase).unwrap();

    r.git(&["checkout", "-q", "main"]);
    let feat = r.git(&["rev-parse", "feat"]).trim().to_string();
    cherry_pick(r.path(), &feat).unwrap();
    assert_eq!(operation_state(r.path()).unwrap().unwrap().kind, OpKind::CherryPick);
    abort_op(r.path(), OpKind::CherryPick).unwrap();
}

#[test]
fn rebase_clean() {
    let r = diverged(false);
    r.git(&["checkout", "-q", "feat"]);
    rebase(r.path(), "main").unwrap();
    assert!(operation_state(r.path()).unwrap().is_none());
    assert_eq!(r.git(&["log", "--format=%s", "-3"]).lines().collect::<Vec<_>>(), vec!["feat change", "main change", "base"]);
}

#[test]
fn rebase_conflict_continue() {
    let r = diverged(true);
    r.git(&["checkout", "-q", "feat"]);
    rebase(r.path(), "main").unwrap();
    // continuing with unresolved conflicts is refused
    assert!(continue_op(r.path(), OpKind::Rebase).is_err());
    r.write("f.txt", "resolved\n");
    r.git(&["add", "f.txt"]);
    continue_op(r.path(), OpKind::Rebase).unwrap();
    assert!(operation_state(r.path()).unwrap().is_none());
    assert_eq!(head_subject(&r), "feat change");
    assert_eq!(r.read("f.txt"), "resolved\n");
}

#[test]
fn rebase_abort_restores() {
    let r = diverged(true);
    r.git(&["checkout", "-q", "feat"]);
    let before = r.git(&["rev-parse", "HEAD"]);
    rebase(r.path(), "main").unwrap();
    abort_op(r.path(), OpKind::Rebase).unwrap();
    assert_eq!(r.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(r.git(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "feat");
}

#[test]
fn cherry_pick_clean_and_conflict() {
    let r = diverged(false);
    let feat = r.git(&["rev-parse", "feat"]).trim().to_string();
    cherry_pick(r.path(), &feat).unwrap();
    assert_eq!(head_subject(&r), "feat change");
    assert!(cherry_pick(r.path(), "nonexistent").is_err());
}

#[test]
fn commit_after_cherry_pick_conflict() {
    let r = diverged(true);
    let feat = r.git(&["rev-parse", "feat"]).trim().to_string();
    let out = cherry_pick(r.path(), &feat).unwrap();
    assert!(out.contains("CONFLICT"), "{out}");
    assert_eq!(merge_message(r.path()).unwrap().as_deref().map(|m| m.lines().next().unwrap()), Some("feat change"));
    r.write("f.txt", "resolved\n");
    let paths: Vec<String> = status(r.path()).unwrap().into_iter().map(|c| c.path).collect();
    commit(r.path(), "feat change", &paths, false).unwrap();
    assert!(operation_state(r.path()).unwrap().is_none());
    assert_eq!(head_subject(&r), "feat change");
}

#[test]
fn revert_commit_and_merge_commit() {
    let r = diverged(false);
    let main_change = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    revert(r.path(), &main_change).unwrap();
    assert!(!r.path().join("h.txt").exists());
    assert!(head_subject(&r).starts_with("Revert \"main change\""));
    r.git(&["merge", "-q", "--no-edit", "feat"]);
    let m = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    revert(r.path(), &m).unwrap();
    assert!(!r.path().join("g.txt").exists());
}

#[test]
fn merge_message_prefill() {
    let r = TestRepo::new();
    r.write("a", "a");
    r.commit_all("a");
    assert_eq!(merge_message(r.path()).unwrap(), None);
}

#[test]
fn pull_rebase() {
    let remote = TestRepo::bare();
    let r = diverged(false);
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.git(&["push", "-q", "origin", "feat:main"]);
    r.git(&["branch", "-q", "--set-upstream-to=origin/main"]).to_string();
    // local main has "main change", remote main has "feat change": rebase local on top
    let _ = r.git(&["fetch", "-q"]);
    pull(r.path(), true, |_, _| {}).unwrap();
    assert_eq!(r.git(&["log", "--format=%s", "-3"]).lines().collect::<Vec<_>>(), vec!["main change", "feat change", "base"]);
    assert_eq!(r.git(&["rev-list", "--count", "--merges", "HEAD"]).trim(), "0");
}

#[test]
fn pull_conflict_is_not_an_error() {
    let remote = TestRepo::bare();
    let r = diverged(true);
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.git(&["push", "-q", "origin", "feat:main"]);
    let _ = r.git(&["fetch", "-q"]);
    r.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
    pull(r.path(), false, |_, _| {}).unwrap();
    assert_eq!(operation_state(r.path()).unwrap().unwrap().kind, OpKind::Merge);
    assert!(status(r.path()).unwrap().iter().any(|c| c.kind == ChangeKind::Conflicted));
}

#[test]
fn history_ops_refuse_while_another_operation_is_in_progress() {
    let r = diverged(true);
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    assert_eq!(operation_state(r.path()).unwrap().unwrap().kind, OpKind::Merge);
    let feat = r.git(&["rev-parse", "feat"]).trim().to_string();
    let e = rebase(r.path(), "feat").unwrap_err().to_string();
    assert!(e.contains("merge is in progress"), "{e}");
    assert!(cherry_pick(r.path(), &feat).is_err());
    assert!(revert(r.path(), &feat).is_err());
    assert!(git_tools_lib::git::branches::merge_into_current(r.path(), "feat").is_err());
}

#[test]
fn pull_refuses_while_another_operation_is_in_progress() {
    let remote = TestRepo::bare();
    let r = diverged(true);
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.git(&["push", "-q", "origin", "main"]);
    let _ = r.git(&["fetch", "-q"]);
    r.git(&["branch", "-q", "--set-upstream-to=origin/main"]);
    let _ = std::process::Command::new("git").args(["merge", "feat"]).current_dir(r.path()).output();
    assert!(pull(r.path(), false, |_, _| {}).is_err());
}
