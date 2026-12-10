//! Tauri commands for file history and branch comparison.

use crate::commands::blocking;
use crate::error::GitResult;
use crate::git::history::{self, BranchComparison, FileRevision};
use std::path::PathBuf;

#[tauri::command]
pub async fn file_history(repo: String, path: String, limit: usize) -> GitResult<Vec<FileRevision>> {
    blocking(move || history::file_history(&PathBuf::from(repo), &path, limit)).await
}

#[tauri::command]
pub async fn compare_branches(repo: String, a: String, b: String) -> GitResult<BranchComparison> {
    blocking(move || history::compare_branches(&PathBuf::from(repo), &a, &b)).await
}
