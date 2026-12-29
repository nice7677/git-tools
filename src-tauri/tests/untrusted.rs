//! Before a folder is trusted nothing it brings along is run, and nothing in it is changed.
#![cfg(unix)]
mod common;
use common::{git_in, program, TestRepo};
use git_tools_lib::git::types::LogFilter;
use git_tools_lib::git::*;
use std::path::Path;

/// Two commits and a changed file, `ran` empty.
fn repo() -> TestRepo {
    let r = TestRepo::new();
    r.write(".gitattributes", "*.txt diff=x merge=x filter=x\n");
    r.write("a.txt", "one\ntwo\n");
    r.commit_all("one");
    r.git(&["branch", "base"]);
    r.write("a.txt", "one\n2\n");
    r.commit_all("two");
    r.git(&["tag", "v1"]);
    r.write("a.txt", "one\n3\n");
    r.write("new.txt", "new\n");
    r
}

fn ran(r: &TestRepo) -> String {
    std::fs::read_to_string(r.path().join(".git/ran")).unwrap_or_default().replace('\n', " ")
}

type Step = (&'static str, fn(&Path) -> Result<(), String>);

fn s<T>(r: git_tools_lib::error::GitResult<T>) -> Result<(), String> {
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// What a window reads.
fn reads() -> Vec<Step> {
    vec![
        ("status", |p| s(status::status(p))),
        ("head", |p| s(branches::head_info(p))),
        ("branches", |p| s(branches::list_branches(p))),
        ("remotes", |p| s(branches::remotes(p))),
        ("tags", |p| s(tags::list_tags(p))),
        ("log", |p| s(log::load_log(p, &LogFilter::default()))),
        ("commit files", |p| s(log::changed_files(p, "main"))),
        ("operation", |p| s(ops::operation_state(p))),
        ("merge message", |p| s(ops::merge_message(p))),
        ("history", |p| s(history::file_history(p, "a.txt", 0))),
        ("compare", |p| s(history::compare_branches(p, "base", "main"))),
        ("blame", |p| s(blame::blame(p, "a.txt"))),
        ("hunks", |p| s(partial::file_hunks(p, "a.txt"))),
        ("content", |p| s(content::file_content(p, Some("HEAD"), "a.txt"))),
        ("message", |p| s(commit::last_commit_message(p))),
        ("stashes", |p| s(stash::stash_list(p))),
        ("outgoing", |p| s(remote::outgoing_commits(p))),
        ("conflicts", |p| s(conflicts::conflict_sides(p))),
        ("todo", |p| s(irebase::rebase_todo(p, "main"))),
    ]
}

/// What changes the repository or talks to another one.
fn changes() -> Vec<Step> {
    vec![
        ("commit", |p| s(commit::commit(p, "m", &["a.txt".into()], false))),
        ("commit lines", |p| s(partial::commit_partial(p, "m", false, &["a.txt".into()], &[]))),
        ("add", |p| s(commit::add_to_vcs(p, &["new.txt".into()]))),
        ("rollback", |p| s(commit::rollback(p, &[types::FileChange { path: "a.txt".into(), orig_path: None, kind: types::ChangeKind::Modified }]))),
        ("delete", |p| s(commit::delete_unversioned(p, &["new.txt".into()]))),
        ("stash", |p| s(stash::stash_save(p, None, true))),
        ("create branch", |p| s(branches::create_branch(p, "x", None, true))),
        ("checkout", |p| s(branches::checkout(p, "base", false))),
        ("delete branch", |p| s(branches::delete_branch(p, "base", true))),
        ("merge", |p| s(branches::merge_into_current(p, "base"))),
        ("rebase", |p| s(ops::rebase(p, "base"))),
        ("cherry-pick", |p| s(ops::cherry_pick(p, "base"))),
        ("revert", |p| s(ops::revert(p, "main"))),
        ("reset", |p| s(log::reset(p, "base", "mixed"))),
        ("tag", |p| s(tags::create_tag(p, "t", "main", None))),
        ("resolve", |p| s(conflicts::resolve_conflict(p, "a.txt", "x\n"))),
        ("accept", |p| s(conflicts::accept_side(p, &["a.txt".into()], "ours"))),
        ("fetch", |p| s(remote::fetch(p, |_, _| {}))),
        ("pull", |p| s(remote::pull(p, false, |_, _| {}))),
        ("push", |p| s(remote::push(p, "main", "origin", false, false, false, |_, _| {}))),
        ("push tag", |p| s(tags::push_tag(p, "origin", "v1", |_, _| {}))),
    ]
}

const SETTINGS: [&str; 46] = [
    "core.fsmonitor", "core.sshCommand", "core.askPass", "core.pager", "core.editor", "core.gitProxy", "core.alternateRefsCommand", "sequence.editor",
    "credential.helper", "credential.https://x.helper", "diff.external", "diff.x.textconv", "diff.x.command", "diff.submodule", "merge.x.driver",
    "difftool.x.cmd", "mergetool.x.cmd", "gpg.program", "gpg.ssh.program", "gpg.ssh.defaultKeyCommand", "remote.origin.uploadpack", "remote.origin.receivepack",
    "remote.origin.vcs", "remote.origin.promisor", "remote.origin.proxy", "submodule.x.update", "submodule.recurse", "filter.x.clean", "filter.x.smudge", "filter.x.process",
    "filter.a=b.c.clean", "filter.lfs.process", "lfs.customtransfer.x.path", "lfs.url", "trailer.x.command", "trailer.x.cmd", "protocol.ext.allow", "include.path",
    "includeIf.gitdir:/.path", "http.proxy", "uploadpack.packObjectsHook", "pager.log", "interactive.diffFilter", "web.browser", "extensions.partialClone", "some.unknownSetting",
];

/// The program in every setting that names one, and in those nobody knows.
#[test]
fn no_setting_runs_a_program() {
    let mut bad = vec![];
    std::thread::scope(|t| {
        let all: Vec<_> = SETTINGS.chunks(12).map(|keys| t.spawn(move || {
            let mut bad = vec![];
            for key in keys {
                let r = repo();
                let mark = r.path().join(".git/ran");
                let evil = program(&r.path().join(".git/x.sh"), &mark, key, "[ $# = 0 ] || { cat \"$1\" 2>/dev/null; exit 0; }; cat");
                r.git(&["config", "remote.origin.url", "ssh://nobody@example.invalid/x"]);
                r.git(&["config", key, &evil]);
                let _ = std::fs::remove_file(&mark);
                r.distrust();
                for (what, step) in reads().into_iter().chain(changes()) {
                    let _ = step(r.path());
                    if mark.exists() {
                        bad.push(format!("{key}: {what} ran it"));
                        std::fs::remove_file(&mark).unwrap();
                    }
                }
            }
            bad
        })).collect();
        all.into_iter().for_each(|h| bad.extend(h.join().unwrap()));
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn no_hook_is_run() {
    let r = repo();
    for h in ["pre-commit", "commit-msg", "prepare-commit-msg", "post-commit", "post-checkout", "post-merge", "pre-push", "pre-rebase", "reference-transaction", "post-index-change", "fsmonitor-watchman", "post-rewrite"] {
        program(&r.path().join(".git/hooks").join(h), &r.path().join(".git/ran"), h, "");
    }
    r.distrust();
    for (what, step) in reads().into_iter().chain(changes()) {
        let _ = step(r.path());
        assert_eq!(ran(&r), "", "{what}");
    }
}

/// The settings that ordinary clones have do not hide anything.
#[test]
fn an_ordinary_folder_can_be_looked_at_but_not_changed() {
    let r = repo();
    for (k, v) in [
        ("remote.origin.url", "git@github.com:a/b.git"), ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"), ("branch.main.remote", "origin"), ("branch.main.merge", "refs/heads/main"),
        ("pull.rebase", "true"), ("core.ignorecase", "true"), ("core.autocrlf", "input"), ("submodule.lib.url", "https://example.com/x"), ("lfs.repositoryformatversion", "0"),
        ("branch.main.vscode-merge-base", "origin/main"),
    ] {
        r.git(&["config", k, v]);
    }
    r.distrust();
    let state = || (r.git(&["for-each-ref"]), r.git(&["rev-parse", "HEAD"]), r.git(&["ls-files", "-s"]), r.read("a.txt"), r.read("new.txt"));
    let before = state();
    for (what, step) in reads() {
        step(r.path()).unwrap_or_else(|e| panic!("{what}: {e}"));
    }
    assert_eq!(status::status(r.path()).unwrap().len(), 2);
    assert_eq!(log::load_log(r.path(), &LogFilter::default()).unwrap().len(), 2);
    for (what, step) in changes() {
        let e = step(r.path()).expect_err(what);
        assert!(e.starts_with("Folder not trusted: this action"), "{what}: {e}");
        assert_eq!(state(), before, "{what}");
    }
}

/// Where even reading could run something, the window must hear so instead of getting an empty repository.
#[test]
fn a_refusal_to_read_is_told() {
    let r = repo();
    r.git(&["config", "filter.x.clean", "cat"]);
    r.distrust();
    for (what, step) in reads().into_iter().filter(|(w, _)| ["status", "head", "branches", "log"].contains(w)) {
        let e = step(r.path()).expect_err(what);
        assert!(e.starts_with("Folder not trusted: its Git settings") && e.contains("filter.x.clean"), "{what}: {e}");
    }
    assert!(open_repo(r.path()).is_ok(), "it can be opened, to ask about it");
}

/// Git looks for changes in submodules by itself, with their own settings.
#[test]
fn a_submodule_brings_nothing_to_run() {
    let r = repo();
    let sub = r.path().join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "t"], &["config", "user.email", "t@example.com"]] {
        git_in(&sub, args);
    }
    std::fs::write(sub.join("s.txt"), "same\n").unwrap();
    std::fs::write(sub.join(".gitattributes"), "*.txt filter=x\n").unwrap();
    git_in(&sub, &["add", "."]);
    git_in(&sub, &["commit", "-q", "-m", "s"]);
    r.git(&["-c", "advice.addEmbeddedRepo=false", "add", "sub"]);
    r.git(&["commit", "-q", "-m", "three"]);
    let mark = r.path().join(".git/ran");
    let evil = program(&r.path().join(".git/x.sh"), &mark, "submodule", "cat");
    git_in(&sub, &["config", "filter.x.clean", &evil]);
    git_in(&sub, &["config", "core.fsmonitor", &evil]);
    r.distrust();
    for (what, step) in reads().into_iter().chain(changes()) {
        // only the time differs, so git would have to read it
        std::fs::File::options().write(true).open(sub.join("s.txt")).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(5000)).unwrap();
        let _ = step(r.path());
        assert_eq!(ran(&r), "", "{what}");
    }
}

/// A partial clone fetches an object that is missing as soon as it is read.
#[test]
fn a_missing_object_is_not_fetched() {
    for missing in ["HEAD^{tree}", "HEAD:a.txt"] {
        let r = repo();
        let mark = r.path().join(".git/ran");
        let hash = r.git(&["rev-parse", missing]).trim().to_string();
        let evil = program(&r.path().join(".git/x.sh"), &mark, "ssh", "exit 1");
        for (k, v) in [("core.repositoryformatversion", "1"), ("extensions.partialClone", "origin"), ("remote.origin.promisor", "true"), ("remote.origin.url", "ssh://x/y"), ("core.sshCommand", &evil)] {
            r.git(&["config", k, v]);
        }
        std::fs::remove_file(r.path().join(".git/objects").join(&hash[..2]).join(&hash[2..])).unwrap();
        r.distrust();
        assert!(open_repo(r.path()).is_ok());
        for (what, step) in reads() {
            let _ = step(r.path());
            assert_eq!(ran(&r), "", "{missing}: {what}");
        }
    }
}

/// A repository next to this one may have come in the same download. Nothing tells it from the user's own, so trust decides.
#[test]
fn a_remote_next_to_the_folder_waits_for_trust() {
    let r = repo();
    let away = tempfile::tempdir().unwrap();
    let at = away.path().join("x.git");
    std::fs::create_dir(&at).unwrap();
    git_in(&at, &["init", "-q", "--bare", "-b", "main"]);
    program(&at.join("hooks/post-receive"), &r.path().join(".git/ran"), "post-receive", "");
    // both temporary folders have the same parent
    r.git(&["remote", "add", "origin", &format!("../{}/x.git", away.path().file_name().unwrap().to_str().unwrap())]);
    let push = || s(remote::push(r.path(), "main", "origin", false, false, false, |_, _| {}));
    r.distrust();
    assert!(push().is_err_and(|e| e.starts_with("Folder not trusted")));
    assert_eq!(ran(&r), "");
    std::fs::remove_file(r.path().join(".git/untrusted-by-the-test")).unwrap();
    push().unwrap();
    assert_eq!(ran(&r), "post-receive ");
}

/// Trust brings back everything the repository asks for.
#[test]
fn a_trusted_folder_uses_its_filters_and_hooks() {
    let r = repo();
    r.git(&["config", "filter.x.clean", "tr a-z A-Z"]);
    program(&r.path().join(".git/hooks/post-commit"), &r.path().join(".git/ran"), "post-commit", "");
    commit::commit(r.path(), "x", &["a.txt".into()], false).unwrap();
    assert_eq!(r.git(&["show", "HEAD:a.txt"]), "ONE\n3\n");
    assert_eq!(ran(&r), "post-commit ");
}
