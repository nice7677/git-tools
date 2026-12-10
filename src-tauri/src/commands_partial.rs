//! Tauri commands for partial (chunk / line) commits.

use crate::commands::{blocking, mutate};
use crate::error::GitResult;
use crate::git::partial::{self, Hunk, PartialSelection};
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub async fn file_hunks(repo: String, path: String) -> GitResult<Vec<Hunk>> {
    blocking(move || partial::file_hunks(&PathBuf::from(repo), &path)).await
}

#[tauri::command]
pub async fn commit_partial(app: AppHandle, repo: String, message: String, amend: bool, whole_paths: Vec<String>, partial: Vec<PartialSelection>) -> GitResult<String> {
    let label = format!(
        "git commit{} ({} file(s), {} with selected changes)",
        if amend { " --amend" } else { "" },
        whole_paths.len() + partial.len(),
        partial.len()
    );
    mutate(app, repo, label, move |p| partial::commit_partial(&p, &message, amend, &whole_paths, &partial)).await
}
