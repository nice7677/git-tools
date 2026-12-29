//! Tauri commands for the trust in a folder.

use crate::commands::blocking;
use crate::error::GitResult;
use crate::git::runner;
use crate::state::AppState;
use crate::trust::Trust;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustInfo {
    pub trust: Trust,
    /// changes, history and the like can be shown now
    pub readable: bool,
    /// settings of the repository that can make git run a program
    pub settings: Vec<String>,
    pub hooks: Vec<String>,
    /// why git cannot tell, e.g. because the settings are damaged
    pub problem: Option<String>,
}

pub fn info(trust: Trust, repo: &Path) -> TrustInfo {
    let hooks = runner::own_hooks(repo).unwrap_or_default();
    let (settings, problem) = match runner::doubtful_settings(repo) {
        Ok(s) => (s, None),
        Err(e) => (vec![], Some(e.to_string())),
    };
    TrustInfo { trust, readable: trust == Trust::Trusted || (settings.is_empty() && problem.is_none()), settings, hooks, problem }
}

#[tauri::command]
pub async fn trust_state(state: State<'_, AppState>, repo: String) -> GitResult<TrustInfo> {
    let trust = state.trust.clone();
    blocking(move || {
        let repo = PathBuf::from(repo);
        Ok(info(trust.get(&repo), &repo))
    })
    .await
}

#[tauri::command]
pub async fn trust_set(state: State<'_, AppState>, repo: String, trusted: bool) -> GitResult<TrustInfo> {
    let trust = state.trust.clone();
    blocking(move || {
        let repo = PathBuf::from(repo);
        trust.set(&repo, trusted)?;
        Ok(info(trust.get(&repo), &repo))
    })
    .await
}
