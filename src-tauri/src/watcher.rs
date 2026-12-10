use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// Whether a filesystem event at `path` should trigger a refresh of repository state.
pub fn is_relevant(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let comps: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if comps.iter().any(|c| c == "node_modules" || c == "target") {
        return false;
    }
    if comps.last().map(|c| c.ends_with(".lock")).unwrap_or(false) {
        return false;
    }
    if let Some(i) = comps.iter().position(|c| c == ".git") {
        return !matches!(comps.get(i + 1).map(|s| s.as_str()), Some("objects") | Some("logs") | Some("hooks") | Some("lfs"));
    }
    true
}

/// Whether `path` is a ref/HEAD change (affects history, branches) rather than a working-tree change.
pub fn touches_refs(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let comps: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    match comps.iter().position(|c| c == ".git") {
        Some(i) => match comps.get(i + 1).map(|s| s.as_str()) {
            Some("refs") | Some("packed-refs") => true,
            Some(name) => name.ends_with("HEAD"),
            None => false,
        },
        None => false,
    }
}

pub struct RepoWatcher {
    _watcher: RecommendedWatcher,
}

/// Watch `root` recursively; `on_change(refs_changed)` fires once per burst of relevant events (300 ms debounce).
pub fn watch(root: PathBuf, on_change: impl Fn(bool) + Send + 'static) -> notify::Result<RepoWatcher> {
    let canon = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let (tx, rx) = mpsc::channel::<bool>();
    let (r1, r2) = (root.clone(), canon.clone());
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, notify::EventKind::Access(_)) {
                return;
            }
            let relevant: Vec<&PathBuf> = ev.paths.iter().filter(|p| is_relevant(&r1, p) && is_relevant(&r2, p)).collect();
            if !relevant.is_empty() {
                let refs = relevant.iter().any(|p| touches_refs(&r1, p) || touches_refs(&r2, p));
                let _ = tx.send(refs);
            }
        }
    })?;
    watcher.watch(&root, RecursiveMode::Recursive)?;
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut refs = first;
            loop {
                match rx.recv_timeout(Duration::from_millis(300)) {
                    Ok(r) => refs |= r,
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            on_change(refs);
        }
    });
    Ok(RepoWatcher { _watcher: watcher })
}
