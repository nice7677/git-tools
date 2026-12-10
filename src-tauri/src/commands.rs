use crate::error::{GitError, GitResult};
use crate::git::{self, branches, commit as gcommit, content, graph, log, remote, status as gstatus, types::*};
use crate::recent::{self, RecentProject};
use crate::state::{AppState, LogCache};
use crate::watcher;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConsoleLine { repo: String, line: String, is_error: bool }

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OpEvent { repo: String, op: String, running: bool }

#[derive(Clone, Serialize)]
struct RepoEvent { repo: String, refs: bool }

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> GitResult<T> + Send + 'static) -> GitResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| GitError::Other(e.to_string()))?
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn console(app: &AppHandle, repo: &str, line: &str, is_error: bool) {
    let _ = app.emit("git-console", ConsoleLine { repo: repo.into(), line: line.into(), is_error });
}

fn changed(app: &AppHandle, repo: &str, refs: bool) {
    let _ = app.emit("repo-changed", RepoEvent { repo: repo.into(), refs });
}

/// Run a mutating operation: log the command to the console, report errors there too, then signal a refresh.
async fn mutate<T: Send + 'static>(app: AppHandle, repo: String, label: String, f: impl FnOnce(PathBuf) -> GitResult<T> + Send + 'static) -> GitResult<T> {
    console(&app, &repo, &label, false);
    let p = PathBuf::from(&repo);
    let res = blocking(move || f(p)).await;
    if let Err(e) = &res {
        console(&app, &repo, &e.to_string(), true);
    }
    changed(&app, &repo, true);
    res
}

/// Long-running remote operation with streamed output.
async fn remote_op(app: AppHandle, repo: String, op: &'static str, label: String,
                   f: impl FnOnce(PathBuf, &mut dyn FnMut(&str, bool)) -> GitResult<()> + Send + 'static) -> GitResult<()> {
    let _ = app.emit("git-op", OpEvent { repo: repo.clone(), op: op.into(), running: true });
    console(&app, &repo, &label, false);
    let (a2, r2) = (app.clone(), repo.clone());
    let res = blocking(move || {
        let mut cb = |l: &str, err: bool| console(&a2, &r2, l, err && (l.starts_with("error") || l.starts_with("fatal") || l.contains("[rejected]")));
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

/// First command-line argument that is an existing directory (e.g. `git-diff-tools .`).
#[tauri::command]
pub fn initial_repo() -> Option<String> {
    std::env::args().skip(1).find(|a| !a.starts_with('-') && std::path::Path::new(a).is_dir()).map(|a| {
        std::fs::canonicalize(&a).map(|p| p.to_string_lossy().into_owned()).unwrap_or(a)
    })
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

#[tauri::command]
pub fn watch_repo(app: AppHandle, state: State<'_, AppState>, repo: String) -> GitResult<()> {
    let mut w = state.watchers.lock().unwrap();
    w.clear();
    let (a, r) = (app.clone(), repo.clone());
    let watcher = watcher::watch(PathBuf::from(&repo), move |refs| changed(&a, &r, refs)).map_err(|e| GitError::Other(e.to_string()))?;
    w.insert(repo, watcher);
    Ok(())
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
pub async fn pull(app: AppHandle, repo: String) -> GitResult<()> {
    remote_op(app, repo, "pull", "git pull --no-rebase".into(), |p, cb| remote::pull(&p, cb)).await
}

#[tauri::command]
pub async fn push(app: AppHandle, repo: String, branch: String, remote_name: String, set_upstream: bool, force: bool) -> GitResult<()> {
    let label = format!("git push{}{} {remote_name} {branch}", if set_upstream { " -u" } else { "" }, if force { " --force-with-lease" } else { "" });
    remote_op(app, repo, "push", label, move |p, cb| remote::push(&p, &branch, &remote_name, set_upstream, force, cb)).await
}

#[tauri::command]
pub async fn outgoing(repo: String) -> GitResult<Vec<CommitInfo>> {
    blocking(move || remote::outgoing_commits(&PathBuf::from(repo))).await
}

pub fn recent_file(app: &AppHandle) -> PathBuf {
    app.path().app_config_dir().unwrap_or_else(|_| std::env::temp_dir()).join("recent.json")
}

