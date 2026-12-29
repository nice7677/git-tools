//! What is remembered between starts: the trust in folders, and the files of older versions.
mod common;
use common::{program, TestRepo};
use git_tools_lib::commands_trust::info;
use git_tools_lib::recent;
use git_tools_lib::state::AppState;
use git_tools_lib::trust::Trust;

/// As version 0.1.0 wrote it.
fn old_list(folders: &[&str]) -> String {
    let items: Vec<String> = folders.iter().enumerate().map(|(i, f)| format!("  {{\n    \"path\": \"{f}\",\n    \"name\": \"p{i}\",\n    \"openedAt\": {i}\n  }}")).collect();
    format!("[\n{}\n]", items.join(",\n"))
}

#[test]
fn folders_used_before_are_asked_about_once() {
    let (config, a, b) = (tempfile::tempdir().unwrap(), TestRepo::new(), TestRepo::new());
    let file = config.path().join("recent.json");
    let old = old_list(&[a.path().to_str().unwrap(), b.path().to_str().unwrap()]);
    std::fs::write(&file, &old).unwrap();

    let state = AppState::new(file.clone());
    assert_eq!(recent::load(&state.recent_file).len(), 2);
    assert_eq!((state.trust.get(a.path()), state.trust.get(b.path())), (Trust::Unknown, Trust::Unknown));
    state.trust.set(a.path(), true).unwrap();
    state.trust.set(b.path(), false).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old, "the old file is left as it was");

    // the next start
    let state = AppState::new(file.clone());
    assert_eq!((state.trust.get(a.path()), state.trust.get(b.path())), (Trust::Trusted, Trust::Restricted));
    // what an older version reads is still what it wrote
    let mut list = recent::load(&file);
    recent::add(&mut list, b.path().to_str().unwrap(), 9);
    recent::save(&file, &list).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old_list(&[]).replace("[\n\n]", &serde_json::to_string_pretty(&list).unwrap()));
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"openedAt\": 9"));
    let left: Vec<_> = std::fs::read_dir(config.path()).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
    assert_eq!(left.len(), 2, "{left:?}");
}

#[test]
fn trust_is_for_exactly_one_folder() {
    let (config, a) = (tempfile::tempdir().unwrap(), TestRepo::new());
    std::fs::create_dir(a.path().join("inner")).unwrap();
    let state = AppState::new(config.path().join("recent.json"));
    state.trust.set(a.path(), true).unwrap();
    assert_eq!(state.trust.get(&a.path().join("inner/..")), Trust::Trusted);
    assert_eq!(state.trust.get(&a.path().join("inner")), Trust::Unknown);
    assert_eq!(state.trust.get(a.path().parent().unwrap()), Trust::Unknown);
}

/// A file that cannot be read is put aside, not lost, and trusts nobody.
#[test]
fn a_damaged_file_is_kept() {
    let (config, a) = (tempfile::tempdir().unwrap(), TestRepo::new());
    let at = |name: &str| config.path().join(name);
    for name in ["recent.json", "trusted.json"] {
        std::fs::write(at(name), "{ not finished").unwrap();
    }
    let state = AppState::new(at("recent.json"));
    assert_eq!(state.trust.get(a.path()), Trust::Unknown);
    state.trust.set(a.path(), true).unwrap();
    recent::save(&at("recent.json"), &[]).unwrap();
    for name in ["recent.json", "trusted.json"] {
        assert_eq!(std::fs::read_to_string(at(&format!("{name}.unreadable"))).unwrap(), "{ not finished");
    }
    assert_eq!(AppState::new(at("recent.json")).trust.get(a.path()), Trust::Trusted);
}

/// An answer that could not be saved does not count.
#[cfg(unix)]
#[test]
fn what_is_not_saved_does_not_count() {
    use std::os::unix::fs::PermissionsExt;
    let (config, a) = (tempfile::tempdir().unwrap(), TestRepo::new());
    let state = AppState::new(config.path().join("recent.json"));
    std::fs::set_permissions(config.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    let saved = state.trust.set(a.path(), true);
    std::fs::set_permissions(config.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(saved.is_err());
    assert_eq!(state.trust.get(a.path()), Trust::Unknown);
}

#[cfg(unix)]
#[test]
fn the_question_names_what_was_found() {
    let r = TestRepo::new();
    let plain = info(Trust::Unknown, r.path());
    assert!(plain.readable && plain.settings.is_empty() && plain.hooks.is_empty() && plain.problem.is_none());
    program(&r.path().join(".git/hooks/pre-commit"), &r.path().join(".git/ran"), "x", "");
    let hooks = info(Trust::Unknown, r.path());
    assert!(hooks.readable && hooks.hooks == ["pre-commit"], "{hooks:?}");
    r.git(&["config", "core.sshCommand", "./x.sh"]);
    let settings = info(Trust::Restricted, r.path());
    assert!(!settings.readable && settings.settings == ["core.sshcommand"], "{settings:?}");
    assert!(info(Trust::Trusted, r.path()).readable);
    std::fs::write(r.path().join(".git/config"), "[core\n").unwrap();
    let broken = info(Trust::Unknown, r.path());
    assert!(!broken.readable && broken.problem.is_some(), "{broken:?}");
}
