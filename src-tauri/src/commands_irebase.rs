//! Tauri commands for interactive rebase.

use crate::commands::{blocking, mutate_out};
use crate::error::GitResult;
use crate::git::irebase::{self, TodoEntry};
use crate::git::types::CommitInfo;
use std::path::PathBuf;
use tauri::AppHandle;

#[tauri::command]
pub async fn rebase_todo(repo: String, from: String) -> GitResult<Vec<CommitInfo>> {
    blocking(move || irebase::rebase_todo(&PathBuf::from(repo), &from)).await
}

#[tauri::command]
pub async fn interactive_rebase(app: AppHandle, repo: String, from: String, entries: Vec<TodoEntry>) -> GitResult<String> {
    let short: String = from.chars().take(8).collect();
    let label = format!("git rebase --interactive (from {short})");
    mutate_out(app, repo, label, move |p| irebase::interactive_rebase(&p, &from, &entries)).await
}
