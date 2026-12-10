//! One window per repository: decide which window shows a repository requested from the CLI.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// a window already shows this repository
    Focus(String),
    /// an empty (welcome screen) window can take it
    Reuse(String),
    /// open a new window
    Create,
}

/// `repos`: window label → repository it shows (windows on the welcome screen are absent).
/// `labels`: windows that currently exist.
pub fn choose_window(repos: &HashMap<String, String>, labels: &[String], repo: &str) -> Choice {
    if let Some(l) = labels.iter().find(|l| repos.get(*l).is_some_and(|r| r == repo)) {
        return Choice::Focus(l.clone());
    }
    let empty: Vec<&String> = labels.iter().filter(|l| !repos.contains_key(*l)).collect();
    if let Some(main) = empty.iter().find(|l| l.as_str() == "main") {
        return Choice::Reuse((*main).clone());
    }
    match empty.first() {
        Some(l) => Choice::Reuse((*l).clone()),
        None => Choice::Create,
    }
}

/// Stable, label-safe window name for a repository path.
pub fn label_for(repo: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in repo.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("repo-{h:016x}")
}
