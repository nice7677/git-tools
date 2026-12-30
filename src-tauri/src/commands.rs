//! Tauri commands. Feature modules (`commands_*.rs`) reuse the `pub(crate)` helpers here:
//! `blocking` (read-only work), `mutate`/`mutate_out` (changes: console line + repo-changed event),
//! `remote_op` (streamed network operations).

use crate::error::{GitError, GitResult};
use crate::git::{self, blame, conflicts, ops, stash, tags, branches, commit as gcommit, content, graph, log, remote, status as gstatus, types::*};
use crate::recent::{self, RecentProject};
use crate::state::{AppState, LogCache};
use crate::watcher;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use crate::window_router::{self, Choice};
use crate::cli;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConsoleLine { repo: String, line: String, is_error: bool }

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OpEvent { repo: String, op: String, running: bool }

#[derive(Clone, Serialize)]
struct RepoEvent { repo: String, refs: bool }

pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> GitResult<T> + Send + 'static) -> GitResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| GitError::Other(e.to_string()))?
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub(crate) fn console(app: &AppHandle, repo: &str, line: &str, is_error: bool) {
    let _ = app.emit("git-console", ConsoleLine { repo: repo.into(), line: line.into(), is_error });
}

pub(crate) fn changed(app: &AppHandle, repo: &str, refs: bool) {
    let _ = app.emit("repo-changed", RepoEvent { repo: repo.into(), refs });
}

/// Run a mutating operation: log the command to the console, report errors there too, then signal a refresh.
pub(crate) async fn mutate<T: Send + 'static>(app: AppHandle, repo: String, label: String, f: impl FnOnce(PathBuf) -> GitResult<T> + Send + 'static) -> GitResult<T> {
    console(&app, &repo, &label, false);
    let p = PathBuf::from(&repo);
    let res = blocking(move || {
        git::runner::require_trust(&p)?;
        f(p)
    })
    .await;
    if let Err(e) = &res {
        console(&app, &repo, &e.to_string(), true);
    }
    changed(&app, &repo, true);
    res
}

/// Long-running remote operation with streamed output.
pub(crate) async fn remote_op(app: AppHandle, repo: String, op: &'static str, label: String,
                   f: impl FnOnce(PathBuf, &mut dyn FnMut(&str, bool)) -> GitResult<()> + Send + 'static) -> GitResult<()> {
    let _ = app.emit("git-op", OpEvent { repo: repo.clone(), op: op.into(), running: true });
    console(&app, &repo, &label, false);
    let (a2, r2) = (app.clone(), repo.clone());
    let res = blocking(move || {
        let mut cb = |l: &str, err: bool| console(&a2, &r2, l, err && (l.starts_with("error") || l.starts_with("fatal") || l.contains("[rejected]")));
        git::runner::require_trust(&PathBuf::from(&r2))?;
        f(PathBuf::from(&r2), &mut cb)
    })
    .await;
    if let Err(e) = &res {
        console(&app, &repo, &e.to_string(), true);
    }
    let _ = app.emit("git-op", OpEvent { repo: repo.clone(), op: op.into(), running: false });
    changed(&app, &repo, true);
    res
}

// ---------- projects ----------

#[tauri::command]
pub async fn open_repo(state: State<'_, AppState>, path: String) -> GitResult<String> {
    let top = blocking(move || git::open_repo(&PathBuf::from(path))).await?;
    let mut list = recent::load(&state.recent_file);
    recent::add(&mut list, &top, now());
    let _ = recent::save(&state.recent_file, &list);
    Ok(top)
}

/// Repository passed on the command line of the first launch (e.g. `git-tools .`).
#[tauri::command]
pub fn initial_repo() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().ok()?;
    let p = cli::repo_arg(&args, &cwd)?;
    p.is_dir().then(|| std::fs::canonicalize(&p).map(|c| c.to_string_lossy().into_owned()).unwrap_or_else(|_| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn recent_list(state: State<'_, AppState>) -> Vec<RecentProject> {
    recent::load(&state.recent_file)
}

#[tauri::command]
pub fn recent_remove(state: State<'_, AppState>, path: String) -> Vec<RecentProject> {
    let mut list = recent::load(&state.recent_file);
    recent::remove(&mut list, &path);
    let _ = recent::save(&state.recent_file, &list);
    list
}

fn repo_name(repo: &str) -> String {
    repo.replace('\\', "/").trim_end_matches('/').rsplit('/').next().unwrap_or(repo).to_string()
}

/// The window shows `repo` now: watch it and remember the mapping (one window per repository).
#[tauri::command]
pub fn watch_repo(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>, repo: String) -> GitResult<()> {
    let label = window.label().to_string();
    state.window_repos.lock().unwrap().insert(label.clone(), repo.clone());
    let (a, r) = (app.clone(), repo.clone());
    let watcher = watcher::watch(PathBuf::from(&repo), move |refs| changed(&a, &r, refs)).map_err(|e| GitError::Other(e.to_string()))?;
    state.watchers.lock().unwrap().insert(label, watcher);
    let _ = window.set_title(&format!("{} – {}", repo_name(&repo), app_name(window.app_handle())));
    Ok(())
}

fn app_name(app: &AppHandle) -> &str {
    app.config().product_name.as_deref().unwrap_or("git-tools")
}

/// The window went back to the welcome screen.
#[tauri::command]
pub fn unwatch_repo(window: WebviewWindow, state: State<'_, AppState>) {
    let label = window.label().to_string();
    state.window_repos.lock().unwrap().remove(&label);
    state.watchers.lock().unwrap().remove(&label);
    let _ = window.set_title(app_name(window.app_handle()));
}

/// If another window already shows `repo`, bring it to front and return true.
#[tauri::command]
pub fn focus_repo_window(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>, repo: String) -> bool {
    let other = state.window_repos.lock().unwrap().iter().find(|(l, r)| *r == &repo && *l != window.label()).map(|(l, _)| l.clone());
    match other.and_then(|l| app.get_webview_window(&l)) {
        Some(w) => {
            focus(&w);
            true
        }
        None => false,
    }
}

#[tauri::command]
pub async fn install_cli(app: AppHandle) -> Result<cli::InstallResult, String> {
    // the command would lead to the test build from then on
    if app.config().identifier != "com.gittools.app" {
        return Err("This is a test build. It leaves the git-tools command as it is.".into());
    }
    tauri::async_runtime::spawn_blocking(cli::install_launcher).await.map_err(|e| e.to_string())?
}

pub fn forget_window(app: &AppHandle, label: &str) {
    let state = app.state::<AppState>();
    state.window_repos.lock().unwrap().remove(label);
    state.watchers.lock().unwrap().remove(label);
}

fn focus(w: &WebviewWindow) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

fn url_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Clone, Serialize)]
struct OpenRepoEvent { label: String, repo: String }

#[derive(Clone, Serialize)]
struct CliErrorEvent { label: String, message: String }

/// Show `path`'s repository: focus its window, reuse an empty window, or open a new one.
pub fn route_repo(app: &AppHandle, path: PathBuf) {
    let state = app.state::<AppState>();
    let any_window = || app.webview_windows().into_values().next();
    let top = match git::open_repo(&path) {
        Ok(t) => t,
        Err(e) => {
            if let Some(w) = app.get_webview_window("main").or_else(any_window) {
                focus(&w);
                let _ = app.emit("cli-error", CliErrorEvent { label: w.label().into(), message: e.to_string() });
            }
            return;
        }
    };
    let mut list = recent::load(&state.recent_file);
    recent::add(&mut list, &top, now());
    let _ = recent::save(&state.recent_file, &list);

    let labels: Vec<String> = app.webview_windows().into_keys().collect();
    let choice = window_router::choose_window(&state.window_repos.lock().unwrap(), &labels, &top);
    match choice {
        Choice::Focus(l) => {
            if let Some(w) = app.get_webview_window(&l) {
                focus(&w);
            }
        }
        Choice::Reuse(l) => {
            state.window_repos.lock().unwrap().insert(l.clone(), top.clone());
            if let Some(w) = app.get_webview_window(&l) {
                focus(&w);
            }
            let _ = app.emit("open-repo", OpenRepoEvent { label: l, repo: top });
        }
        Choice::Create => {
            let label = window_router::label_for(&top);
            state.window_repos.lock().unwrap().insert(label.clone(), top.clone());
            let url = WebviewUrl::App(format!("index.html?repo={}", url_encode(&top)).into());
            match WebviewWindowBuilder::new(app, &label, url)
                .title(format!("{} – {}", repo_name(&top), app_name(app)))
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0)
                .build()
            {
                Ok(w) => focus(&w),
                Err(_) => {
                    state.window_repos.lock().unwrap().remove(&label);
                }
            }
        }
    }
}

// ---------- local changes ----------

#[tauri::command]
pub async fn status(repo: String) -> GitResult<Vec<FileChange>> {
    blocking(move || gstatus::status(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn commit(app: AppHandle, repo: String, message: String, paths: Vec<String>, amend: bool) -> GitResult<String> {
    let label = format!("git commit{} ({} file(s))", if amend { " --amend" } else { "" }, paths.len());
    mutate(app, repo, label, move |p| gcommit::commit(&p, &message, &paths, amend)).await
}

#[tauri::command]
pub async fn last_commit_message(repo: String) -> GitResult<Option<String>> {
    blocking(move || gcommit::last_commit_message(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn rollback(app: AppHandle, repo: String, changes: Vec<FileChange>) -> GitResult<()> {
    let label = format!("git rollback ({} file(s))", changes.len());
    mutate(app, repo, label, move |p| gcommit::rollback(&p, &changes)).await
}

#[tauri::command]
pub async fn add_to_vcs(app: AppHandle, repo: String, paths: Vec<String>) -> GitResult<()> {
    let label = format!("git add {}", paths.join(" "));
    mutate(app, repo, label, move |p| gcommit::add_to_vcs(&p, &paths)).await
}

#[tauri::command]
pub async fn delete_unversioned(app: AppHandle, repo: String, paths: Vec<String>) -> GitResult<()> {
    let label = format!("delete {}", paths.join(" "));
    mutate(app, repo, label, move |p| gcommit::delete_unversioned(&p, &paths)).await
}

#[tauri::command]
pub async fn file_content(repo: String, rev: Option<String>, path: String) -> GitResult<FileContent> {
    blocking(move || content::file_content(&PathBuf::from(repo), rev.as_deref(), &path)).await
}

// ---------- log ----------

#[tauri::command]
pub async fn log_load(state: State<'_, AppState>, repo: String, filter: LogFilter) -> GitResult<usize> {
    let r = repo.clone();
    let cache = blocking(move || {
        let commits = log::load_log(&PathBuf::from(&r), &filter)?;
        let filtered = filter.text.as_deref().is_some_and(|t| !t.trim().is_empty()) || filter.author.as_deref().is_some_and(|a| !a.trim().is_empty());
        let graph = if filtered { None } else { Some(graph::compute_graph(&commits)) };
        Ok(LogCache { commits, graph })
    })
    .await?;
    let total = cache.commits.len();
    state.logs.lock().unwrap().insert(repo, cache);
    Ok(total)
}

#[tauri::command]
pub fn log_page(state: State<'_, AppState>, repo: String, start: usize, count: usize) -> GitResult<LogPage> {
    let logs = state.logs.lock().unwrap();
    let c = logs.get(&repo).ok_or_else(|| GitError::Other("log not loaded".into()))?;
    let total = c.commits.len();
    let s = start.min(total);
    let e = (start + count).min(total);
    Ok(LogPage { total, start: s, commits: c.commits[s..e].to_vec(), graph: c.graph.as_ref().map(|g| g[s..e].to_vec()) })
}

#[tauri::command]
pub fn log_find(state: State<'_, AppState>, repo: String, hash_prefix: String) -> Option<usize> {
    let logs = state.logs.lock().unwrap();
    let p = hash_prefix.to_lowercase();
    logs.get(&repo)?.commits.iter().position(|c| c.hash.starts_with(&p))
}

#[tauri::command]
pub async fn commit_files(repo: String, hash: String) -> GitResult<Vec<FileChange>> {
    blocking(move || log::changed_files(&PathBuf::from(repo), &hash)).await
}

#[tauri::command]
pub async fn reset(app: AppHandle, repo: String, hash: String, mode: String) -> GitResult<()> {
    let label = format!("git reset --{mode} {hash}");
    mutate(app, repo, label, move |p| log::reset(&p, &hash, &mode)).await
}

#[tauri::command]
pub async fn checkout_revision(app: AppHandle, repo: String, hash: String) -> GitResult<()> {
    let label = format!("git checkout --detach {hash}");
    mutate(app, repo, label, move |p| log::checkout_revision(&p, &hash)).await
}

#[tauri::command]
pub async fn authors(state: State<'_, AppState>, repo: String) -> GitResult<Vec<String>> {
    let logs = state.logs.lock().unwrap();
    let mut v: Vec<String> = logs.get(&repo).map(|c| c.commits.iter().map(|c| c.author_name.clone()).collect()).unwrap_or_default();
    v.sort();
    v.dedup();
    Ok(v)
}

// ---------- branches ----------

#[tauri::command]
pub async fn list_branches(repo: String) -> GitResult<Vec<BranchInfo>> {
    blocking(move || branches::list_branches(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn head_info(repo: String) -> GitResult<HeadInfo> {
    blocking(move || branches::head_info(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn remotes(repo: String) -> GitResult<Vec<String>> {
    blocking(move || branches::remotes(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn checkout(app: AppHandle, repo: String, name: String, is_remote: bool) -> GitResult<()> {
    let label = format!("git checkout {name}");
    mutate(app, repo, label, move |p| branches::checkout(&p, &name, is_remote)).await
}

#[tauri::command]
pub async fn create_branch(app: AppHandle, repo: String, name: String, start_point: Option<String>, checkout: bool) -> GitResult<()> {
    let label = format!("git {} {name}{}", if checkout { "checkout -b" } else { "branch" }, start_point.as_deref().map(|s| format!(" {s}")).unwrap_or_default());
    mutate(app, repo, label, move |p| branches::create_branch(&p, &name, start_point.as_deref(), checkout)).await
}

#[tauri::command]
pub async fn delete_branch(app: AppHandle, repo: String, name: String, force: bool) -> GitResult<()> {
    let label = format!("git branch {} {name}", if force { "-D" } else { "-d" });
    mutate(app, repo, label, move |p| branches::delete_branch(&p, &name, force)).await
}

#[tauri::command]
pub async fn rename_branch(app: AppHandle, repo: String, old: String, new: String) -> GitResult<()> {
    let label = format!("git branch -m {old} {new}");
    mutate(app, repo, label, move |p| branches::rename_branch(&p, &old, &new)).await
}

#[tauri::command]
pub async fn merge(app: AppHandle, repo: String, name: String) -> GitResult<String> {
    let label = format!("git merge {name}");
    let (a, r) = (app.clone(), repo.clone());
    let out = mutate(app, repo, label, move |p| branches::merge_into_current(&p, &name)).await?;
    for l in out.lines() {
        console(&a, &r, l, l.starts_with("CONFLICT"));
    }
    Ok(out)
}

// ---------- remote ----------

#[tauri::command]
pub async fn fetch(app: AppHandle, repo: String) -> GitResult<()> {
    remote_op(app, repo, "fetch", "git fetch --all --prune".into(), |p, cb| remote::fetch(&p, cb)).await
}

#[tauri::command]
pub async fn pull(app: AppHandle, repo: String, rebase: bool) -> GitResult<()> {
    let label = format!("git pull {}", if rebase { "--rebase" } else { "--no-rebase" });
    remote_op(app, repo, "pull", label, move |p, cb| remote::pull(&p, rebase, cb)).await
}

#[tauri::command]
pub async fn push(app: AppHandle, repo: String, branch: String, remote_name: String, set_upstream: bool, force: bool, tags: bool) -> GitResult<()> {
    let label = format!("git push{}{}{} {remote_name} {branch}", if set_upstream { " -u" } else { "" }, if force { " --force-with-lease" } else { "" }, if tags { " --tags" } else { "" });
    remote_op(app, repo, "push", label, move |p, cb| remote::push(&p, &branch, &remote_name, set_upstream, force, tags, cb)).await
}

#[tauri::command]
pub async fn outgoing(repo: String) -> GitResult<Vec<CommitInfo>> {
    blocking(move || remote::outgoing_commits(&PathBuf::from(repo))).await
}

pub fn recent_file(app: &AppHandle) -> PathBuf {
    app.path().app_config_dir().unwrap_or_else(|_| std::env::temp_dir()).join("recent.json")
}


// ---------- phase 2: operations ----------

/// Like `mutate`, but echoes git's output (e.g. CONFLICT lines) to the console.
pub(crate) async fn mutate_out(app: AppHandle, repo: String, label: String, f: impl FnOnce(PathBuf) -> GitResult<String> + Send + 'static) -> GitResult<String> {
    let (a, r) = (app.clone(), repo.clone());
    let out = mutate(app, repo, label, f).await?;
    for l in out.lines().filter(|l| !l.trim().is_empty()) {
        console(&a, &r, l, l.starts_with("CONFLICT") || l.starts_with("error"));
    }
    Ok(out)
}

fn op_cmd(kind: ops::OpKind) -> &'static str {
    match kind {
        ops::OpKind::Merge => "merge",
        ops::OpKind::Rebase => "rebase",
        ops::OpKind::CherryPick => "cherry-pick",
        ops::OpKind::Revert => "revert",
    }
}

#[tauri::command]
pub async fn operation_state(repo: String) -> GitResult<Option<ops::OpState>> {
    blocking(move || ops::operation_state(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn merge_message(repo: String) -> GitResult<Option<String>> {
    blocking(move || ops::merge_message(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn continue_op(app: AppHandle, repo: String, kind: ops::OpKind) -> GitResult<String> {
    mutate_out(app, repo, format!("git {} --continue", op_cmd(kind)), move |p| ops::continue_op(&p, kind)).await
}

#[tauri::command]
pub async fn abort_op(app: AppHandle, repo: String, kind: ops::OpKind) -> GitResult<()> {
    mutate(app, repo, format!("git {} --abort", op_cmd(kind)), move |p| ops::abort_op(&p, kind)).await
}

#[tauri::command]
pub async fn skip_op(app: AppHandle, repo: String, kind: ops::OpKind) -> GitResult<String> {
    mutate_out(app, repo, format!("git {} --skip", op_cmd(kind)), move |p| ops::skip_op(&p, kind)).await
}

#[tauri::command]
pub async fn rebase(app: AppHandle, repo: String, onto: String) -> GitResult<String> {
    let label = format!("git rebase {onto}");
    mutate_out(app, repo, label, move |p| ops::rebase(&p, &onto)).await
}

#[tauri::command]
pub async fn cherry_pick(app: AppHandle, repo: String, hash: String) -> GitResult<String> {
    let label = format!("git cherry-pick {hash}");
    mutate_out(app, repo, label, move |p| ops::cherry_pick(&p, &hash)).await
}

#[tauri::command]
pub async fn revert(app: AppHandle, repo: String, hash: String) -> GitResult<String> {
    let label = format!("git revert {hash}");
    mutate_out(app, repo, label, move |p| ops::revert(&p, &hash)).await
}

// ---------- phase 2: conflicts ----------

#[tauri::command]
pub async fn conflict_versions(repo: String, path: String) -> GitResult<conflicts::ConflictVersions> {
    blocking(move || conflicts::conflict_versions(&PathBuf::from(repo), &path)).await
}

#[tauri::command]
pub async fn conflict_sides(repo: String) -> GitResult<Vec<conflicts::ConflictSides>> {
    blocking(move || conflicts::conflict_sides(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn resolve_conflict(app: AppHandle, repo: String, path: String, content: String) -> GitResult<()> {
    let label = format!("git add {path}  (resolved)");
    mutate(app, repo, label, move |p| conflicts::resolve_conflict(&p, &path, &content)).await
}

#[tauri::command]
pub async fn accept_side(app: AppHandle, repo: String, paths: Vec<String>, side: String) -> GitResult<Vec<String>> {
    let label = format!("git checkout --{side} {}", paths.join(" "));
    mutate(app, repo, label, move |p| conflicts::accept_side(&p, &paths, &side)).await
}

// ---------- phase 2: stash ----------

#[tauri::command]
pub async fn stash_list(repo: String) -> GitResult<Vec<stash::StashEntry>> {
    blocking(move || stash::stash_list(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn stash_save(app: AppHandle, repo: String, message: Option<String>, include_untracked: bool) -> GitResult<()> {
    let label = format!("git stash push{}", if include_untracked { " --include-untracked" } else { "" });
    mutate(app, repo, label, move |p| stash::stash_save(&p, message.as_deref(), include_untracked)).await
}

#[tauri::command]
pub async fn stash_apply(app: AppHandle, repo: String, reference: String, pop: bool) -> GitResult<String> {
    let label = format!("git stash {} {reference}", if pop { "pop" } else { "apply" });
    mutate_out(app, repo, label, move |p| stash::stash_apply(&p, &reference, pop)).await
}

#[tauri::command]
pub async fn stash_drop(app: AppHandle, repo: String, reference: String) -> GitResult<()> {
    let label = format!("git stash drop {reference}");
    mutate(app, repo, label, move |p| stash::stash_drop(&p, &reference)).await
}

#[tauri::command]
pub async fn stash_clear(app: AppHandle, repo: String) -> GitResult<()> {
    mutate(app, repo, "git stash clear".into(), move |p| stash::stash_clear(&p)).await
}

#[tauri::command]
pub async fn stash_files(repo: String, hash: String) -> GitResult<Vec<stash::StashFile>> {
    blocking(move || stash::stash_files(&PathBuf::from(repo), &hash)).await
}

// ---------- phase 2: tags ----------

#[tauri::command]
pub async fn list_tags(repo: String) -> GitResult<Vec<tags::TagInfo>> {
    blocking(move || tags::list_tags(&PathBuf::from(repo))).await
}

#[tauri::command]
pub async fn create_tag(app: AppHandle, repo: String, name: String, target: String, message: Option<String>) -> GitResult<()> {
    let label = format!("git tag {}{name} {target}", if message.is_some() { "-a " } else { "" });
    mutate(app, repo, label, move |p| tags::create_tag(&p, &name, &target, message.as_deref())).await
}

#[tauri::command]
pub async fn delete_tag(app: AppHandle, repo: String, name: String) -> GitResult<()> {
    let label = format!("git tag -d {name}");
    mutate(app, repo, label, move |p| tags::delete_tag(&p, &name)).await
}

#[tauri::command]
pub async fn push_tag(app: AppHandle, repo: String, remote_name: String, name: String) -> GitResult<()> {
    let label = format!("git push {remote_name} refs/tags/{name}");
    remote_op(app, repo, "push", label, move |p, cb| tags::push_tag(&p, &remote_name, &name, cb)).await
}

// ---------- phase 2: annotate ----------

#[tauri::command]
pub async fn blame(repo: String, path: String) -> GitResult<Vec<blame::BlameLine>> {
    blocking(move || blame::blame(&PathBuf::from(repo), &path)).await
}
