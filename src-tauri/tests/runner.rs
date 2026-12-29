mod common;
use common::TestRepo;
use git_tools_lib::error::GitError;
use git_tools_lib::git::runner;

#[test]
fn run_returns_stdout() {
    let r = TestRepo::new();
    let out = runner::run(r.path(), &["rev-parse", "--is-inside-work-tree"]).unwrap();
    assert_eq!(out.trim(), "true");
}

#[test]
fn run_error_has_stderr() {
    let r = TestRepo::new();
    match runner::run(r.path(), &["rev-parse", "--verify", "HEAD"]) {
        Err(GitError::Command { stderr, code, .. }) => {
            assert!(!stderr.trim().is_empty());
            assert_ne!(code, 0);
        }
        other => panic!("expected command error, got {:?}", other),
    }
}

#[test]
fn command_sets_no_prompt_env() {
    let r = TestRepo::new();
    let cmd = runner::command(r.path(), &["status"]).unwrap();
    let has = cmd.get_envs().any(|(k, v)| k == "GIT_TERMINAL_PROMPT" && v.map(|v| v == "0").unwrap_or(false));
    assert!(has);
}

#[test]
fn run_streaming_delivers_lines() {
    let r = TestRepo::new();
    let mut lines = vec![];
    runner::run_streaming(r.path(), &["--version"], |l, _err| lines.push(l.to_string())).unwrap();
    assert!(lines.iter().any(|l| l.starts_with("git version")));
}
