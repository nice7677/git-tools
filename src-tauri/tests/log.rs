mod common;
use common::TestRepo;
use git_diff_tools_lib::git::graph::compute_graph;
use git_diff_tools_lib::git::log::*;
use git_diff_tools_lib::git::types::*;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn log_empty_repo_is_empty() {
    let r = TestRepo::new();
    assert!(load_log(r.path(), &LogFilter::default()).unwrap().is_empty());
}

#[test]
fn log_parses_refs_and_korean_subject() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("first");
    r.git(&["branch", "feat/x"]);
    r.write("a", "2");
    r.git(&["add", "-A"]);
    r.git(&["commit", "-q", "-m", "한글 제목\n\n본문 줄1\n본문 줄2"]);
    r.git(&["tag", "v1"]);
    let log = load_log(r.path(), &LogFilter::default()).unwrap();
    assert_eq!(log.len(), 2);
    let c = &log[0];
    assert_eq!(c.subject, "한글 제목");
    assert_eq!(c.body.trim(), "본문 줄1\n본문 줄2");
    assert_eq!(c.author_name, "Tester");
    assert_eq!(c.parents, vec![log[1].hash.clone()]);
    assert_eq!(c.short_hash.len() >= 7, true);
    assert!(c.refs.contains(&RefLabel { name: "main".into(), kind: RefKind::Head }));
    assert!(c.refs.contains(&RefLabel { name: "v1".into(), kind: RefKind::Tag }));
    assert!(log[1].refs.contains(&RefLabel { name: "feat/x".into(), kind: RefKind::LocalBranch }));
}

#[test]
fn log_remote_refs_detected() {
    let remote = TestRepo::bare();
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("first");
    r.git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    r.git(&["push", "-q", "origin", "main"]);
    let log = load_log(r.path(), &LogFilter::default()).unwrap();
    assert!(log[0].refs.contains(&RefLabel { name: "origin/main".into(), kind: RefKind::RemoteBranch }));
}

#[test]
fn log_filters_text_author_branch() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("Fix login bug");
    r.git(&["checkout", "-q", "-b", "other"]);
    r.write("a", "2");
    r.commit_all("Add feature");
    r.git(&["checkout", "-q", "main"]);
    let t = load_log(r.path(), &LogFilter { text: Some("LOGIN".into()), ..Default::default() }).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].subject, "Fix login bug");
    let b = load_log(r.path(), &LogFilter { branch: Some("main".into()), ..Default::default() }).unwrap();
    assert_eq!(b.len(), 1);
    let a = load_log(r.path(), &LogFilter { author: Some("nobody".into()), ..Default::default() }).unwrap();
    assert!(a.is_empty());
}

fn commit(hash: &str, parents: &[&str]) -> CommitInfo {
    CommitInfo { hash: hash.into(), short_hash: hash.into(), parents: parents.iter().map(|s| s.to_string()).collect(),
        author_name: String::new(), author_email: String::new(), author_time: 0, subject: String::new(), body: String::new(), refs: vec![] }
}

#[test]
fn graph_linear_single_lane() {
    let g = compute_graph(&[commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])]);
    assert!(g.iter().all(|r| r.lane == 0));
    assert!(g[0].edges_up.is_empty());
    assert_eq!(g[0].edges_down, vec![GraphEdge { from_lane: 0, to_lane: 0, color: g[0].color }]);
    assert_eq!(g[1].edges_up, g[0].edges_down);
    assert!(g[2].edges_down.is_empty());
}

#[test]
fn graph_branch_and_merge() {
    // m = merge(b, c); b -> a; c -> a
    let g = compute_graph(&[commit("m", &["b", "c"]), commit("c", &["a"]), commit("b", &["a"]), commit("a", &[])]);
    let downs: Vec<u16> = g[0].edges_down.iter().map(|e| e.to_lane).collect();
    assert!(downs.contains(&0) && downs.contains(&1), "{:?}", g[0]);
    assert_eq!(g[1].lane, 1); // c on second lane
    assert_eq!(g[2].lane, 0); // b on first lane
    assert_eq!(g[3].lane, 0); // a: lanes converge
    assert!(g[3].edges_up.iter().any(|e| e.from_lane == 1 && e.to_lane == 0), "{:?}", g[3]);
    assert_ne!(g[1].color, g[2].color);
}

#[test]
fn graph_two_tips_share_parent() {
    // two branch tips x, y both on a
    let g = compute_graph(&[commit("x", &["a"]), commit("y", &["a"]), commit("a", &[])]);
    assert_eq!(g[0].lane, 0);
    assert_eq!(g[1].lane, 1);
    assert_eq!(g[2].lane, 0);
    // edges_up of each row always equal edges_down of previous row (independent row rendering)
    for i in 1..g.len() {
        let ups: Vec<(u16, u16)> = g[i].edges_up.iter().map(|e| (e.from_lane, e.color)).collect();
        let downs: Vec<(u16, u16)> = g[i - 1].edges_down.iter().map(|e| (e.to_lane, e.color)).collect();
        for d in &downs { assert!(ups.contains(d), "row {i}: {:?} vs {:?}", g[i - 1], g[i]); }
    }
}

#[test]
fn changed_files_for_root_and_merge_commit() {
    let r = TestRepo::new();
    r.write("a.txt", "1");
    r.write("한글.txt", "1");
    r.commit_all("root");
    let root = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let files = changed_files(r.path(), &root).unwrap();
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|f| f.kind == ChangeKind::Added));
    assert!(files.iter().any(|f| f.path == "한글.txt"));

    r.git(&["checkout", "-q", "-b", "f"]);
    r.write("b.txt", "b");
    r.commit_all("b");
    r.git(&["checkout", "-q", "main"]);
    r.write("c.txt", "c");
    r.commit_all("c");
    r.git(&["merge", "-q", "--no-edit", "f"]);
    let m = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    let files = changed_files(r.path(), &m).unwrap();
    assert_eq!(files, vec![FileChange { path: "b.txt".into(), orig_path: None, kind: ChangeKind::Added }]);
}

#[test]
fn reset_and_checkout_revision() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    let one = r.git(&["rev-parse", "HEAD"]).trim().to_string();
    r.write("a", "2");
    r.commit_all("two");
    reset(r.path(), &one, "hard").unwrap();
    assert_eq!(r.read("a"), "1");
    assert!(reset(r.path(), &one, "bogus").is_err());
    checkout_revision(r.path(), &one).unwrap();
    assert_eq!(r.git(&["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "HEAD");
}

#[test]
fn log_1000_commits_under_2s() {
    let r = TestRepo::new();
    let mut s = String::new();
    for i in 0..1000 {
        let msg = format!("commit {i}");
        let content = format!("{i}");
        s += &format!("commit refs/heads/main\ncommitter T <t@e.com> {} +0000\ndata {}\n{}\nM 644 inline f.txt\ndata {}\n{}\n\n",
            1_700_000_000 + i, msg.len(), msg, content.len(), content);
    }
    let mut child = Command::new("git").args(["fast-import", "--quiet"]).current_dir(r.path()).stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
    let t = std::time::Instant::now();
    let log = load_log(r.path(), &LogFilter::default()).unwrap();
    let g = compute_graph(&log);
    assert_eq!(log.len(), 1000);
    assert_eq!(g.len(), 1000);
    assert!(t.elapsed().as_secs_f64() < 2.0, "{:?}", t.elapsed());
}
