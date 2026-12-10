mod common;
use common::TestRepo;
use git_tools_lib::cli::{repo_arg, unix_script, windows_script};
use git_tools_lib::window_router::{choose_window, Choice};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn repo_arg_resolves_relative_to_cwd_and_skips_flags() {
    let cwd = Path::new("/work/proj");
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(repo_arg(&args(&["sub"]), cwd), Some(PathBuf::from("/work/proj/sub")));
    assert_eq!(repo_arg(&args(&["/abs/repo"]), cwd), Some(PathBuf::from("/abs/repo")));
    assert_eq!(repo_arg(&args(&["--flag", "x"]), cwd), Some(PathBuf::from("/work/proj/x")));
    assert_eq!(repo_arg(&args(&["-psn_0_123"]), cwd), None);
    assert_eq!(repo_arg(&args(&[]), cwd), None);
}

fn map(v: &[(&str, &str)]) -> HashMap<String, String> {
    v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn choose_window_focuses_existing_repo_window() {
    let labels = vec!["main".to_string(), "repo-1".to_string()];
    let m = map(&[("main", "/a"), ("repo-1", "/b")]);
    assert_eq!(choose_window(&m, &labels, "/b"), Choice::Focus("repo-1".into()));
}

#[test]
fn choose_window_reuses_empty_window_preferring_main() {
    let labels = vec!["repo-1".to_string(), "main".to_string()];
    assert_eq!(choose_window(&map(&[]), &labels, "/x"), Choice::Reuse("main".into()));
    let m = map(&[("main", "/a")]);
    assert_eq!(choose_window(&m, &labels, "/x"), Choice::Reuse("repo-1".into()));
}

#[test]
fn choose_window_creates_when_all_windows_busy() {
    let labels = vec!["main".to_string()];
    assert_eq!(choose_window(&map(&[("main", "/a")]), &labels, "/x"), Choice::Create);
    assert_eq!(choose_window(&map(&[]), &[], "/x"), Choice::Create);
}

/// Fake app binary that records its arguments, so the launcher can be exercised end to end.
fn fake_app(dir: &Path) -> (PathBuf, PathBuf) {
    let out = dir.join("args.txt");
    let exe = dir.join("fake app's exe");
    std::fs::write(&exe, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", out.display())).unwrap();
    Command::new("chmod").arg("+x").arg(&exe).status().unwrap();
    (exe, out)
}

fn run_script(script: &str, cwd: &Path, args: &[&str]) -> std::process::Output {
    let d = tempfile::TempDir::new().unwrap();
    let path = d.path().join("git-tools");
    std::fs::write(&path, script).unwrap();
    Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    let out = Command::new(&path).args(args).current_dir(cwd).output().unwrap();
    drop(d);
    out
}

fn wait_for(p: &Path) -> String {
    for _ in 0..50 {
        if let Ok(s) = std::fs::read_to_string(p)
            && !s.is_empty()
        {
            return s;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("app was not launched");
}

#[cfg(unix)]
#[test]
fn unix_launcher_opens_repo_toplevel_from_subdir() {
    let r = TestRepo::new();
    r.write("sub/dir/f.txt", "x");
    let tools = tempfile::TempDir::new().unwrap();
    let (exe, out) = fake_app(tools.path());
    let script = unix_script(exe.to_str().unwrap(), None);
    let res = run_script(&script, &r.path().join("sub/dir"), &["."]);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    let got = wait_for(&out);
    assert_eq!(std::fs::canonicalize(got.trim()).unwrap(), std::fs::canonicalize(r.path()).unwrap());
}

#[cfg(unix)]
#[test]
fn unix_launcher_defaults_to_current_dir() {
    let r = TestRepo::new();
    let tools = tempfile::TempDir::new().unwrap();
    let (exe, out) = fake_app(tools.path());
    let res = run_script(&unix_script(exe.to_str().unwrap(), None), r.path(), &[]);
    assert!(res.status.success());
    assert_eq!(std::fs::canonicalize(wait_for(&out).trim()).unwrap(), std::fs::canonicalize(r.path()).unwrap());
}

#[cfg(unix)]
#[test]
fn unix_launcher_rejects_non_repo_and_missing_dir() {
    let tools = tempfile::TempDir::new().unwrap();
    let (exe, out) = fake_app(tools.path());
    let plain = tempfile::TempDir::new().unwrap();
    let script = unix_script(exe.to_str().unwrap(), None);
    let res = run_script(&script, plain.path(), &["."]);
    assert_eq!(res.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&res.stderr).contains("not a git repository"));
    let res = run_script(&script, plain.path(), &["nope"]);
    assert_eq!(res.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&res.stderr).contains("not a directory"));
    assert!(!out.exists());
}

#[cfg(unix)]
#[test]
fn unix_launcher_help() {
    let res = run_script(&unix_script("/nonexistent", None), Path::new("/"), &["--help"]);
    assert!(res.status.success());
    assert!(String::from_utf8_lossy(&res.stdout).contains("Usage: git-tools"));
}

#[test]
fn unix_script_uses_open_for_mac_bundles() {
    let s = unix_script("/Applications/git-tools.app/Contents/MacOS/git-tools", Some("/Applications/git-tools.app"));
    assert!(s.contains("open -n -a '/Applications/git-tools.app' --args"));
}

#[test]
fn windows_script_starts_exe_detached() {
    let s = windows_script(r"C:\Program Files\git-tools\git-tools.exe");
    assert!(s.contains(r#"start "" "C:\Program Files\git-tools\git-tools.exe" "%TOP%""#));
    assert!(s.contains("rev-parse --show-toplevel"));
    assert!(s.contains("\r\n"));
}
