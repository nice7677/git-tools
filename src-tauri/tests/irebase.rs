mod common;
use common::{git_in, TestRepo};
use git_tools_lib::git::irebase::*;
use git_tools_lib::git::ops::{abort_op, continue_op, operation_state, OpKind};
use std::path::Path;

/// base → c1 → c2 → c3, each commit adding its own file (so any order applies cleanly).
fn linear() -> TestRepo {
    let r = TestRepo::new();
    r.write("base.txt", "base\n");
    r.commit_all("base");
    for n in ["c1", "c2", "c3"] {
        r.write(&format!("{n}.txt"), &format!("{n}\n"));
        r.commit_all(n);
    }
    r
}

fn rev(dir: &Path, r: &str) -> String {
    git_in(dir, &["rev-parse", r]).trim().to_string()
}

fn subjects(dir: &Path) -> Vec<String> {
    git_in(dir, &["log", "--format=%s"]).lines().map(String::from).collect()
}

fn message(dir: &Path, r: &str) -> String {
    git_in(dir, &["log", "-1", "--format=%B", r]).trim_end().to_string()
}

fn entry(dir: &Path, r: &str, action: TodoAction) -> TodoEntry {
    TodoEntry { hash: rev(dir, r), action, message: None }
}

#[test]
fn todo_lists_range_oldest_first() {
    let r = linear();
    let todo = rebase_todo(r.path(), &rev(r.path(), "HEAD~2")).unwrap();
    assert_eq!(todo.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), vec!["c1", "c2", "c3"]);
    assert_eq!(todo[0].hash, rev(r.path(), "HEAD~2"));
    let todo = rebase_todo(r.path(), "HEAD").unwrap();
    assert_eq!(todo.len(), 1);
    assert_eq!(todo[0].subject, "c3");
}

#[test]
fn todo_root_includes_root_commit() {
    let r = linear();
    let root = rev(r.path(), "HEAD~3");
    let todo = rebase_todo(r.path(), &root).unwrap();
    assert_eq!(todo.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), vec!["base", "c1", "c2", "c3"]);
}

#[test]
fn todo_refuses_non_ancestor() {
    let r = linear();
    r.git(&["checkout", "-q", "-b", "side", "HEAD~2"]);
    r.write("side.txt", "s\n");
    r.commit_all("side");
    let side = rev(r.path(), "HEAD");
    r.git(&["checkout", "-q", "main"]);
    let err = rebase_todo(r.path(), &side).unwrap_err().to_string();
    assert!(err.contains("ancestor"), "{err}");
}

#[test]
fn refuses_merge_commits_in_range() {
    let r = linear();
    r.git(&["checkout", "-q", "-b", "side", "HEAD~1"]);
    r.write("side.txt", "s\n");
    r.commit_all("side");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let from = rev(r.path(), "HEAD~2"); // c2 (first-parent chain: merge, c3, c2)
    let err = rebase_todo(r.path(), &from).unwrap_err().to_string();
    assert!(err.contains("Interactive rebase of merge commits is not supported"), "{err}");
    let entries = vec![entry(r.path(), &from, TodoAction::Pick)];
    let err = interactive_rebase(r.path(), &from, &entries).unwrap_err().to_string();
    assert!(err.contains("merge commits"), "{err}");
}

#[test]
fn reorders_two_commits() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~1", TodoAction::Pick), entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(subjects(p), vec!["c3", "c1", "c2", "base"]);
    assert!(r.git(&["status", "--porcelain"]).trim().is_empty());
}

#[test]
fn drops_a_commit() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD~1", TodoAction::Drop), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert_eq!(subjects(p), vec!["c3", "c1", "base"]);
    assert!(!p.join("c2.txt").exists());
}

#[test]
fn dropping_everything_resets_to_parent() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~1");
    let entries = vec![entry(p, "HEAD~1", TodoAction::Drop), entry(p, "HEAD", TodoAction::Drop)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert_eq!(subjects(p), vec!["c1", "base"]);
    assert!(operation_state(p).unwrap().is_none());
}

#[test]
fn squashes_with_combined_message() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD~1", TodoAction::Squash), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(git_in(p, &["rev-list", "--count", "HEAD"]).trim(), "3");
    let msg = message(p, "HEAD~1");
    assert!(msg.contains("c1") && msg.contains("c2"), "{msg}");
    assert!(p.join("c1.txt").exists() && p.join("c2.txt").exists());
}

#[test]
fn fixup_keeps_first_message() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD~1", TodoAction::Fixup), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert_eq!(subjects(p), vec!["c3", "c1", "base"]);
    assert_eq!(message(p, "HEAD~1"), "c1");
    assert!(p.join("c2.txt").exists());
}

#[test]
fn rewords_without_editor() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let new_msg = "새 메시지 with 'single' and \"double\" quotes $HOME `x`\n\nbody line";
    let mut e = entry(p, "HEAD~1", TodoAction::Reword);
    e.message = Some(new_msg.into());
    let entries = vec![entry(p, "HEAD~2", TodoAction::Pick), e, entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(message(p, "HEAD~1"), new_msg);
    assert_eq!(subjects(p)[0], "c3");
    assert_eq!(message(p, "HEAD~2"), "c1");
}

#[test]
fn works_in_path_with_spaces_quotes_and_korean() {
    let tmp = tempfile::TempDir::new().unwrap();
    let dir = tmp.path().join("저장소 o'brien dir");
    std::fs::create_dir_all(&dir).unwrap();
    git_in(&dir, &["init", "-q", "-b", "main"]);
    git_in(&dir, &["config", "user.name", "Tester"]);
    git_in(&dir, &["config", "user.email", "t@example.com"]);
    git_in(&dir, &["config", "commit.gpgsign", "false"]);
    for n in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("{n} 파일.txt")), n).unwrap();
        git_in(&dir, &["add", "-A"]);
        git_in(&dir, &["commit", "-q", "-m", n]);
    }
    let from = rev(&dir, "HEAD~1");
    let mut e = entry(&dir, "HEAD~1", TodoAction::Reword);
    e.message = Some("b 수정".into());
    let entries = vec![entry(&dir, "HEAD", TodoAction::Pick), e];
    interactive_rebase(&dir, &from, &entries).unwrap();
    assert_eq!(subjects(&dir), vec!["b 수정", "c", "a"]);
}

#[cfg(unix)]
#[test]
fn failed_reword_stops_in_rebase_state() {
    use std::os::unix::fs::PermissionsExt;
    let r = linear();
    let p = r.path();
    let hook = p.join(".git/hooks/commit-msg");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let from = rev(p, "HEAD~1");
    let mut e = entry(p, "HEAD~1", TodoAction::Reword);
    e.message = Some("rejected".into());
    let out = interactive_rebase(p, &from, &[e, entry(p, "HEAD", TodoAction::Pick)]).unwrap();
    // the frontend recognises this text
    assert!(out.contains("execution failed"), "{out}");
    assert_eq!(operation_state(p).unwrap().unwrap().kind, OpKind::Rebase);
}

#[test]
fn edit_stops_in_rebase_state() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD~1", TodoAction::Edit), entry(p, "HEAD", TodoAction::Pick)];
    let out = interactive_rebase(p, &from, &entries).unwrap();
    // the frontend recognises an edit stop by this line
    assert!(out.contains("Stopped at "), "{out}");
    assert_eq!(operation_state(p).unwrap().unwrap().kind, OpKind::Rebase);
    assert_eq!(subjects(p)[0], "c2");
    continue_op(p, OpKind::Rebase).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(subjects(p), vec!["c3", "c2", "c1", "base"]);
}

#[test]
fn reword_after_conflict_stop_applies_on_continue() {
    let r = TestRepo::new();
    r.write("f.txt", "base\n");
    r.commit_all("base");
    r.write("f.txt", "one\n");
    r.commit_all("one");
    r.write("f.txt", "two\n");
    r.commit_all("two");
    r.write("g.txt", "g\n");
    r.commit_all("three");
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let mut e = entry(p, "HEAD", TodoAction::Reword);
    e.message = Some("three reworded".into());
    // dropping "one" makes "two" conflict; the reword of "three" runs after continuing
    let entries = vec![entry(p, "HEAD~2", TodoAction::Drop), entry(p, "HEAD~1", TodoAction::Pick), e];
    let out = interactive_rebase(p, &from, &entries).unwrap();
    assert!(out.contains("CONFLICT"), "{out}");
    r.write("f.txt", "two\n");
    r.git(&["add", "f.txt"]);
    continue_op(p, OpKind::Rebase).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(subjects(p), vec!["three reworded", "two", "base"]);
}

#[test]
fn conflict_stops_in_rebase_state_not_error() {
    let r = TestRepo::new();
    r.write("f.txt", "base\n");
    r.commit_all("base");
    r.write("f.txt", "one\n");
    r.commit_all("one");
    r.write("f.txt", "two\n");
    r.commit_all("two");
    let p = r.path();
    let from = rev(p, "HEAD~1");
    let entries = vec![entry(p, "HEAD", TodoAction::Pick), entry(p, "HEAD~1", TodoAction::Pick)];
    let out = interactive_rebase(p, &from, &entries).unwrap();
    assert!(out.contains("CONFLICT"), "{out}");
    assert_eq!(operation_state(p).unwrap().unwrap().kind, OpKind::Rebase);
    abort_op(p, OpKind::Rebase).unwrap();
    assert_eq!(subjects(p), vec!["two", "one", "base"]);
}

#[test]
fn refuses_while_operation_in_progress() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~2");
    let entries = vec![entry(p, "HEAD~2", TodoAction::Edit), entry(p, "HEAD~1", TodoAction::Pick), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &from, &entries).unwrap();
    assert!(operation_state(p).unwrap().is_some());
    let from = rev(p, "HEAD");
    let err = interactive_rebase(p, &from, &[entry(p, "HEAD", TodoAction::Pick)]).unwrap_err().to_string();
    assert!(err.contains("in progress"), "{err}");
}

#[test]
fn root_rebase_reorders_and_rewords_root() {
    let r = linear();
    let p = r.path();
    let root = rev(p, "HEAD~3");
    let mut e = entry(p, "HEAD~3", TodoAction::Reword);
    e.message = Some("initial".into());
    let entries = vec![e, entry(p, "HEAD~1", TodoAction::Pick), entry(p, "HEAD~2", TodoAction::Pick), entry(p, "HEAD", TodoAction::Pick)];
    interactive_rebase(p, &root, &entries).unwrap();
    assert!(operation_state(p).unwrap().is_none());
    assert_eq!(subjects(p), vec!["c3", "c1", "c2", "initial"]);
}

#[test]
fn rejects_invalid_plans() {
    let r = linear();
    let p = r.path();
    let from = rev(p, "HEAD~1");
    let before = rev(p, "HEAD");
    let err = interactive_rebase(p, &from, &[]).unwrap_err().to_string();
    assert!(err.contains("empty"), "{err}");
    let err = interactive_rebase(p, &from, &[entry(p, "HEAD~1", TodoAction::Squash), entry(p, "HEAD", TodoAction::Pick)]).unwrap_err().to_string();
    assert!(err.contains("previous commit"), "{err}");
    let err = interactive_rebase(p, &from, &[entry(p, "HEAD~1", TodoAction::Drop), entry(p, "HEAD", TodoAction::Fixup)]).unwrap_err().to_string();
    assert!(err.contains("previous commit"), "{err}");
    // entries must be exactly the commits of the range
    let err = interactive_rebase(p, &from, &[entry(p, "HEAD", TodoAction::Pick)]).unwrap_err().to_string();
    assert!(err.contains("changed"), "{err}");
    // reword needs a message
    let err = interactive_rebase(p, &from, &[entry(p, "HEAD~1", TodoAction::Reword), entry(p, "HEAD", TodoAction::Pick)]).unwrap_err().to_string();
    assert!(err.contains("message"), "{err}");
    assert_eq!(rev(p, "HEAD"), before);
}

#[test]
fn todo_entry_deserializes_from_camel_case_json() {
    let e: TodoEntry = serde_json::from_str(r#"{"hash":"abc","action":"Reword","message":"m"}"#).unwrap();
    assert_eq!(e.action, TodoAction::Reword);
    assert_eq!(e.message.as_deref(), Some("m"));
    let e: TodoEntry = serde_json::from_str(r#"{"hash":"abc","action":"Fixup","message":null}"#).unwrap();
    assert_eq!(e.action, TodoAction::Fixup);
}
