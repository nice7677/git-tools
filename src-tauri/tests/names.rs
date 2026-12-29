//! Names that come with a repository (branches, remotes, tags) are only ever names to git, never options.
#![cfg(unix)]
mod common;
use common::TestRepo;
use git_tools_lib::git::types::LogFilter;
use git_tools_lib::git::{branches, content, history, irebase, log, ops, remote, stash, tags};
use std::os::unix::fs::PermissionsExt;

const EXEC: &str = "--exec=./x.sh";
const RECEIVE: &str = "--receive-pack=./x.sh";
const UPLOAD: &str = "--upload-pack=./x.sh";

/// Two commits, `base` on the first one, and a script that leaves `.git/ran`.
fn repo() -> TestRepo {
    let r = TestRepo::new();
    r.write("x.sh", "#!/bin/sh\ntouch \"$(git rev-parse --absolute-git-dir)/ran\"\n");
    std::fs::set_permissions(r.path().join("x.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    r.commit_all("one");
    r.git(&["branch", "base"]);
    r.write("a", "a");
    r.commit_all("two");
    r
}

fn add_config(r: &TestRepo, text: &str) {
    let file = r.path().join(".git/config");
    let old = std::fs::read_to_string(&file).unwrap();
    std::fs::write(file, format!("{old}{text}")).unwrap();
}

fn ran(r: &TestRepo) -> bool {
    r.path().join(".git/ran").exists()
}

#[test]
fn rebase_onto_a_branch_named_like_an_option() {
    let r = repo();
    r.git(&["branch", "-q", "--set-upstream-to=base"]);
    r.git(&["update-ref", &format!("refs/heads/{EXEC}"), "HEAD"]);
    assert!(branches::list_branches(r.path()).unwrap().iter().any(|b| b.name == EXEC), "offered like any other");
    let res = ops::rebase(r.path(), EXEC);
    assert!(!ran(&r), "the script ran");
    assert!(res.unwrap_err().to_string().contains("begins with a dash"));
}

#[test]
fn push_to_a_remote_named_like_an_option() {
    let r = repo();
    r.git(&["tag", "v1"]);
    add_config(&r, &format!("[remote \"{RECEIVE}\"]\n\turl = /nowhere\n"));
    assert_eq!(branches::remotes(r.path()).unwrap(), [RECEIVE], "offered like any other");
    let res = remote::push(r.path(), "main", RECEIVE, true, false, false, |_, _| {});
    assert!(!ran(&r), "the script ran");
    assert!(res.unwrap_err().to_string().contains("begins with a dash"));
}

#[test]
fn push_a_tag_to_a_remote_named_like_an_option() {
    let r = repo();
    r.git(&["tag", "v1"]);
    add_config(&r, &format!("[remote \"{RECEIVE}\"]\n\turl = /nowhere\n"));
    let res = tags::push_tag(r.path(), RECEIVE, "v1", |_, _| {});
    assert!(!ran(&r), "the script ran");
    assert!(res.unwrap_err().to_string().contains("begins with a dash"));
}

/// `git fetch --all` hands every name on to another `git fetch`; `git pull` does so with `fetch.all`.
fn with_remote_like_an_option(fetch_all: bool) -> TestRepo {
    let r = repo();
    let url = r.path().display().to_string();
    add_config(
        &r,
        &format!("[fetch]\n\tall = {fetch_all}\n[remote \"{UPLOAD}\"]\n\turl = {url}\n[remote \"zz\"]\n\turl = {url}\n[branch \"main\"]\n\tremote = zz\n\tmerge = refs/heads/main\n"),
    );
    r
}

#[test]
fn fetch_with_a_remote_named_like_an_option() {
    let r = with_remote_like_an_option(false);
    let res = remote::fetch(r.path(), |_, _| {});
    assert!(!ran(&r), "the script ran");
    assert!(res.unwrap_err().to_string().contains("begins with a dash"));
}

#[test]
fn pull_with_a_remote_named_like_an_option() {
    let r = with_remote_like_an_option(true);
    let res = remote::pull(r.path(), false, |_, _| {});
    assert!(!ran(&r), "the script ran");
    assert!(res.unwrap_err().to_string().contains("begins with a dash"));
}

#[test]
fn log_and_compare_write_no_file() {
    let r = repo();
    let out = r.path().join("out.txt");
    let name = format!("--output={}", out.display());
    let _ = log::load_log(r.path(), &LogFilter { branch: Some(name.clone()), ..Default::default() });
    assert!(!out.exists(), "log");
    let _ = history::compare_branches(r.path(), &name, "HEAD");
    assert!(!out.exists(), "compare");
    let _ = log::changed_files(r.path(), &name);
    assert!(!out.exists(), "files");
    let _ = stash::stash_files(r.path(), &name);
    assert!(!out.exists() && !r.path().join("out.txt^1").exists(), "stash");
}

#[test]
fn every_other_place_refuses_such_a_name() {
    let r = repo();
    r.git(&["update-ref", &format!("refs/heads/{EXEC}"), "HEAD"]);
    r.git(&["update-ref", &format!("refs/remotes/origin/{EXEC}"), "HEAD"]);
    r.git(&["remote", "add", "origin", "/nowhere"]);
    let p = r.path();
    let head = r.git(&["rev-parse", "HEAD"]);
    let refused: Vec<(&str, Option<String>)> = vec![
        ("merge", branches::merge_into_current(p, EXEC).err().map(|e| e.to_string())),
        ("checkout", branches::checkout(p, EXEC, false).err().map(|e| e.to_string())),
        ("checkout remote", branches::checkout(p, &format!("origin/{EXEC}"), true).err().map(|e| e.to_string())),
        ("checkout remote without a remote", branches::checkout(p, "--x/y", true).err().map(|e| e.to_string())),
        ("create", branches::create_branch(p, EXEC, None, false).err().map(|e| e.to_string())),
        ("create from", branches::create_branch(p, "x", Some(EXEC), true).err().map(|e| e.to_string())),
        ("rename", branches::rename_branch(p, EXEC, "x").err().map(|e| e.to_string())),
        ("rename to", branches::rename_branch(p, "base", EXEC).err().map(|e| e.to_string())),
        ("delete", branches::delete_branch(p, EXEC, true).err().map(|e| e.to_string())),
        ("tag", tags::create_tag(p, EXEC, "HEAD", None).err().map(|e| e.to_string())),
        ("tag at", tags::create_tag(p, "t", EXEC, Some("m")).err().map(|e| e.to_string())),
        ("delete tag", tags::delete_tag(p, EXEC).err().map(|e| e.to_string())),
        ("cherry-pick", ops::cherry_pick(p, EXEC).err().map(|e| e.to_string())),
        ("revert", ops::revert(p, EXEC).err().map(|e| e.to_string())),
        ("reset", log::reset(p, EXEC, "soft").err().map(|e| e.to_string())),
        ("revision", log::checkout_revision(p, EXEC).err().map(|e| e.to_string())),
        ("files", log::changed_files(p, EXEC).err().map(|e| e.to_string())),
        ("compare", history::compare_branches(p, "HEAD", EXEC).err().map(|e| e.to_string())),
        ("content", content::file_content(p, Some(EXEC), "a").err().map(|e| e.to_string())),
        ("interactive rebase", irebase::rebase_todo(p, EXEC).err().map(|e| e.to_string())),
        ("stash files", stash::stash_files(p, EXEC).err().map(|e| e.to_string())),
        ("stash apply", stash::stash_apply(p, EXEC, false).err().map(|e| e.to_string())),
        ("stash drop", stash::stash_drop(p, EXEC).err().map(|e| e.to_string())),
    ];
    let wrong: Vec<_> = refused.iter().filter(|(_, e)| !e.as_deref().is_some_and(|e| e.contains("begins with a dash"))).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(!ran(&r), "the script ran");
    assert_eq!(r.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn dashes_elsewhere_in_a_name_are_fine() {
    let r = repo();
    branches::create_branch(r.path(), "a--exec=b", Some("base"), true).unwrap();
    ops::rebase(r.path(), "main").unwrap();
    branches::checkout(r.path(), "main", false).unwrap();
    branches::merge_into_current(r.path(), "a--exec=b").unwrap();
    branches::delete_branch(r.path(), "a--exec=b", false).unwrap();
}
