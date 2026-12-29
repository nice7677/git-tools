//! A remote may be a folder on this computer. One inside the repository itself came along with it.
#![cfg(unix)]
mod common;
use common::{git_in, TestRepo};
use git_tools_lib::git::{remote, tags};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

const HOOKS: [&str; 6] = ["pre-receive", "update", "post-receive", "post-update", "reference-transaction", "push-to-checkout"];

fn hooks(dir: &Path, ran: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    for h in HOOKS {
        let f = dir.join(h);
        std::fs::write(&f, format!("#!/bin/sh\necho {h} >> '{}'\n", ran.display())).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// `main` is one commit ahead of what is in the repository `at`, whose hooks write their names to the returned file.
fn ahead_of(at: &Path, r: &TestRepo, bare: bool) -> PathBuf {
    std::fs::create_dir_all(at).unwrap();
    git_in(at, if bare { &["init", "-q", "--bare", "-b", "main"] } else { &["init", "-q", "-b", "main"] });
    git_in(at, &["config", "receive.denyCurrentBranch", "updateInstead"]);
    std::fs::write(r.path().join(".git/info/exclude"), "inner*\nlink*\n").unwrap();
    r.write("a.txt", "one\n");
    r.commit_all("one");
    r.git(&["tag", "v1"]);
    r.git(&["push", "-q", at.to_str().unwrap(), "main"]);
    r.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    r.write("a.txt", "two\n");
    r.commit_all("two");
    let ran = r.path().join(".git/ran");
    hooks(&if bare { at.join("hooks") } else { at.join(".git/hooks") }, &ran);
    ran
}

fn set(r: &TestRepo, settings: &[(&str, &str)]) {
    let root = r.path().canonicalize().unwrap();
    let fill = |s: &str| s.replace("{}", root.to_str().unwrap());
    for (k, v) in settings {
        r.git(&["config", "--add", &fill(k), &fill(v)]);
    }
    for (k, v) in [("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"), ("branch.main.remote", "origin"), ("branch.main.merge", "refs/heads/main")] {
        r.git(&["config", k, v]);
    }
}

/// What it is, where the folder lies, the settings.
type Shape = (&'static str, &'static str, Vec<(&'static str, &'static str)>);
type Action = (&'static str, fn(&Path) -> Result<(), String>);
const ACTIONS: [Action; 6] = [
    ("fetch", |p| remote::fetch(p, |_, _| {}).map_err(|e| e.to_string())),
    ("pull", |p| remote::pull(p, false, |_, _| {}).map_err(|e| e.to_string())),
    ("pull with rebase", |p| remote::pull(p, true, |_, _| {}).map_err(|e| e.to_string())),
    ("push a tag", |p| tags::push_tag(p, "origin", "v1", |_, _| {}).map_err(|e| e.to_string())),
    ("push", |p| remote::push(p, "main", "origin", true, false, true, |_, _| {}).map_err(|e| e.to_string())),
    ("push by force", |p| remote::push(p, "main", "origin", false, true, false, |_, _| {}).map_err(|e| e.to_string())),
];

/// Every way to write down a folder in the repository. `{}` is the top of the repository.
#[test]
fn a_remote_inside_the_repository_is_not_used() {
    let far = "https://example.invalid/x.git";
    let shapes: Vec<Shape> = vec![
        ("relative", "inner.git", vec![("remote.origin.url", "./inner.git")]),
        ("without a dot", "inner.git", vec![("remote.origin.url", "inner.git")]),
        ("without .git", "inner.git", vec![("remote.origin.url", "./inner")]),
        ("through ..", "inner.git", vec![("remote.origin.url", ".git/../inner.git")]),
        ("absolute", "inner.git", vec![("remote.origin.url", "{}/inner.git")]),
        ("file://", "inner.git", vec![("remote.origin.url", "file://{}/inner.git")]),
        ("file:// with %", "inner.git", vec![("remote.origin.url", "file://{}/%69nner.git")]),
        ("file://localhost", "inner.git", vec![("remote.origin.url", "file://localhost{}/inner.git")]),
        ("~", "inner.git", vec![("remote.origin.url", "~/../../../../../../../..{}/inner.git")]),
        ("itself", "inner.git", vec![("remote.origin.url", "{}")]),
        ("not bare", "inner", vec![("remote.origin.url", "./inner")]),
        ("its .git", "inner", vec![("remote.origin.url", "./inner/.git")]),
        ("in .git", ".git/inner.git", vec![("remote.origin.url", ".git/inner.git")]),
        ("pushurl", "inner.git", vec![("remote.origin.url", far), ("remote.origin.pushurl", "./inner.git")]),
        ("a second pushurl", "inner.git", vec![("remote.origin.url", far), ("remote.origin.pushurl", "/nowhere"), ("remote.origin.pushurl", "./inner.git")]),
        ("insteadOf", "inner.git", vec![("remote.origin.url", "https://example.invalid/inner.git"), ("url.{}/.insteadOf", "https://example.invalid/")]),
        ("pushInsteadOf", "inner.git", vec![("remote.origin.url", "https://example.invalid/inner.git"), ("url.{}/.pushInsteadOf", "https://example.invalid/")]),
    ];
    let mut bad = vec![];
    for (shape, inner, settings) in shapes {
        let r = TestRepo::new();
        let at = r.path().join(inner);
        let ran = ahead_of(&at, &r, inner.ends_with(".git"));
        set(&r, &settings);
        let before = git_in(&at, &["rev-parse", "main"]);
        for (what, act) in ACTIONS {
            let answer = act(r.path());
            let _ = std::fs::read_to_string(&ran).map(|s| bad.push(format!("{shape}, {what}: ran {}", s.replace('\n', " "))));
            let _ = std::fs::remove_file(&ran);
            // where only the address for pushing is a folder, reading fails for want of the server
            let reads_far = matches!(shape, "pushurl" | "a second pushurl" | "pushInsteadOf") && !what.starts_with("push");
            if !reads_far && !answer.as_ref().is_err_and(|e| e.contains("inside this repository")) {
                bad.push(format!("{shape}, {what}: {answer:?}"));
            }
        }
        if git_in(&at, &["rev-parse", "main"]) != before {
            bad.push(format!("{shape}: pushed"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn neither_through_a_link_nor_from_a_linked_worktree() {
    let r = TestRepo::new();
    let ran = ahead_of(&r.path().join("inner.git"), &r, true);
    let away = tempfile::tempdir().unwrap();
    symlink(r.path(), away.path().join("link")).unwrap();
    set(&r, &[("remote.origin.url", away.path().join("link/inner.git").to_str().unwrap())]);
    assert!(remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}).is_err());
    assert!(!ran.exists(), "through a link");
    r.git(&["config", "remote.origin.url", r.path().join("inner.git").to_str().unwrap()]);
    let wt = away.path().join("wt");
    r.git(&["worktree", "add", "-q", "-b", "w", wt.to_str().unwrap()]);
    assert!(remote::push(&wt, "main", "origin", false, false, false, |_, _| {}).is_err());
    assert!(!ran.exists(), "from a linked worktree");
    // a disk that takes upper and lower case for the same
    if r.path().join("INNER.GIT").exists() {
        r.git(&["config", "remote.origin.url", &r.path().join("INNER.GIT").to_str().unwrap().to_uppercase()]);
        assert!(remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}).is_err());
        assert!(!ran.exists(), "in capitals");
    }
}

/// `branch.<name>.remote` can hold an address itself, and remotes can stand in files of their own.
#[test]
fn neither_does_pull_use_it_under_another_name() {
    for legacy in [false, true] {
        let r = TestRepo::new();
        ahead_of(&r.path().join("inner.git"), &r, true);
        let outside = TestRepo::bare();
        r.git(&["remote", "add", "other", outside.path().to_str().unwrap()]);
        r.git(&["config", "branch.main.merge", "refs/heads/main"]);
        if legacy {
            std::fs::create_dir_all(r.path().join(".git/remotes")).unwrap();
            std::fs::write(r.path().join(".git/remotes/old"), "URL: ./inner.git\nPull: refs/heads/main\n").unwrap();
        }
        r.git(&["config", "branch.main.remote", if legacy { "old" } else { "./inner.git" }]);
        let e = remote::pull(r.path(), false, |_, _| {}).map_err(|e| e.to_string());
        assert!(e.as_ref().is_err_and(|e| e.contains("inside this repository")), "legacy {legacy}: {e:?}");
    }
}

/// An address with a line break must not look like two harmless ones.
#[test]
fn an_address_with_a_line_break_is_not_used() {
    let r = TestRepo::new();
    let ran = ahead_of(&r.path().join("inner.git"), &r, true);
    std::fs::create_dir(r.path().join("inner\n")).unwrap();
    set(&r, &[("remote.origin.url", "inner\n/../inner.git")]);
    assert!(remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}).is_err());
    assert!(!ran.exists());
}

#[test]
fn a_remote_in_another_folder_works_as_ever() {
    for form in ["{}", "file://{}", "relative"] {
        let away = tempfile::tempdir().unwrap();
        let at = away.path().canonicalize().unwrap().join("its.git");
        let r = TestRepo::new();
        let ran = ahead_of(&at, &r, true);
        let url = if form == "relative" {
            // both temporary folders have the same parent
            format!("../{}/its.git", away.path().file_name().unwrap().to_str().unwrap())
        } else {
            form.replace("{}", at.to_str().unwrap())
        };
        set(&r, &[("remote.origin.url", &url)]);
        for (what, act) in ACTIONS {
            act(r.path()).unwrap_or_else(|e| panic!("{url}, {what}: {e}"));
        }
        assert_eq!(git_in(&at, &["rev-parse", "main"]), r.git(&["rev-parse", "main"]));
        assert!(std::fs::read_to_string(ran).unwrap().contains("post-receive"), "the user's own hooks go on");
    }
}

/// A branch that tracks a local one has the remote `.`.
#[test]
fn pull_from_a_local_branch_works_as_ever() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    r.git(&["checkout", "-q", "-b", "feat", "--track", "main"]);
    r.git(&["checkout", "-q", "main"]);
    r.write("a", "2");
    r.commit_all("two");
    r.git(&["checkout", "-q", "feat"]);
    remote::pull(r.path(), false, |_, _| {}).unwrap();
    assert_eq!(r.read("a"), "2");
}

/// What fails here is the connection, not a check of ours.
#[test]
fn a_server_is_asked_as_ever() {
    let r = TestRepo::new();
    ahead_of(&r.path().join("inner.git"), &r, true);
    set(&r, &[("remote.origin.url", "http://127.0.0.1:1/x.git")]);
    for (what, act) in ACTIONS {
        let e = act(r.path()).unwrap_err();
        assert!(!e.contains("inside this repository") && !e.contains("not allowed"), "{what}: {e}");
    }
}

/// `git branch --edit-description` ends every description with a line break. It is no address.
#[test]
fn a_branch_description_is_in_nobodys_way() {
    let away = TestRepo::bare();
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    r.git(&["tag", "v1"]);
    set(&r, &[("remote.origin.url", away.path().to_str().unwrap()), ("branch.main.description", "fix login\n"), ("branch.other.description", "two\nlines\n")]);
    remote::push(r.path(), "main", "origin", true, false, false, |_, _| {}).unwrap();
    for (what, act) in ACTIONS {
        act(r.path()).unwrap_or_else(|e| panic!("{what}: {e}"));
    }
}

/// Every setting that is an address, or stands for one.
#[test]
fn a_line_break_in_any_address_is_refused() {
    for key in ["remote.origin.url", "remote.origin.pushurl", "url.x.insteadOf", "url.x.pushInsteadOf", "branch.main.remote", "branch.main.pushRemote"] {
        let r = TestRepo::new();
        r.write("a", "1");
        r.commit_all("one");
        set(&r, &[("remote.origin.url", "/nowhere")]);
        r.git(&["config", key, "a\nb"]);
        let e = remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}).unwrap_err().to_string();
        assert!(e.contains("line break"), "{key}: {e}");
    }
    // the name of a group can hold none, but stands in front of a dot like any other
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    let away = TestRepo::bare();
    set(&r, &[("remote.origin.url", away.path().to_str().unwrap()), ("branch.a.remote.description", "x\n")]);
    remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}).unwrap();
}

/// The command in a refusal does what it says, for the remote that was refused.
#[test]
fn the_command_in_a_refusal_works() {
    type Case = (&'static str, &'static [(&'static str, &'static str)], bool);
    let cases: [Case; 7] = [
        ("the remote of the branch", &[("remote.up's.url", "./in.git"), ("branch.main.remote", "up's"), ("remote.origin.url", "/nowhere")], true),
        ("the only one", &[("remote.up.url", "./in.git")], true),
        ("origin", &[("remote.a.url", "/nowhere"), ("remote.origin.url", "./in.git")], true),
        ("the same address twice", &[("remote.a.url", "./in.git"), ("remote.b.url", "./in.git"), ("branch.main.remote", "b")], true),
        ("an address in the branch", &[("remote.a.url", "/nowhere"), ("branch.main.remote", "./in.git")], true),
        ("a push", &[("remote.origin.url", "./in.git")], false),
        ("a push with an address of its own", &[("remote.origin.url", "/nowhere"), ("remote.origin.pushurl", "./in.git")], false),
    ];
    for (case, settings, pull) in cases {
        let r = TestRepo::new();
        r.write("a", "1");
        r.commit_all("one");
        let away = TestRepo::bare();
        r.git(&["push", "-q", away.path().to_str().unwrap(), "main"]);
        r.git(&["init", "-q", "--bare", "in.git"]);
        for (k, v) in settings {
            r.git(&["config", k, v]);
        }
        r.git(&["config", "branch.main.merge", "refs/heads/main"]);
        let act = || if pull { remote::pull(r.path(), false, |_, _| {}) } else { remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}) };
        let e = act().unwrap_err().to_string();
        let command = e.rsplit_once(": git ").map(|(_, c)| format!("git {c}")).unwrap().replace("<new address>", away.path().to_str().unwrap());
        let done = std::process::Command::new("sh").args(["-c", &command]).current_dir(r.path()).output().unwrap();
        assert!(done.status.success(), "{case}: {command}: {}", String::from_utf8_lossy(&done.stderr));
        act().unwrap_or_else(|e| panic!("{case}: {command}: {e}"));
    }
}
