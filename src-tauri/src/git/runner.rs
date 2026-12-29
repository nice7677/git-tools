use crate::error::{GitError, GitResult};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc;

static GIT_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Locate the git executable: PATH first, then well-known OS locations.
pub fn git_binary() -> PathBuf {
    GIT_PATH
        .get_or_init(|| {
            let exe = if cfg!(windows) { "git.exe" } else { "git" };
            if let Some(paths) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&paths).filter(|d| d.is_absolute()) {
                    let p = dir.join(exe);
                    if p.is_file() {
                        return p;
                    }
                }
            }
            let candidates: &[&str] = if cfg!(windows) {
                &[r"C:\Program Files\Git\cmd\git.exe", r"C:\Program Files (x86)\Git\cmd\git.exe"]
            } else {
                &["/usr/bin/git", "/usr/local/bin/git", "/opt/homebrew/bin/git"]
            };
            candidates
                .iter()
                .map(PathBuf::from)
                .find(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from(exe))
        })
        .clone()
}

type IsTrusted = Box<dyn Fn(&Path) -> bool + Send + Sync>;
static IS_TRUSTED: OnceLock<IsTrusted> = OnceLock::new();

/// Who knows whether a folder is trusted. Without it none is.
pub fn set_trust(f: impl Fn(&Path) -> bool + Send + Sync + 'static) {
    let _ = IS_TRUSTED.set(Box::new(f));
}

pub fn is_trusted(repo: &Path) -> bool {
    IS_TRUSTED.get().is_some_and(|f| f(repo))
}

/// How every refusal for want of trust begins; the window looks for it (`src/api/invoke.ts`).
const NOT_TRUSTED: &str = "Folder not trusted";

/// For what changes something, also without git: only in a trusted folder.
pub fn require_trust(repo: &Path) -> GitResult<()> {
    if is_trusted(repo) {
        return Ok(());
    }
    Err(GitError::Other(format!("{NOT_TRUSTED}: this action can run programs that the folder brings along. Trust the folder to use it.")))
}

/// Settings a repository may have to be read before its folder is trusted. Many others name a program that git runs or
/// make it connect to a server, and new ones come with new versions. So what is not known to be harmless is not.
fn harmless(key: &str) -> bool {
    let name = key.rsplit('.').next().unwrap_or("");
    let plain = key.matches('.').count() == 1;
    match key.split('.').next().unwrap_or("") {
        "user" | "branch" | "alias" | "color" | "advice" | "gui" | "init" | "gitflow" => true,
        "format" => name == "signoff",
        "core" => matches!(
            name,
            "repositoryformatversion" | "filemode" | "bare" | "logallrefupdates" | "ignorecase" | "precomposeunicode" | "symlinks" | "autocrlf" | "eol"
                | "safecrlf" | "quotepath" | "abbrev" | "longpaths" | "compression" | "bigfilethreshold" | "untrackedcache" | "checkstat" | "trustctime"
                | "preloadindex" | "sparsecheckout" | "sparsecheckoutcone" | "excludesfile" | "attributesfile" | "whitespace" | "commentchar" | "worktree"
                | "protecthfs" | "protectntfs" | "sharedrepository" | "commitgraph" | "multipackindex" | "hidedotfiles"
        ),
        "remote" => matches!(name, "url" | "pushurl" | "fetch" | "push" | "tagopt" | "prune" | "prunetags" | "mirror" | "skipfetchall" | "skipdefaultupdate" | "gh-resolved"),
        "url" => matches!(name, "insteadof" | "pushinsteadof"),
        "submodule" => !plain && matches!(name, "url" | "active" | "branch" | "ignore"),
        "extensions" => matches!(name, "objectformat" | "compatobjectformat" | "refstorage" | "worktreeconfig" | "noop" | "preciousobjects" | "relativeworktrees"),
        "pull" => matches!(name, "rebase" | "ff"),
        "push" => matches!(name, "default" | "followtags" | "autosetupremote"),
        "fetch" => matches!(name, "prune" | "prunetags" | "parallel" | "all" | "recursesubmodules"),
        "merge" => plain && matches!(name, "ff" | "conflictstyle" | "renames" | "directoryrenames" | "renamelimit"),
        "rebase" => matches!(name, "autosquash" | "autostash" | "updaterefs"),
        "commit" => matches!(name, "gpgsign" | "verbose" | "cleanup"),
        "tag" => matches!(name, "gpgsign" | "sort"),
        "status" => matches!(name, "showuntrackedfiles" | "renames" | "short" | "branch"),
        "log" => matches!(name, "date" | "follow" | "decorate" | "showsignature"), // `command` turns the last one off
        "diff" => plain && matches!(name, "algorithm" | "renames" | "renamelimit" | "context" | "colormoved" | "mnemonicprefix" | "noprefix" | "indentheuristic"),
        "rerere" => matches!(name, "enabled" | "autoupdate"),
        "gc" => matches!(name, "auto" | "autodetach" | "pruneexpire" | "reflogexpire" | "reflogexpireunreachable"),
        "maintenance" => plain && matches!(name, "auto" | "strategy"),
        "receive" => matches!(name, "autogc" | "denycurrentbranch" | "denynonfastforwards"),
        "http" => name == "postbuffer",
        "lfs" => name == "repositoryformatversion",
        "filter" => name == "required",
        _ => false,
    }
}

/// The repository's own settings (with those they include) that are not known to be harmless.
pub fn doubtful_settings(repo: &Path) -> GitResult<Vec<String>> {
    let raw = run_unchecked(repo, &["config", "--list", "--show-scope", "-z"])?;
    let mut fields = raw.split('\0');
    let mut found: Vec<String> = Vec::new();
    while let (Some(scope), Some(entry)) = (fields.next(), fields.next()) {
        let key = entry.split_once('\n').map_or(entry, |(key, _)| key);
        if matches!(scope, "local" | "worktree") && !harmless(key) && !found.iter().any(|f| f == key) {
            found.push(key.to_string());
        }
    }
    Ok(found)
}

/// The hooks that lie in the repository.
pub fn own_hooks(repo: &Path) -> GitResult<Vec<String>> {
    let common = run_unchecked(repo, &["rev-parse", "--git-common-dir"])?;
    let dir = repo.join(common.trim_end_matches(['\r', '\n'])).join("hooks");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.ends_with(".sample") && !n.starts_with('.')).collect())
        .unwrap_or_default();
    names.sort();
    Ok(names)
}

/// Commands that change nothing and reach no other repository.
fn only_reads(args: &[&str]) -> bool {
    matches!(
        args,
        ["status" | "diff" | "diff-tree" | "log" | "cat-file" | "blame" | "rev-parse" | "for-each-ref" | "ls-tree" | "ls-files" | "rev-list" | "merge-base" | "name-rev" | "merge-file" | "check-attr", ..]
            | ["symbolic-ref", "-q", "--short", "HEAD"]
            | ["stash", "list", ..]
            | ["remote"]
            | ["remote", "get-url", ..]
            | ["ls-remote", "--get-url", ..]
            | ["config", "--list", ..]
    )
}

/// A folder with the insides of a `.git`, but not called that, can be part of a repository like any other files, settings
/// included. So git must not find such a one by itself. Bare repositories go on working as remotes and with worktrees.
const BARE: &str = "This folder is the inside of a Git repository (a “bare” one), stored as ordinary files. It may have come with a download, and its settings can start programs, so git-tools does not open it. Open the project folder instead. If the repository is your own, make a working folder for it in a terminal: git worktree add ../my-folder";

/// `Err` if git, looking for the repository from `dir` upwards, would come to a bare one first. `safe.bareRepository` does
/// the same, but only since 2.38, and as an option of a command it would also reach the git in the user's hooks.
fn refuse_bare(dir: &Path) -> GitResult<()> {
    let there = |p: PathBuf| p.symlink_metadata().is_ok();
    for at in dir.canonicalize()?.ancestors() {
        let own = at.join(".git");
        if own.is_file() || there(own.join("HEAD")) || at.file_name().is_some_and(|n| n == ".git") {
            return Ok(());
        }
        if ["HEAD", "objects", "refs"].iter().all(|n| there(at.join(n))) {
            return Err(GitError::Other(BARE.into()));
        }
    }
    Ok(())
}

/// `Err` when git could run something here that the folder brought along.
fn check(repo: &Path, args: &[&str]) -> GitResult<()> {
    if !only_reads(args) {
        return require_trust(repo);
    }
    match doubtful_settings(repo)?.first() {
        Some(key) => Err(GitError::Other(format!("{NOT_TRUSTED}: its Git settings contain “{key}”, which git-tools does not know to be harmless. Git might run a program for it, even to list the changes."))),
        None => Ok(()),
    }
}

/// For the few commands that only find or list things and cannot run a program, whatever the settings say:
/// `rev-parse` of folders, `config --list`.
pub(super) fn run_unchecked(dir: &Path, args: &[&str]) -> GitResult<String> {
    refuse_bare(dir)?;
    let out = base_command(dir, false).args(args).output().map_err(|e| GitError::Io(format!("failed to start git: {e}")))?;
    if !out.status.success() {
        if String::from_utf8_lossy(&out.stderr).contains("safe.bareRepository") {
            return Err(GitError::Other(BARE.into()));
        }
        return Err(fail(args, out.status.code(), &out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A `git` Command with `args`, preconfigured for non-interactive, parse-stable use in `repo`. `Err` when the folder is
/// not trusted and git could run something it brought along, or would change it.
pub fn command(repo: &Path, args: &[&str]) -> GitResult<Command> {
    refuse_bare(repo)?;
    if is_trusted(repo) {
        let mut c = base_command(repo, true);
        c.args(args);
        return Ok(c);
    }
    check(repo, args)?;
    let mut c = base_command(repo, false);
    // submodules have settings of their own, so git must not look for changes in them
    let more: &[&str] = match args[0] {
        "status" => &["--ignore-submodules=dirty"],
        "diff" => &["--ignore-submodules=dirty", "--no-ext-diff", "--no-textconv"],
        "log" | "diff-tree" => &["--no-ext-diff", "--no-textconv"],
        "blame" => &["--no-textconv"],
        _ => &[],
    };
    c.arg(args[0]).args(more).args(&args[1..]);
    Ok(c)
}

fn base_command(repo: &Path, trusted: bool) -> Command {
    let mut c = Command::new(git_binary());
    c.current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("GIT_OPTIONAL_LOCKS", "0")
        // `literal` needs the usual meaning of pathspecs
        .env_remove("GIT_LITERAL_PATHSPECS")
        .env_remove("GIT_GLOB_PATHSPECS")
        .env_remove("GIT_NOGLOB_PATHSPECS")
        .env_remove("GIT_ICASE_PATHSPECS")
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .args(["-c", "core.quotepath=false", "-c", "color.ui=false"])
        .stdin(Stdio::null());
    if !trusted {
        // on top of `check`, should a setting slip through
        c.env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args(["-c", "core.fsmonitor=", "-c", "core.hooksPath=/dev/null", "-c", "log.showSignature=false"])
            .args(["-c", "safe.bareRepository=explicit"]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Refuses names (of branches, remotes, tags, revisions) that git would read as options. Git creates no such names
/// itself, but a repository can contain them.
pub fn plain(names: &[&str]) -> GitResult<()> {
    plain_or(names, "Give it another name in a terminal first. A branch: git branch -m -- '{}' new-name. A tag can be deleted: git tag -d -- '{}'")
}

/// For a name that the user has just made up.
pub fn plain_new(name: &str) -> GitResult<()> {
    plain_or(&[name], "Choose a name that begins with something else.")
}

pub fn plain_remote(names: &[&str]) -> GitResult<()> {
    plain_or(names, "Give this remote another name in a terminal first: git remote rename -- '{}' new-name")
}

/// `todo`: what the user can do; `{}` stands for the name.
fn plain_or(names: &[&str], todo: &str) -> GitResult<()> {
    match names.iter().find(|n| n.starts_with('-')) {
        Some(n) => Err(GitError::Other(format!("“{n}” begins with a dash, so Git would take it for an option. Nothing was done. {}", todo.replace("{}", &n.replace('\'', r"'\''"))))),
        None => Ok(()),
    }
}

/// `path` as a pathspec that matches this file only: `[id].tsx` is a name here, not a pattern for `i.tsx`.
/// (`GIT_LITERAL_PATHSPECS` would also reach the hooks, which may use patterns.)
pub fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

/// Run git with `head`, `--` and `paths`, each taken literally.
pub fn run_with_paths(repo: &Path, head: &[&str], paths: &[String]) -> GitResult<String> {
    let paths: Vec<String> = paths.iter().map(|p| literal(p)).collect();
    let args: Vec<&str> = head.iter().copied().chain(["--"]).chain(paths.iter().map(String::as_str)).collect();
    run(repo, &args)
}

fn fail(args: &[&str], code: Option<i32>, stderr: &[u8]) -> GitError {
    GitError::Command {
        args: args.join(" "),
        code: code.unwrap_or(-1),
        stderr: String::from_utf8_lossy(stderr).to_string(),
    }
}

/// Run git and return raw stdout bytes; non-zero exit is an error carrying stderr.
pub fn run_bytes(repo: &Path, args: &[&str]) -> GitResult<Vec<u8>> {
    let out = command(repo, args)?
        .output()
        .map_err(|e| GitError::Io(format!("failed to start git: {e}")))?;
    if !out.status.success() {
        return Err(fail(args, out.status.code(), &out.stderr));
    }
    Ok(out.stdout)
}

/// Run git and return stdout as (lossy) UTF-8.
pub fn run(repo: &Path, args: &[&str]) -> GitResult<String> {
    run_bytes(repo, args).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Run git, delivering each stdout/stderr line (split on `\n` or `\r`) to `on_line(line, is_stderr)`.
pub fn run_streaming(repo: &Path, args: &[&str], mut on_line: impl FnMut(&str, bool)) -> GitResult<()> {
    let mut child = command(repo, args)?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| GitError::Io(format!("failed to start git: {e}")))?;
    let (tx, rx) = mpsc::channel::<(String, bool)>();
    let spawn_reader = |mut r: Box<dyn Read + Send>, is_err: bool, tx: mpsc::Sender<(String, bool)>| {
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut acc: Vec<u8> = Vec::new();
            loop {
                let n = match r.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                for &b in &buf[..n] {
                    if b == b'\n' || b == b'\r' {
                        if !acc.is_empty() {
                            let _ = tx.send((String::from_utf8_lossy(&acc).into_owned(), is_err));
                            acc.clear();
                        }
                    } else {
                        acc.push(b);
                    }
                }
            }
            if !acc.is_empty() {
                let _ = tx.send((String::from_utf8_lossy(&acc).into_owned(), is_err));
            }
        })
    };
    let h1 = spawn_reader(Box::new(child.stdout.take().unwrap()), false, tx.clone());
    let h2 = spawn_reader(Box::new(child.stderr.take().unwrap()), true, tx);
    let mut stderr_tail: Vec<String> = Vec::new();
    for (line, is_err) in rx {
        if is_err {
            stderr_tail.push(line.clone());
            if stderr_tail.len() > 50 {
                stderr_tail.remove(0);
            }
        }
        on_line(&line, is_err);
    }
    let _ = h1.join();
    let _ = h2.join();
    let status = child.wait()?;
    if !status.success() {
        // drop progress noise so the error message is the meaningful part
        let msg: Vec<&String> = stderr_tail
            .iter()
            .filter(|l| !l.contains("Counting objects") && !l.contains("Compressing objects") && !l.contains("Writing objects") && !l.contains("Receiving objects") && !l.contains("Resolving deltas") && !l.contains("Enumerating objects") && !l.starts_with("remote: "))
            .collect();
        let joined = msg.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
        return Err(fail(args, status.code(), joined.as_bytes()));
    }
    Ok(())
}
