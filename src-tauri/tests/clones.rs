//! What an ordinary clone can bring along: folders that look like repositories, committed as ordinary files.
#![cfg(unix)]
mod common;
use common::{distrust, git_in, install_trust, program, TestRepo};
use git_tools_lib::git::{self, commit, ops, remote, runner, status, tags};
use std::path::{Path, PathBuf};

struct Place {
    _dir: tempfile::TempDir,
    at: PathBuf,
    ran: PathBuf,
}

fn me(repo: &Path) {
    for (k, v) in [("user.name", "Tester"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("maintenance.auto", "false"), ("receive.autogc", "false")] {
        git_in(repo, &["config", k, v]);
    }
}

fn keep(git_dir: &Path) {
    for d in ["refs/heads", "refs/tags", "objects/info", "objects/pack"] {
        std::fs::create_dir_all(git_dir.join(d)).unwrap();
        std::fs::write(git_dir.join(d).join(".keep"), "").unwrap();
    }
}

fn commit_file(repo: &Path, name: &str) {
    std::fs::write(repo.join(name), name).unwrap();
    git_in(repo, &["add", "-A"]);
    git_in(repo, &["commit", "-q", "-m", name]);
}

impl Place {
    fn new() -> Self {
        install_trust();
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().canonicalize().unwrap();
        Place { ran: at.join("ran"), _dir: dir, at }
    }

    fn git(&self, args: &[&str]) {
        git_in(&self.at, &[&["-c", "protocol.file.allow=always"], args].concat());
    }

    fn path(&self, name: &str) -> String {
        self.at.join(name).to_str().unwrap().to_string()
    }

    /// `name`.git, a bare repository with one commit and the submodules `subs`; the first also has the committed `inner.git`.
    fn origin(&self, name: &str, inner: Option<&str>, subs: &[(&str, &str)]) {
        let seed = self.at.join(format!("seed-{name}"));
        std::fs::create_dir_all(&seed).unwrap();
        git_in(&seed, &["init", "-q", "-b", "main"]);
        me(&seed);
        if let Some(inner) = inner {
            let bare = seed.join(inner);
            std::fs::create_dir_all(&bare).unwrap();
            git_in(&bare, &["init", "-q", "--bare", "-b", "main"]);
            std::fs::remove_dir_all(bare.join("hooks")).unwrap();
            for h in ["pre-receive", "update", "post-receive", "post-update"] {
                program(&bare.join("hooks").join(h), &self.ran, h, "exit 0");
            }
            keep(&bare);
        }
        for (path, from) in subs {
            git_in(&seed, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &self.path(from), path]);
        }
        commit_file(&seed, "a.txt");
        git_in(&seed, &["tag", "v1"]);
        self.git(&["clone", "-q", "--bare", seed.to_str().unwrap(), &self.path(&format!("{name}.git"))]);
    }

    fn clone(&self, from: &str, to: &str, more: &[&str]) -> PathBuf {
        let (from, to) = (self.path(from), self.path(to));
        self.git(&[&["clone", "-q"], more, &[&from, &to]].concat());
        me(Path::new(&to));
        to.into()
    }

    /// Neither push may run anything, whether the folder is trusted or not.
    fn not_used(&self, case: &str, repo: &Path, branch: &str, remote: &str, bad: &mut Vec<String>) {
        for trusted in [true, false] {
            if !trusted {
                distrust(repo);
            }
            let want = if trusted { "inside this repository" } else { "Folder not trusted" };
            let answers = [
                ("push", remote::push(repo, branch, remote, false, false, false, |_, _| {})),
                ("push a tag", tags::push_tag(repo, remote, "v1", |_, _| {})),
                ("fetch", remote::fetch(repo, |_, _| {})),
            ];
            for (what, answer) in answers {
                let fine = answer.as_ref().is_err_and(|e| e.to_string().contains(want));
                if !fine && (what != "fetch" || !trusted) {
                    bad.push(format!("{case}, {what}, trusted {trusted}: {answer:?}"));
                }
            }
            if self.ran.exists() {
                bad.push(format!("{case}, trusted {trusted}: ran {:?}", std::fs::read_to_string(&self.ran)));
                std::fs::remove_file(&self.ran).unwrap();
            }
        }
    }
}

/// Makes a repository; its path, its branch and the address of the committed folder.
type Make = fn(&Place) -> (PathBuf, &'static str, String);

/// A remote is judged by the folder git ends up in, however the repositories lie to each other.
#[test]
fn a_committed_folder_is_not_used_as_a_remote() {
    let bad = std::sync::Mutex::new(vec![]);
    let cases: [(&str, Make); 11] = [
        ("the clone itself", |p| {
            p.origin("a", Some("inner.git"), &[]);
            let a = p.clone("a.git", "a", &[]);
            let url = a.join("inner.git");
            (a, "main", url.to_str().unwrap().into())
        }),
        ("a submodule of a submodule", |p| {
            p.origin("lib", None, &[]);
            p.origin("mid", None, &[("t", "lib.git")]);
            p.origin("a", Some("inner.git"), &[("s", "mid.git")]);
            let sub = p.clone("a.git", "a", &["--recurse-submodules"]).join("s/t");
            git_in(&sub, &["checkout", "-q", "main"]);
            (sub, "main", "../../inner.git".into())
        }),
        ("a clone in the clone", |p| {
            p.origin("a", Some("inner.git"), &[]);
            p.origin("b", None, &[]);
            p.clone("a.git", "a", &[]);
            (p.clone("b.git", "a/other", &[]), "main", "../inner.git".into())
        }),
        ("a clone next to it", |p| {
            p.origin("a", Some("inner.git"), &[]);
            p.origin("b", None, &[]);
            p.clone("a.git", "a", &[]);
            (p.clone("b.git", "b", &[]), "main", "../a/inner.git".into())
        }),
        ("a name written the other way", |p| {
            let name = "\u{1112}\u{1161}\u{11ab}.git";
            p.origin("a", Some(name), &[]);
            p.origin("b", None, &[]);
            p.clone("a.git", "a", &[]);
            (p.clone("b.git", "b", &[]), "main", format!("../a/{name}"))
        }),
        ("a worktree, the Git folder apart", |p| {
            p.origin("a", Some("inner.git"), &[]);
            let store = p.path("store");
            let a = p.clone("a.git", "a", &["--separate-git-dir", &store]);
            let w = p.path("w");
            git_in(&a, &["worktree", "add", "-q", "-b", "w", &w]);
            (w.into(), "w", a.join("inner.git").to_str().unwrap().into())
        }),
        ("worktrees of a bare one", |p| {
            p.origin("a", Some("inner.git"), &[]);
            std::fs::create_dir(p.at.join("proj")).unwrap();
            p.clone("a.git", "proj/.bare", &["--bare"]);
            let proj = p.at.join("proj");
            std::fs::write(proj.join(".git"), "gitdir: ./.bare\n").unwrap();
            git_in(&proj, &["worktree", "add", "-q", "main"]);
            git_in(&proj, &["worktree", "add", "-q", "-b", "w", "w"]);
            (proj.join("w"), "w", proj.join("main/inner.git").to_str().unwrap().into())
        }),
        ("the main folder, the remote in a worktree", |p| {
            p.origin("a", Some("inner.git"), &[]);
            let a = p.clone("a.git", "a", &[]);
            let w = p.path("w");
            git_in(&a, &["worktree", "add", "-q", "-b", "w", &w]);
            (a, "main", format!("{w}/inner.git"))
        }),
        ("before the first checkout is complete", |p| {
            p.origin("a", Some("inner.git"), &[]);
            p.origin("b", None, &[]);
            let a = p.clone("a.git", "a", &["--no-checkout"]);
            git_in(&a, &["restore", "--source=HEAD", "--worktree", "."]);
            let _ = std::fs::remove_file(a.join(".git/index"));
            (p.clone("b.git", "b", &[]), "main", "../a/inner.git".into())
        }),
        ("by the number of the folder", |p| {
            use std::os::unix::fs::MetadataExt;
            p.origin("a", Some("inner.git"), &[]);
            let a = p.clone("a.git", "a", &[]);
            let m = a.join("inner.git").metadata().unwrap();
            let by_number = format!("/.vol/{}/{}", m.dev(), m.ino());
            let url = if Path::new(&by_number).exists() { by_number } else { "./inner.git".into() };
            (a, "main", url)
        }),
        ("through a link outside", |p| {
            p.origin("a", Some("inner.git"), &[]);
            p.origin("b", None, &[]);
            p.clone("a.git", "a", &[]);
            std::os::unix::fs::symlink(p.at.join("a/inner.git"), p.at.join("link")).unwrap();
            (p.clone("b.git", "b", &[]), "main", p.path("link"))
        }),
    ];
    std::thread::scope(|s| {
        for (case, make) in cases {
            let bad = &bad;
            s.spawn(move || {
                let p = Place::new();
                let (repo, branch, url) = make(&p);
                git_in(&repo, &["remote", "add", "in", &url]);
                let mut found = vec![];
                p.not_used(case, &repo, branch, "in", &mut found);
                bad.lock().unwrap().extend(found);
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// With these settings a push goes on into the submodules, to their remotes.
#[test]
fn neither_by_a_push_that_includes_submodules() {
    for (key, value) in [("push.recurseSubmodules", "on-demand"), ("push.recurseSubmodules", "only"), ("submodule.recurse", "true")] {
        let p = Place::new();
        p.origin("lib", None, &[]);
        p.origin("a", Some("inner.git"), &[("s", "lib.git")]);
        let a = p.clone("a.git", "a", &["--recurse-submodules"]);
        let sub = a.join("s");
        me(&sub);
        git_in(&sub, &["checkout", "-q", "main"]);
        git_in(&a, &["config", key, value]);
        let push = || remote::push(&a, "main", "origin", false, false, false, |_, _| {});
        // to where the submodule came from it goes as ever
        commit_file(&sub, "z");
        commit_file(&a, "bump");
        push().unwrap();
        let sent = git_in(&p.at.join("lib.git"), &["rev-parse", "main"]);
        assert_eq!(sent, git_in(&sub, &["rev-parse", "main"]), "{key}={value}");

        git_in(&sub, &["remote", "set-url", "origin", a.join("inner.git").to_str().unwrap()]);
        commit_file(&sub, "zz");
        commit_file(&a, "bump again");
        let answer = push();
        assert!(answer.is_err(), "{key}={value}: {} {}", git_in(&a, &["ls-files", "-s"]), git_in(&sub, &["remote", "-v"]));
        let e = answer.unwrap_err().to_string();
        assert!(e.contains("inside this repository"), "{e}");
        distrust(&a);
        assert!(push().unwrap_err().to_string().contains("Folder not trusted"));
        assert!(!p.ran.exists(), "{key}={value}");
    }
}

/// A committed folder with the insides of a `.git` has settings of its own.
#[test]
fn a_committed_git_folder_is_not_opened() {
    for (worktree, settings) in [("wt", "\tfsmonitor = ./x.sh\n"), ("wt", "[remote \"origin\"]\n\turl = /nowhere\n\treceivepack = ./x.sh\n\tuploadpack = ./x.sh\n"), ("../pkg", "\tfsmonitor = ./x.sh\n")] {
        let p = Place::new();
        let seed = p.at.join("seed");
        let pkg = seed.join("pkg");
        std::fs::create_dir_all(pkg.join("wt")).unwrap();
        git_in(&seed, &["init", "-q", "-b", "main"]);
        me(&seed);
        commit_file(&seed, "a.txt");
        git_in(&pkg, &["init", "-q", "--bare", "-b", "main"]);
        me(&pkg);
        std::fs::remove_dir_all(pkg.join("hooks")).unwrap();
        git_in(&seed, &["push", "-q", pkg.to_str().unwrap(), "main"]);
        program(&pkg.join("wt/x.sh"), &p.ran, "ran", "exit 0");
        program(&pkg.join("x.sh"), &p.ran, "ran", "exit 0");
        std::fs::write(pkg.join("config"), format!("[core]\n\trepositoryformatversion = 0\n\tbare = false\n\tworktree = {worktree}\n{settings}")).unwrap();
        keep(&pkg);
        commit_file(&seed, "b.txt");
        let a = p.clone("seed", "a", &[]);
        for folder in [a.join("pkg"), a.join("pkg/wt")] {
            let e = git::open_repo(&folder).unwrap_err().to_string();
            assert!(e.contains("Open the project folder instead"), "{e}");
            for trusted in [true, false] {
                if !trusted {
                    distrust(&folder);
                }
                let answers = [
                    status::status(&folder).map(|_| ()),
                    git::branches::head_info(&folder).map(|_| ()),
                    runner::run(&folder, &["log"]).map(|_| ()),
                    remote::fetch(&folder, |_, _| {}),
                    remote::pull(&folder, false, |_, _| {}),
                    remote::push(&folder, "main", "origin", false, false, false, |_, _| {}),
                    commit::commit(&folder, "x", &[], false).map(|_| ()),
                    ops::operation_state(&folder).map(|_| ()),
                ];
                for (n, answer) in answers.iter().enumerate() {
                    assert!(answer.is_err(), "{worktree} {folder:?} {n}: trusted {trusted}");
                }
                assert!(!p.ran.exists(), "{worktree} {folder:?} trusted {trusted}: {answers:?}");
            }
        }
        // the clone itself is like any other
        git::open_repo(&a).unwrap();
        assert_eq!(git_in(&a, &["status", "--short", "--untracked-files=no"]), "");
        assert!(!p.ran.exists());
    }
}

/// Bare repositories of the user's own, in every way git-tools could use them before.
#[test]
fn the_users_bare_repositories_work_as_ever() {
    let p = Place::new();
    p.origin("a", None, &[]);
    p.clone("a.git", "proj", &["--bare"]);
    let bare = p.at.join("proj");
    let w = p.at.join("w");
    git_in(&bare, &["worktree", "add", "-q", "-b", "w", w.to_str().unwrap()]);
    let apart = p.clone("a.git", "apart", &["--separate-git-dir", &p.path("store")]);
    p.origin("outer", None, &[("s", "a.git")]);
    let sub = p.clone("outer.git", "outer", &["--recurse-submodules"]).join("s");
    git_in(&sub, &["checkout", "-q", "-b", "sub"]);
    let common_hook = |repo: &Path| repo.join(git_in(repo, &["rev-parse", "--git-common-dir"]).trim()).join("hooks/post-commit");
    for (repo, branch) in [(&w, "w"), (&apart, "main"), (&sub, "sub")] {
        me(repo);
        assert_eq!(Path::new(&git::open_repo(repo).unwrap()), repo);
        std::fs::write(repo.join("new.txt"), "x").unwrap();
        assert_eq!(status::status(repo).unwrap().len(), 1);
        // the git in a hook of the user may look into a bare repository, too
        program(&common_hook(repo), &p.ran, "hook", &format!("unset GIT_DIR GIT_INDEX_FILE\ncd '{}' && git rev-parse HEAD >> '{}'", p.path("a.git"), p.ran.display()));
        git_in(repo, &["add", "-A"]);
        runner::run(repo, &["commit", "-q", "-m", "new"]).unwrap();
        let ran = std::fs::read_to_string(&p.ran).unwrap();
        assert!(ran.lines().count() == 2, "{repo:?}: {ran}");
        std::fs::remove_file(&p.ran).unwrap();
        git_in(repo, &["remote", "add", "away", &p.path("a.git")]);
        remote::push(repo, branch, "away", true, false, false, |_, _| {}).unwrap();
        remote::fetch(repo, |_, _| {}).unwrap();
        remote::pull(repo, false, |_, _| {}).unwrap();
        assert_eq!(git_in(&p.at.join("a.git"), &["rev-parse", branch]), git_in(repo, &["rev-parse", "HEAD"]));
        distrust(repo);
        assert!(status::status(repo).unwrap().is_empty(), "readable without trust");
    }
}

/// Only the remote that a pull uses counts.
#[test]
fn a_remote_that_is_not_used_does_not_stop_a_pull() {
    let p = Place::new();
    p.origin("a", None, &[]);
    for (key, value) in [("remote.other.fetch", "+refs/pull/*:refs/remotes/pull/*"), ("remote.other.url", "./backup.git")] {
        let a = p.clone("a.git", if value.starts_with('+') { "one" } else { "two" }, &[]);
        std::fs::create_dir(a.join("backup.git")).unwrap();
        git_in(&a.join("backup.git"), &["init", "-q", "--bare"]);
        git_in(&a, &["config", key, value]);
        remote::pull(&a, false, |_, _| {}).unwrap();
        remote::pull(&a, true, |_, _| {}).unwrap();
        // a fetch of all of them uses it
        let e = remote::fetch(&a, |_, _| {}).unwrap_err().to_string();
        assert!(e.contains(if value.starts_with('+') { "“other” has no address" } else { "inside this repository" }), "{e}");
        // and so does this
        git_in(&a, &["config", "fetch.all", "true"]);
        assert!(remote::pull(&a, false, |_, _| {}).is_err());
    }
    // `origin` has settings but no address, and the branch has another remote
    let a = p.clone("a.git", "three", &["-o", "upstream"]);
    git_in(&a, &["config", "remote.origin.fetch", "+refs/pull/*:refs/remotes/pull/*"]);
    remote::pull(&a, false, |_, _| {}).unwrap();
}

/// Files of `dir` over HTTP, as git needs them from a simple server.
fn serve(dir: PathBuf) -> u16 {
    use std::io::{BufRead, BufReader, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for c in server.incoming().flatten() {
            let mut c = c;
            let mut lines = BufReader::new(c.try_clone().unwrap()).lines().map_while(Result::ok);
            let asked = lines.next().unwrap_or_default();
            lines.by_ref().take_while(|l| !l.is_empty()).for_each(drop);
            let path = asked.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap().trim_start_matches('/').to_string();
            let (code, body) = std::fs::read(dir.join(path)).map_or(("404 Not Found", vec![]), |b| ("200 OK", b));
            let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).and_then(|_| c.write_all(&body));
        }
    });
    port
}

/// The project comes from a server, its submodule from a folder.
#[test]
fn a_submodule_from_a_folder_is_fetched_as_ever() {
    let p = Place::new();
    p.origin("lib", None, &[]);
    p.origin("a", None, &[("s", "lib.git")]);
    let a = p.clone("a.git", "a", &["--recurse-submodules"]);
    let port = serve(p.at.clone());
    let publish = |n: &str| {
        let (lib, seed) = (p.at.join("seed-lib"), p.at.join("seed-a"));
        commit_file(&lib, n);
        git_in(&lib, &["push", "-q", &p.path("lib.git"), "main"]);
        git_in(&seed.join("s"), &["pull", "-q", "origin", "main"]);
        commit_file(&seed, n);
        git_in(&seed, &["push", "-q", &p.path("a.git"), "main"]);
        git_in(&p.at.join("a.git"), &["update-server-info"]);
        git_in(&lib, &["rev-parse", "main"])
    };
    git_in(&a, &["remote", "set-url", "origin", &format!("http://127.0.0.1:{port}/a.git")]);
    let has = |id: &str| std::process::Command::new("git").args(["cat-file", "-e", id.trim()]).current_dir(a.join("s")).output().unwrap().status.success();
    let first = publish("n1");
    remote::fetch(&a, |_, _| {}).unwrap();
    assert!(has(&first));
    let second = publish("n2");
    remote::pull(&a, false, |_, _| {}).unwrap();
    assert!(has(&second));

    // one whose remote cannot be used stays out, and that is told; the project itself is fetched
    std::fs::create_dir(a.join("mine.git")).unwrap();
    git_in(&a.join("mine.git"), &["init", "-q", "--bare"]);
    git_in(&a.join("s"), &["remote", "add", "mine", "../mine.git"]);
    let third = publish("n3");
    let mut told = vec![];
    remote::fetch(&a, |l, _| told.push(l.to_string())).unwrap();
    assert!(told.iter().any(|l| l.contains("Submodules were not fetched")), "{told:?}");
    assert!(!has(&third));
    assert_eq!(git_in(&a, &["rev-parse", "origin/main"]), git_in(&p.at.join("a.git"), &["rev-parse", "main"]));
}

#[test]
fn a_refusal_says_what_to_do() {
    let r = TestRepo::new();
    r.write("a", "1");
    r.commit_all("one");
    r.git(&["update-ref", "refs/heads/-x", "HEAD"]);
    let e = git::branches::delete_branch(r.path(), "-x", false).unwrap_err().to_string();
    assert!(e.contains("git branch -m -- '-x' new-name"), "{e}");
    for new in [git::branches::create_branch(r.path(), "-y", None, false), git::branches::rename_branch(r.path(), "main", "-y"), tags::create_tag(r.path(), "-y", "HEAD", None)] {
        assert!(new.unwrap_err().to_string().contains("Choose a name that begins with something else"));
    }
    r.git(&["config", "remote.-r.url", "/nowhere"]);
    let e = remote::push(r.path(), "main", "-r", false, false, false, |_, _| {}).unwrap_err().to_string();
    assert!(e.contains("git remote rename -- '-r' new-name"), "{e}");
    // and that works
    r.git(&["remote", "rename", "--", "-r", "new-name"]);
    r.git(&["branch", "-m", "--", "-x", "new-name"]);
    r.git(&["remote", "add", "in", "./in.git"]);
    let e = remote::push(r.path(), "main", "in", false, false, false, |_, _| {}).unwrap_err().to_string();
    assert!(e.contains("move it out of the repository") && e.contains("git remote set-url 'in'"), "{e}");
}
