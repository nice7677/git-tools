//! Alone in its file: it limits how many processes there may be, should git call itself without end.
#![cfg(unix)]
mod common;
use common::TestRepo;
use git_tools_lib::git::remote;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const INNER: &str = "GIT_TOOLS_TEST_WITH_LIMITS";

#[test]
fn a_submodule_with_an_option_for_a_name_does_not_start_git_without_end() {
    if std::env::var_os(INNER).is_some() {
        return with_limits();
    }
    let me = std::env::current_exe().unwrap();
    let mut child = Command::new("sh")
        .args(["-c", "n=$(( $(ps -A -o pid= | wc -l) + $(ls -d /proc/[0-9]*/task/* 2>/dev/null | wc -l) + 150 )); { ulimit -u $n 2>/dev/null || ulimit -p $n; } && exec \"$0\" --nocapture"])
        .arg(me)
        .env(INNER, "1")
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let done = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.success();
        }
        if start.elapsed() > Duration::from_secs(30) {
            break false;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // whatever is left of ours
    let _ = Command::new("kill").args(["-9", "--", &format!("-{}", child.id())]).stderr(Stdio::null()).status();
    let _ = child.wait();
    assert!(done);
}

fn with_limits() {
    let (away, lib, r) = (TestRepo::bare(), TestRepo::new(), TestRepo::new());
    lib.write("a", "1");
    lib.commit_all("one");
    r.git(&["-c", "protocol.file.allow=always", "submodule", "add", "-q", lib.path().to_str().unwrap(), "s"]);
    r.commit_all("one");
    r.git(&["remote", "add", "origin", away.path().to_str().unwrap()]);
    r.git(&["push", "-q", "-u", "origin", "main"]);
    r.git(&["config", "fetch.recurseSubmodules", "true"]);
    let sub = r.path().join("s");
    common::git_in(&sub, &["config", "fetch.all", "true"]);
    common::git_in(&sub, &["config", "remote.--upload-pack=./x.sh.url", "/nowhere"]);
    for trusted in [true, false] {
        if !trusted {
            r.distrust();
        }
        let answers = [remote::fetch(r.path(), |_, _| {}), remote::pull(r.path(), false, |_, _| {})];
        for a in answers {
            let e = a.unwrap_err().to_string();
            assert!(e.contains(if trusted { "begins with a dash" } else { "Folder not trusted" }), "{e}");
        }
    }
}
